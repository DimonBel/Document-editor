//! WebSocket proxy: forward `/ws/{svc}/{path:path}` to an upstream WS service.
//!
//! Bidirectional byte forwarding + close-code propagation. The
//! application-level ping/pong relay is delegated to the upstream
//! service (the underlying axum/tungstenite stack handles TCP-level
//! keep-alive).

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
    Extension,
};
use futures::{SinkExt, StreamExt};
use std::{sync::Arc, time::Duration};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest, http::HeaderValue, Message as TMessage,
};

use crate::error::{AppError, AppResult};
use crate::security::{middleware::CurrentUser, session};
use crate::state::AppState;

/// Close code telling the client to sign in again.
const SESSION_ENDED: u16 = 4401;
/// How often an open socket checks that its session has not expired.
const SESSION_CHECK: Duration = Duration::from_secs(30);

pub async fn ws_handler(
    State(state): State<AppState>,
    Extension(current): Extension<CurrentUser>,
    Path(captured_path): Path<String>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    let (svc, path) = captured_path
        .split_once('/')
        .map(|(svc, path)| (svc.to_string(), path.to_string()))
        .ok_or(AppError::NotFound)?;

    let upstream = state.upstream(&svc).ok_or(AppError::NotFound)?;

    // Convert http:// -> ws://. Note: when the gateway terminates a
    // public wss:// connection from the SPA, it forwards upstream over
    // http+ws to the in-network Rust services. That hop is internal
    // (Docker compose network) and never traverses the wire, so an
    // `ws://` URL is appropriate and does not weaken the security
    // model. We still fail closed if an operator explicitly configures
    // `wss://` for the upstream base URL by promoting the scheme.
    // nosemgrep: javascript.lang.security.detect-insecure-websocket
    let upstream_url = upstream
        .base_url
        .replace("http://", "ws://")
        .replace("https://", "wss://");
    let upstream_url = format!("{}/{}", upstream_url.trim_end_matches('/'), path);

    let internal = ed_auth::issue_internal_token(&upstream.token_secret, &current.user)
        .map_err(|error| AppError::Internal(format!("internal token: {error}")))?;

    Ok(ws.on_upgrade(move |client_socket| async move {
        let ended = session_ended(state, current.session);
        if let Err(e) = run_proxy(client_socket, upstream_url, internal, ended).await {
            tracing::warn!(error = %e, "ws proxy ended with error");
        }
    }))
}

/// Resolves once the session behind a socket is signed out or has expired.
async fn session_ended(state: AppState, key: Arc<str>) {
    let mut ended = state.ended_sessions.subscribe();
    // The first tick is immediate, which covers a sign-out that happened
    // between authentication and the subscription above.
    let mut check = tokio::time::interval(SESSION_CHECK);
    loop {
        tokio::select! {
            _ = check.tick() => {}
            received = ended.recv() => match received {
                Ok(ended_key) if ended_key == key => return,
                Ok(_) => continue,
                Err(broadcast::error::RecvError::Closed) => return,
                // Missed messages may have included ours: ask Redis.
                Err(broadcast::error::RecvError::Lagged(_)) => {}
            },
        }
        if !session::is_live(&state, &key).await {
            return;
        }
    }
}

async fn run_proxy(
    client: WebSocket,
    upstream_url: String,
    internal_token: String,
    ended: impl std::future::Future<Output = ()>,
) -> AppResult<()> {
    // Build the upstream request with the internal Authorization header
    let mut upstream_req = upstream_url
        .into_client_request()
        .map_err(|e| AppError::Internal(format!("ws request: {e}")))?;
    upstream_req.headers_mut().insert(
        "Authorization",
        HeaderValue::from_str(&format!("Bearer {internal_token}")).unwrap(),
    );
    upstream_req
        .headers_mut()
        .insert("X-Gateway", HeaderValue::from_static("ed-gateway"));

    let (upstream, _resp) = tokio_tungstenite::connect_async(upstream_req)
        .await
        .map_err(|e| AppError::Infra(format!("ws connect: {e}")))?;

    let (mut upstream_tx, mut upstream_rx) = upstream.split();
    let (mut client_tx, mut client_rx) = client.split();

    let client_to_upstream = async {
        while let Some(received) = client_rx.next().await {
            let msg = match received {
                Ok(msg) => msg,
                Err(error) => {
                    tracing::warn!(%error, "reading from the browser failed");
                    break;
                }
            };
            let translated = match msg {
                Message::Text(t) => TMessage::Text(t),
                Message::Binary(b) => TMessage::Binary(b),
                // axum's `CloseFrame` and tungstenite's `CloseFrame`
                // are distinct types but both expose `code: CloseCode`
                // and `reason: Cow<'static, [u8]>` (the underlying
                // representation matches). Reconstruct the tungstenite
                // one via `CloseFrame::from((code_u16, reason_bytes))`.
                Message::Close(c) => TMessage::Close(c.map(|cf| {
                    // In tungstenite 0.24 the `CloseCode` enum is
                    // `{Normal, Away, Protocol, Unsupported, Status,
                    // Abnormal, Invalid, Policy, Size, Extension,
                    // Error, Restart, Again, Tls, Reserved(u16),
                    // Iana(u16), Library(u16), Bad(u16)}`. The
                    // catch-all for arbitrary wire codes is
                    // `Bad(u16)`. We round-trip through `u16` so the
                    // exact code is preserved regardless of which
                    // named bucket it falls into.
                    let raw: u16 = cf.code;
                    tokio_tungstenite::tungstenite::protocol::CloseFrame {
                        code:
                            tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Bad(
                                raw,
                            ),
                        reason: std::borrow::Cow::Owned(
                            String::from_utf8_lossy(cf.reason.as_bytes()).into_owned(),
                        ),
                    }
                })),
                Message::Ping(p) => TMessage::Ping(p),
                Message::Pong(p) => TMessage::Pong(p),
            };
            if let Err(error) = upstream_tx.send(translated).await {
                tracing::warn!(%error, "writing to the service failed");
                break;
            }
        }
    };

    let upstream_to_client = async {
        while let Some(Ok(msg)) = upstream_rx.next().await {
            let translated = match msg {
                TMessage::Text(t) => Message::Text(t),
                TMessage::Binary(b) => Message::Binary(b),
                // Convert tungstenite's `CloseFrame` to axum's. The
                // `CloseCode` enum carries an `into()` for u16; the
                // reason is `Cow<'static, [u8]>` in both crates.
                TMessage::Close(c) => Message::Close(c.map(|cf| axum::extract::ws::CloseFrame {
                    code: axum::extract::ws::CloseCode::from(u16::from(cf.code)),
                    reason: cf.reason,
                })),
                TMessage::Ping(p) => Message::Ping(p),
                TMessage::Pong(p) => Message::Pong(p),
                _ => continue,
            };
            if client_tx.send(translated).await.is_err() {
                break;
            }
        }
    };

    // Wait for either leg to finish, or for the session to end.
    let signed_out = tokio::select! {
        () = client_to_upstream => false,
        () = upstream_to_client => false,
        () = ended => true,
    };
    if signed_out {
        let close = CloseFrame {
            code: SESSION_ENDED,
            reason: "session ended".into(),
        };
        let _ = client_tx.send(Message::Close(Some(close))).await;
    }
    Ok(())
}
