//! Live collaboration between the members of a document or room.
//!
//! Clients speak the Yjs sync protocol (`y-websocket`). The server stores the
//! updates it receives and passes them on; it never has to understand what is
//! inside a document, and concurrent edits merge on every client.

mod hub;
mod protocol;
mod session;

pub use hub::{Hub, Member};
pub use protocol::{merge, seed_text};
pub use session::{serve, Frame, UpdateLog, ACCESS_REMOVED, MAX_MESSAGE_BYTES};
