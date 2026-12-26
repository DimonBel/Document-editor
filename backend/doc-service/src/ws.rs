//! The collaboration socket of a document.

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
    Extension,
};
use ed_auth::User;
use ed_collab::Member;
use ed_errors::AppResult;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::{app::AppState, service::MAX_CONTENT_BYTES};

/// Close code telling the client that its access was taken away.
const ACCESS_REMOVED: u16 = 4403;
/// Close code asking the client to reconnect.
const TRY_AGAIN: u16 = 1013;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WsFrame {
    Op { op: serde_json::Value },
    Cursor { x: f64, y: f64 },
    Pong,
}

pub async fn ws_handler(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(document): Path<Uuid>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    let revoked = app.documents.watch(document, user.id);
    app.documents.get(user.id, document).await?;
    Ok(ws
        // Room for the content limit plus its JSON escaping.
        .max_message_size(2 * MAX_CONTENT_BYTES)
        .on_upgrade(move |socket| run(socket, app, document, revoked)))
}

async fn run(
    mut socket: WebSocket,
    app: AppState,
    document: Uuid,
    revoked: impl std::future::Future<Output = ()>,
) {
    // Join before reading, so that no change falls between the two.
    let mut member = app.hub.join(document);
    if let Err(error) = send_snapshot(&mut socket, &app, &member, document).await {
        tracing::warn!(%error, %document, "failed to send the document");
        return;
    }
    tokio::pin!(revoked);

    loop {
        tokio::select! {
            () = &mut revoked => {
                close(&mut socket, ACCESS_REMOVED, "access removed").await;
                break;
            }
            queued = member.recv() => {
                let Some(text) = queued else {
                    close(&mut socket, TRY_AGAIN, "too far behind").await;
                    break;
                };
                if socket.send(Message::Text(text.to_string())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => receive(&app, &member, document, text).await,
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
}

async fn send_snapshot(
    socket: &mut WebSocket,
    app: &AppState,
    member: &Member<Arc<str>>,
    document: Uuid,
) -> anyhow::Result<()> {
    let _order = member.lock_content().await;
    let content = app.documents.content(document).await?;
    let frame = WsFrame::Op {
        op: serde_json::json!({ "type": "doc_snapshot", "content": content }),
    };
    socket
        .send(Message::Text(serde_json::to_string(&frame)?))
        .await?;
    Ok(())
}

async fn receive(app: &AppState, member: &Member<Arc<str>>, document: Uuid, text: String) {
    let Ok(frame) = serde_json::from_str::<WsFrame>(&text) else {
        return;
    };
    let content = match &frame {
        WsFrame::Op { op } if op["type"] == "doc_content_update" => {
            let Some(content) = op["content"].as_str() else {
                return;
            };
            Some(content)
        }
        _ => None,
    };
    let Some(content) = content else {
        app.hub.broadcast(document, text.into());
        return;
    };
    if content.len() > MAX_CONTENT_BYTES {
        tracing::warn!(%document, "content over the size limit was not saved");
        return;
    }
    // Saved before it is announced, and in the order it is announced.
    let _order = member.lock_content().await;
    match app.documents.save_content(document, content).await {
        Ok(()) => app.hub.broadcast(document, text.as_str().into()),
        Err(error) => tracing::error!(%error, %document, "failed to save the document"),
    }
}

async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame {
        code,
        reason: reason.into(),
    };
    let _ = socket.send(Message::Close(Some(frame))).await;
}
