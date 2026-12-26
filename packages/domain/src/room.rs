use crate::entity::AuditableEntity;
use crate::error::DomainResult;
use crate::ids::{RoomId, UserId};
use crate::name::validate_name;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    #[serde(flatten)]
    pub audit: AuditableEntity<RoomId>,
    pub name: String,
    pub created_by: UserId,
    pub latex_source: Option<String>,
    pub snapshot_seq: u64,
}
impl Room {
    pub fn new(name: String, created_by: UserId) -> DomainResult<Self> {
        let name = validate_name(&name, "name")?;
        Ok(Self {
            audit: AuditableEntity::new(RoomId::new()),
            name,
            created_by,
            latex_source: None,
            snapshot_seq: 0,
        })
    }
    pub fn id(&self) -> RoomId {
        self.audit.entity.id
    }
    pub fn rename(&mut self, new_name: String) -> DomainResult<()> {
        self.name = validate_name(&new_name, "name")?;
        self.audit.entity.version += 1;
        Ok(())
    }
    pub fn set_latex_source(&mut self, src: Option<String>) {
        self.latex_source = src;
        self.audit.entity.version += 1;
    }
}

/// Rooms are entities: two values are the same room when their ids match.
impl PartialEq for Room {
    fn eq(&self, other: &Self) -> bool {
        self.audit.entity == other.audit.entity
    }
}
impl Eq for Room {}
