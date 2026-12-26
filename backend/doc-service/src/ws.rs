//! Document WebSocket handler -- relays CRDT ops to peers + outbox.
//!
//! Per #146: this mirrors the room-service WS handler: thin axum
//! endpoint that fans out ops via an in-process `DocHub`, persists
//! ops to the outbox, and lets the relay publish to RabbitMQ.

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
    Extension,
};
use ed_auth::User;
use ed_errors::AppError;
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::{access::require_member, app::AppState};

/// Close code telling the client that its access was taken away.
const ACCESS_REMOVED: u16 = 4403;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsFrame {
    Op { op: serde_json::Value },
    Cursor { x: f64, y: f64 },
    Pong,
}

#[derive(Default, Clone)]
pub struct DocHub {
    inner: Arc<Mutex<HashMap<String, Vec<UnboundedSender<WsFrame>>>>>,
    content_lock: Arc<tokio::sync::Mutex<()>>,
}
impl DocHub {
    pub fn subscribe(&self, doc: &str) -> UnboundedSender<WsFrame> {
        let (tx, _rx) = unbounded_channel();
        self.inner
            .lock()
            .entry(doc.to_string())
            .or_default()
            .push(tx.clone());
        tx
    }
    pub fn unsubscribe(&self, doc: &str, tx: &UnboundedSender<WsFrame>) {
        let mut g = self.inner.lock();
        if let Some(subs) = g.get_mut(doc) {
            subs.retain(|s| !s.same_channel(tx));
            if subs.is_empty() {
                g.remove(doc);
            }
        }
    }
    pub fn broadcast(&self, doc: &str, msg: WsFrame) {
        if let Some(subs) = self.inner.lock().get(doc) {
            for s in subs {
                let _ = s.send(msg.clone());
            }
        }
    }
}

pub async fn ws_handler(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(document_id): Path<uuid::Uuid>,
    ws: WebSocketUpgrade,
) -> Result<Response, AppError> {
    let revoked = state.revocations.watch(document_id, user.id);
    require_member(&state.pool, document_id, user.id).await?;
    let hub = state.hub.clone();
    let outbox = state.outbox.clone();
    let pool = state.pool.clone();
    Ok(ws.on_upgrade(move |socket| async move {
        run(socket, hub, outbox, pool, document_id, revoked).await;
    }))
}

async fn run(
    socket: WebSocket,
    hub: DocHub,
    outbox: Arc<dyn ed_persistence_postgres::OutboxStore>,
    pool: sqlx::PgPool,
    document_id: uuid::Uuid,
    revoked: impl std::future::Future<Output = ()>,
) {
    let doc_id = document_id.to_string();
    let (out_tx, mut out_rx) = unbounded_channel::<WsFrame>();
    {
        let _guard = hub.content_lock.lock().await;
        let content = sqlx::query_scalar::<_, String>(
            "SELECT content FROM document_content WHERE document_id = $1",
        )
        .bind(document_id)
        .fetch_optional(&pool)
        .await;
        let Ok(content) = content else {
            tracing::error!(document = %doc_id, "failed to load document content");
            return;
        };
        hub.inner
            .lock()
            .entry(doc_id.clone())
            .or_default()
            .push(out_tx.clone());
        let _ = out_tx.send(WsFrame::Op {
            op: serde_json::json!({
                "type": "doc_snapshot", "content": content.unwrap_or_default()
            }),
        });
    }

    let (mut ws_tx, mut ws_rx) = socket.split();
    tokio::pin!(revoked);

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
                if let WsFrame::Op { op } = &frame {
                    if op.get("type").and_then(|v| v.as_str()) == Some("doc_content_update") {
                        let Some(content) = op.get("content").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if content.len() > 1_048_576 {
                            continue;
                        }
                        let _guard = hub.content_lock.lock().await;
                        let saved = sqlx::query(
                            "INSERT INTO document_content (document_id, content)
                             SELECT id, $2 FROM documents WHERE id = $1 AND is_deleted = false
                             ON CONFLICT (document_id) DO UPDATE SET content = EXCLUDED.content, updated_at = now()",
                        ).bind(document_id).bind(content).execute(&pool).await;
                        match saved {
                            Ok(result) if result.rows_affected() == 1 => {
                                hub.broadcast(&doc_id, frame)
                            }
                            Ok(_) => tracing::warn!(document = %doc_id, "document does not exist"),
                            Err(error) => {
                                tracing::error!(%error, document = %doc_id, "failed to save document")
                            }
                        }
                        continue;
                    }
                }
                if matches!(frame, WsFrame::Op { .. }) {
                    use ed_contracts::{topics::document as DT, EventMessage};
                    let envelope = EventMessage::new(
                        DT::UPDATED,
                        "doc.op",
                        serde_json::json!({ "doc_id": doc_id, "frame": frame.clone() }),
                        "doc-service",
                    );
                    let _ = outbox
                        .append(&ed_persistence_postgres::make_outbox(
                            DT::UPDATED,
                            "Document",
                            &doc_id,
                            &envelope,
                        ))
                        .await;
                }
                hub.broadcast(&doc_id, frame);
            }
            Message::Ping(p) => {
                let _ = ws_tx.send(Message::Pong(p)).await;
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    hub.unsubscribe(&doc_id, &out_tx);
}
