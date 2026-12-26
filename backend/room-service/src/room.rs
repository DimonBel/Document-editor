//! The stored room and who may touch it.

use ed_errors::AppError;
use ed_persistence_mongo::{AuditFields, CollectionName, MongoRepo};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Member,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    pub user_id: String,
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomDoc {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub created_by: String,
    pub latex_source: Option<String>,
    #[serde(default)]
    pub commits: Vec<LatexCommit>,
    pub snapshot_seq: i64,
    pub audit: AuditFields,
    /// Rooms created before access control existed have no members and are
    /// therefore visible to nobody.
    #[serde(default)]
    pub members: Vec<Member>,
}

impl RoomDoc {
    pub fn role_of(&self, user: Uuid) -> Option<Role> {
        let user = user.to_string();
        self.members
            .iter()
            .find(|member| member.user_id == user)
            .map(|member| member.role)
    }
}

impl CollectionName for RoomDoc {
    const COLLECTION: &'static str = "rooms";
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatexCommit {
    pub id: String,
    pub author: String,
    pub timestamp: i64,
    #[serde(rename = "latexContent")]
    pub latex_content: String,
    #[serde(rename = "annotationCount")]
    pub annotation_count: i64,
}

pub fn db_error(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("mongo: {error}"))
}

/// Matches the room only while it exists and `user` belongs to it.
pub fn visible_to(room: Uuid, user: Uuid) -> bson::Document {
    bson::doc! {
        "_id": room.to_string(),
        "audit.is_deleted": { "$ne": true },
        "members.user_id": user.to_string(),
    }
}

/// A room the caller may not see is reported as missing, so that its existence
/// is not disclosed.
pub async fn require_member(
    repo: &MongoRepo<RoomDoc>,
    room: Uuid,
    user: Uuid,
) -> Result<(RoomDoc, Role), AppError> {
    let doc = repo
        .collection()
        .find_one(visible_to(room, user))
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let role = doc.role_of(user).ok_or(AppError::NotFound)?;
    Ok((doc, role))
}

pub async fn require_owner(
    repo: &MongoRepo<RoomDoc>,
    room: Uuid,
    user: Uuid,
) -> Result<RoomDoc, AppError> {
    match require_member(repo, room, user).await? {
        (doc, Role::Owner) => Ok(doc),
        _ => Err(AppError::Forbidden("only the owner can do this".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room_owned_by(owner: Uuid) -> RoomDoc {
        RoomDoc {
            id: Uuid::from_u128(1).to_string(),
            name: "board".into(),
            created_by: owner.to_string(),
            latex_source: None,
            commits: Vec::new(),
            snapshot_seq: 0,
            audit: AuditFields::new(),
            members: vec![Member {
                user_id: owner.to_string(),
                email: "owner@example.test".into(),
                role: Role::Owner,
            }],
        }
    }

    #[test]
    fn role_of_distinguishes_members_from_strangers() {
        let owner = Uuid::from_u128(2);
        let room = room_owned_by(owner);
        assert_eq!(room.role_of(owner), Some(Role::Owner));
        assert_eq!(room.role_of(Uuid::from_u128(3)), None);
    }

    #[test]
    fn rooms_without_members_are_visible_to_nobody() {
        let stored = bson::doc! {
            "_id": "legacy", "name": "old", "created_by": "x", "latex_source": null,
            "snapshot_seq": 0_i64,
            "audit": {
                "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z",
                "is_deleted": false, "deleted_at": null,
            },
        };
        let room: RoomDoc = bson::from_document(stored).expect("legacy room");
        assert_eq!(room.role_of(Uuid::from_u128(2)), None);
    }
}
