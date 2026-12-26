use crate::entity::AuditableEntity;
use crate::error::DomainResult;
use crate::ids::DocumentId;
use crate::name::validate_name;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    #[serde(flatten)]
    pub audit: AuditableEntity<DocumentId>,
    pub title: String,
    pub content_ref: String,
    pub version_seq: u64,
}
impl Document {
    pub fn new(title: String) -> DomainResult<Self> {
        let title = validate_name(&title, "title")?;
        Ok(Self {
            audit: AuditableEntity::new(DocumentId::new()),
            title,
            content_ref: String::new(),
            version_seq: 0,
        })
    }
    pub fn id(&self) -> DocumentId {
        self.audit.entity.id
    }
    pub fn set_title(&mut self, t: String) -> DomainResult<()> {
        self.title = validate_name(&t, "title")?;
        self.audit.entity.version += 1;
        Ok(())
    }
}

/// Documents are entities: two values are the same document when their ids match.
impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.audit.entity == other.audit.entity
    }
}
impl Eq for Document {}
