//! `ed-domain` -- pure domain types. NO infrastructure dependencies.
pub mod document;
pub mod entity;
pub mod error;
pub mod ids;
pub mod name;
pub mod room;
pub mod value_object;
pub use document::Document;
pub use entity::{AuditableEntity, Entity, IAggregateRoot, IRowStamped};
pub use error::{DomainError, DomainResult};
pub use ids::{ClientId, DocumentId, RoomId, UserId};
pub use name::{validate_name, MAX_NAME_CHARS};
pub use room::Room;
pub use value_object::ValueObject;
