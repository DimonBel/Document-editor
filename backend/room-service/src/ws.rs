//! The collaboration socket of a room: what one member sends, all receive.

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
    Extension,
};
use ed_auth::User;
use ed_errors::AppResult;
use serde::Deserialize;
use uuid::Uuid;

use crate::app::AppState;

/// Close code telling the client that its access was taken away.
const ACCESS_REMOVED: u16 = 4403;
/// Close code asking the client to reconnect.
const TRY_AGAIN: u16 = 1013;
const MAX_MESSAGE_BYTES: usize = 2 * 1024 * 1024;

/// The shapes a client may send; anything else is dropped.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(dead_code)]
enum WsFrame {
    Op { op: serde_json::Value },
    Cursor { x: f64, y: f64 },
    Pong,
}

pub async fn ws_handler(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(room): Path<Uuid>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    let revoked = app.rooms.watch(room, user.id);
    app.rooms.get(user.id, room).await?;
    Ok(ws
        .max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| run(socket, app, room, revoked)))
}

async fn run(
    mut socket: WebSocket,
    app: AppState,
    room: Uuid,
    revoked: impl std::future::Future<Output = ()>,
) {
    let mut member = app.hub.join(room);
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
                Some(Ok(Message::Text(text))) => {
                    if serde_json::from_str::<WsFrame>(&text).is_ok() {
                        app.hub.broadcast(room, text.into());
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
}

async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame {
        code,
        reason: reason.into(),
    };
    let _ = socket.send(Message::Close(Some(frame))).await;
}
