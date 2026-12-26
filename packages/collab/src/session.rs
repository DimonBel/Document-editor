//! One member's connection, from the first sync until it leaves.

use std::{fmt::Display, future::Future, sync::Arc};

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use uuid::Uuid;
use yrs::{
    sync::{Message as SyncProtocol, SyncMessage},
    updates::decoder::Decode,
};

use crate::{
    hub::Member,
    protocol::{self, Presence},
    Hub,
};

/// Close code telling the client that its access was taken away.
pub const ACCESS_REMOVED: u16 = 4403;
/// Close code telling the client that its document can grow no further.
const TOO_LARGE: u16 = 4413;
/// Close code asking the client to reconnect.
const TRY_AGAIN: u16 = 1013;

/// A stored document may not grow past this.
const MAX_DOCUMENT_BYTES: usize = 4 * 1024 * 1024;
/// Past the limit, small edits such as deletions are still taken.
const SMALL_UPDATE_BYTES: usize = 4 * 1024;
/// The largest message read. Well above the document limit, so that a client
/// sending too much is told why instead of being cut off and trying again.
pub const MAX_MESSAGE_BYTES: usize = 4 * MAX_DOCUMENT_BYTES;
/// Stored updates are merged into one once there are this many.
const COMPACT_AFTER: usize = 200;

/// What members of one room send each other.
#[derive(Clone)]
pub struct Frame {
    /// The member who should not get it back, if any.
    except: Option<u64>,
    bytes: Arc<[u8]>,
}

/// Where the updates of each document are kept.
pub trait UpdateLog: Send + Sync + 'static {
    type Error: Display + Send;

    fn load(&self, id: Uuid) -> impl Future<Output = Result<Vec<Vec<u8>>, Self::Error>> + Send;

    fn append(
        &self,
        id: Uuid,
        update: &[u8],
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Replaces the stored updates with one that has the same effect.
    fn compact(&self, id: Uuid) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

/// Why a connection has to end.
struct Close(u16, &'static str);

struct Session<'a, L> {
    log: &'a L,
    hub: &'a Hub<Frame>,
    id: Uuid,
    member: u64,
    /// Roughly how large the stored document is.
    size: usize,
    /// What this connection last said about itself.
    presence: Option<Presence>,
}

/// Runs the connection of a member whose access was already checked.
/// `revoked` resolves when that access is taken away.
pub async fn serve<L: UpdateLog>(
    mut socket: WebSocket,
    log: &L,
    hub: &Hub<Frame>,
    id: Uuid,
    revoked: impl Future<Output = ()>,
) {
    // Join before reading the log, so that no update falls between the two.
    let mut member = hub.join(id);
    let mut session = Session {
        log,
        hub,
        id,
        member: member.id(),
        size: 0,
        presence: None,
    };
    let result = session.run(&mut socket, &mut member, revoked).await;
    // Tell the others at once that this cursor is gone.
    if let Some(removal) = session.presence.as_ref().map(Presence::removal) {
        session.share(removal, Some(session.member));
    }
    if let Err(Close(code, reason)) = result {
        let frame = CloseFrame {
            code,
            reason: reason.into(),
        };
        let _ = socket.send(Message::Close(Some(frame))).await;
    }
}

impl<L: UpdateLog> Session<'_, L> {
    async fn run(
        &mut self,
        socket: &mut WebSocket,
        member: &mut Member<Frame>,
        revoked: impl Future<Output = ()>,
    ) -> Result<(), Close> {
        let state = self.open().await?;
        self.size = state.len();
        send(socket, protocol::sync_step_1(&state).map_err(corrupt)?).await?;
        // Ask those already here to say where their cursors are.
        self.share(protocol::awareness_query(), Some(self.member));

        tokio::pin!(revoked);
        loop {
            tokio::select! {
                () = &mut revoked => return Err(Close(ACCESS_REMOVED, "access removed")),
                queued = member.recv() => {
                    let frame = queued.ok_or(Close(TRY_AGAIN, "too far behind"))?;
                    if frame.except != Some(self.member) {
                        send(socket, frame.bytes.to_vec()).await?;
                    }
                }
                incoming = socket.recv() => match incoming {
                    Some(Ok(Message::Binary(bytes))) => self.receive(socket, bytes).await?,
                    Some(Ok(Message::Close(_))) | None => return Ok(()),
                    Some(Err(error)) => {
                        tracing::warn!(%error, "collaboration socket failed");
                        return Ok(());
                    }
                    Some(Ok(_)) => {}
                },
            }
        }
    }

    /// The stored document, merged for the next reader if it needs it.
    async fn open(&self) -> Result<Vec<u8>, Close> {
        let updates = self.log.load(self.id).await.map_err(unavailable)?;
        let state = protocol::merge(&updates).map_err(corrupt)?;
        if updates.len() > COMPACT_AFTER {
            self.log.compact(self.id).await.map_err(unavailable)?;
        }
        Ok(state)
    }

    async fn receive(&mut self, socket: &mut WebSocket, bytes: Vec<u8>) -> Result<(), Close> {
        let Ok(message) = SyncProtocol::decode_v1(&bytes) else {
            return Ok(());
        };
        match message {
            SyncProtocol::Sync(SyncMessage::SyncStep1(theirs)) => {
                let state = self.open().await?;
                send(
                    socket,
                    protocol::sync_step_2(&state, &theirs).map_err(corrupt)?,
                )
                .await
            }
            SyncProtocol::Sync(SyncMessage::SyncStep2(update) | SyncMessage::Update(update)) => {
                self.store(update).await?;
                // Lets the client say truthfully that the change is saved.
                send(socket, protocol::saved_message()).await
            }
            // Cursors and presence are only passed on. The sender gets its own
            // back too, so that a member who is alone still hears from us.
            SyncProtocol::Awareness(update) => {
                Presence::note(&mut self.presence, &update);
                self.share(bytes, None);
                Ok(())
            }
            SyncProtocol::AwarenessQuery => {
                self.share(bytes, Some(self.member));
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Saves an update and only then passes it on.
    async fn store(&mut self, update: Vec<u8>) -> Result<(), Close> {
        if protocol::is_empty(&update) || !protocol::is_valid(&update) {
            return Ok(());
        }
        if self.size + update.len() > MAX_DOCUMENT_BYTES && update.len() > SMALL_UPDATE_BYTES {
            // The estimate counts history that merging may remove.
            self.log.compact(self.id).await.map_err(unavailable)?;
            self.size = self.open().await?.len();
            if self.size + update.len() > MAX_DOCUMENT_BYTES {
                return Err(Close(TOO_LARGE, "document too large"));
            }
        }
        self.log
            .append(self.id, &update)
            .await
            .map_err(unavailable)?;
        self.size += update.len();
        self.share(protocol::update_message(update), Some(self.member));
        Ok(())
    }

    fn share(&self, bytes: Vec<u8>, except: Option<u64>) {
        self.hub.broadcast(
            self.id,
            Frame {
                except,
                bytes: bytes.into(),
            },
        );
    }
}

async fn send(socket: &mut WebSocket, bytes: Vec<u8>) -> Result<(), Close> {
    socket
        .send(Message::Binary(bytes))
        .await
        .map_err(|_| Close(TRY_AGAIN, "send failed"))
}

/// The client keeps its changes and sends them again after reconnecting.
fn unavailable(error: impl Display) -> Close {
    tracing::error!(%error, "collaboration storage failed");
    Close(TRY_AGAIN, "storage unavailable")
}

fn corrupt(error: impl Display) -> Close {
    tracing::error!(%error, "stored updates could not be read");
    Close(TRY_AGAIN, "document unreadable")
}
