//! Whiteboard collaboration WebSocket handler.
//!
//! Per #146: replaces `backend/src/handlers/websocket.rs` with a thin
//! axum WS endpoint. Responsibilities:
//!
//!   1. Forward every inbound client frame to other connected clients
//!      on the same replica via the in-process `RoomHub`.
//!   2. Persist `Op` frames to the Postgres outbox (relay publishes
//!      to RabbitMQ) so other replicas see them.
//!
//! External connections are terminated by `gateway/src/ws.rs` and
//! forwarded with a gateway token naming the user. Membership is
//! checked when the socket opens and a removal closes it.

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
    Extension,
};
use chrono::{DateTime, Utc};
use ed_auth::User;
use ed_errors::AppError;
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use uuid::Uuid;

use crate::{handlers::RoomAppState, room::require_member};

/// Close code telling the client that its access was taken away.
const ACCESS_REMOVED: u16 = 4403;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsFrame {
    Op { op: serde_json::Value },
    Cursor { x: f64, y: f64 },
    Pong,
}

/// In-process broadcast hub.
#[derive(Default, Clone)]
pub struct RoomHub {
    inner: Arc<Mutex<HashMap<String, Vec<UnboundedSender<WsFrame>>>>>,
    /// Last activity timestamp per room (issue #249). Used by the
    /// janitor task to evict idle rooms.
    last_seen: Arc<Mutex<HashMap<String, DateTime<Utc>>>>,
}
impl RoomHub {
    /// Register a new subscriber and return its sender. The
    /// receiver is dropped when the consumer task ends -- at which
    /// point `unsubscribe` should be called explicitly to remove
    /// the sender from the registry.
    pub fn subscribe(&self, room: &str) -> UnboundedSender<WsFrame> {
        let (tx, _rx) = unbounded_channel();
        self.inner
            .lock()
            .entry(room.to_string())
            .or_default()
            .push(tx.clone());
        // Mark this room as active for the janitor (#249).
        self.last_seen.lock().insert(room.to_string(), Utc::now());
        // Drop the local receiver; the consumer task will create
        // its own with `mpsc::unbounded_channel`.
        tx
    }
    pub fn unsubscribe(&self, room: &str, tx: &UnboundedSender<WsFrame>) {
        let mut g = self.inner.lock();
        if let Some(subs) = g.get_mut(room) {
            subs.retain(|s| !s.same_channel(tx));
            if subs.is_empty() {
                g.remove(room);
            }
        }
    }
    pub fn broadcast(&self, room: &str, msg: WsFrame) {
        if let Some(subs) = self.inner.lock().get(room) {
            self.last_seen.lock().insert(room.to_string(), Utc::now());
            for s in subs {
                let _ = s.send(msg.clone());
            }
        }
    }
    /// Evict idle rooms (issue #249). Called from a janitor task.
    pub fn evict_idle(&self, ttl: Duration) -> usize {
        let now = Utc::now();
        let cutoff = now - chrono::Duration::from_std(ttl).unwrap_or(chrono::Duration::seconds(60));
        let mut evicted = 0;
        let mut g = self.inner.lock();
        let mut l = self.last_seen.lock();
        let stale: Vec<String> = l
            .iter()
            .filter_map(|(k, ts)| if *ts < cutoff { Some(k.clone()) } else { None })
            .collect();
        for k in stale {
            g.remove(&k);
            l.remove(&k);
            evicted += 1;
        }
        evicted
    }
}

pub async fn ws_handler(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path(room_id): Path<Uuid>,
    ws: WebSocketUpgrade,
) -> Result<Response, AppError> {
    let revoked = state.revocations.watch(room_id, user.id);
    require_member(&state.repo, room_id, user.id).await?;
    let hub = state.hub.clone();
    let outbox = state.outbox.clone();
    Ok(ws.on_upgrade(move |socket| async move {
        run(socket, hub, outbox, room_id.to_string(), revoked).await;
    }))
}

async fn run(
    socket: WebSocket,
    hub: RoomHub,
    outbox: Arc<dyn ed_persistence_postgres::OutboxStore>,
    room_id: String,
    revoked: impl std::future::Future<Output = ()>,
) {
    let (out_tx, mut out_rx) = unbounded_channel::<WsFrame>();
    hub.inner
        .lock()
        .entry(room_id.clone())
        .or_default()
        .push(out_tx.clone());

    let (mut ws_tx, mut ws_rx) = socket.split();
    tokio::pin!(revoked);

    // Drainer: hub -> WS.
    // Process hub messages and client messages on one task so the WebSocket
    // sink is never moved into a competing writer task.
    loop {
        let msg = tokio::select! {
            () = &mut revoked => {
                let close = CloseFrame { code: ACCESS_REMOVED, reason: "access removed".into() };
                let _ = ws_tx.send(Message::Close(Some(close))).await;
                break;
            }
            Some(frame) = out_rx.recv() => {
                let text = match serde_json::to_string(&frame) { Ok(s) => s, Err(_) => continue };
                if ws_tx.send(Message::Text(text)).await.is_err() { break; }
                continue;
            }
            message = ws_rx.next() => message,
        };
        let Some(Ok(msg)) = msg else {
            break;
        };
        match msg {
            Message::Text(s) => {
                let Ok(frame) = serde_json::from_str::<WsFrame>(&s) else {
                    continue;
                };
                if let WsFrame::Op { .. } = frame {
                    use ed_contracts::{topics::room as RT, EventMessage};
                    let envelope = EventMessage::new(
                        RT::UPDATED,
                        "room.op",
                        serde_json::json!({ "room_id": room_id, "frame": frame.clone() }),
                        "room-service",
                    );
                    let _ = outbox
                        .append(&ed_persistence_postgres::make_outbox(
                            RT::UPDATED,
                            "Room",
                            &room_id,
                            &envelope,
                        ))
                        .await;
                }
                hub.broadcast(&room_id, frame);
            }
            Message::Ping(p) => {
                let _ = ws_tx.send(Message::Pong(p)).await;
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    hub.unsubscribe(&room_id, &out_tx);
}
