//! Postgres access shared by services: a pool per schema, and the outbox.

pub mod error;
pub mod outbox;
pub mod schema;
pub use error::PgError;
pub use outbox::{append, make_outbox, EfOutboxStore, OutboxMessage, OutboxStatus, OutboxStore};
pub use schema::connect_in_schema;
