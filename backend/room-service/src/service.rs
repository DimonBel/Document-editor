//! The rules of rooms: who may do what.

use ed_auth::{IdentityClient, Revocations, User};
use ed_domain::{validate_name, Room, UserId};
use ed_errors::{AppError, AppResult};
use ed_persistence_mongo::AuditFields;
use uuid::Uuid;

use crate::{
    repository::RoomRepository,
    room::{LatexCommit, Member, Role, RoomDoc},
};

const MAX_OWNED_ROOMS: u64 = 200;
const MAX_MEMBERS: usize = 50;
const MAX_LISTED: i64 = 200;
/// A Mongo document holds at most 16 MiB, so the history is bounded.
const MAX_COMMITS: i32 = 50;
const MAX_COMMIT_BYTES: usize = 256 * 1024;

pub struct NewCommit {
    pub id: String,
    pub timestamp: i64,
    pub latex_content: String,
    pub annotation_count: i64,
}

#[derive(Clone)]
pub struct RoomService {
    repository: RoomRepository,
    identity: IdentityClient,
    revocations: Revocations,
}

impl RoomService {
    pub fn new(repository: RoomRepository, identity: IdentityClient) -> Self {
        Self {
            repository,
            identity,
            revocations: Revocations::default(),
        }
    }

    pub async fn ready(&self) -> bool {
        self.repository.ping().await.is_ok()
    }

    /// The room and the role of `user` in it. A room the user may not see is
    /// reported as missing, so that its existence is not disclosed.
    pub async fn get(&self, user: Uuid, id: Uuid) -> AppResult<(RoomDoc, Role)> {
        let room = self
            .repository
            .find_visible(id, user)
            .await
            .map_err(storage)?
            .ok_or(AppError::NotFound)?;
        let role = room.role_of(user).ok_or(AppError::NotFound)?;
        Ok((room, role))
    }

    async fn require_owner(&self, user: Uuid, id: Uuid) -> AppResult<RoomDoc> {
        match self.get(user, id).await? {
            (room, Role::Owner) => Ok(room),
            _ => Err(owner_only()),
        }
    }

    pub async fn list(&self, user: Uuid) -> AppResult<Vec<(RoomDoc, Role)>> {
        let rooms = self
            .repository
            .list_for(user, MAX_LISTED)
            .await
            .map_err(storage)?;
        Ok(rooms
            .into_iter()
            .filter_map(|room| {
                let role = room.role_of(user)?;
                Some((room, role))
            })
            .collect())
    }

    pub async fn create(&self, user: &User, name: String) -> AppResult<RoomDoc> {
        let room = Room::new(name, UserId::from(user.id))?;
        let owned = self
            .repository
            .count_owned(user.id)
            .await
            .map_err(storage)?;
        if owned >= MAX_OWNED_ROOMS {
            return Err(AppError::Validation(format!(
                "you already own {MAX_OWNED_ROOMS} rooms; delete some first"
            )));
        }
        let stored = RoomDoc {
            id: room.id().to_string(),
            name: room.name.clone(),
            created_by: user.id.to_string(),
            latex_source: None,
            commits: Vec::new(),
            snapshot_seq: 0,
            audit: AuditFields::new(),
            members: vec![Member {
                user_id: user.id.to_string(),
                email: user.email.clone(),
                role: Role::Owner,
            }],
        };
        self.repository.insert(&stored).await.map_err(storage)?;
        Ok(stored)
    }

    /// Any member may rename a room, as with documents.
    pub async fn rename(&self, user: Uuid, id: Uuid, name: &str) -> AppResult<(RoomDoc, Role)> {
        let name = validate_name(name, "name")?;
        self.get(user, id).await?;
        self.repository
            .rename(id, user, &name)
            .await
            .map_err(storage)?;
        self.get(user, id).await
    }

    /// The author is not part of the request: it is the signed-in user.
    pub async fn commit(
        &self,
        user: &User,
        id: Uuid,
        commit: NewCommit,
    ) -> AppResult<(RoomDoc, Role)> {
        if commit.id.is_empty() || commit.id.len() > 128 || commit.annotation_count < 0 {
            return Err(AppError::Validation("invalid commit".into()));
        }
        if commit.latex_content.len() > MAX_COMMIT_BYTES {
            return Err(AppError::Validation(
                "the document is larger than 256 KiB and cannot be committed".into(),
            ));
        }
        self.get(user.id, id).await?;
        let commit = LatexCommit {
            id: commit.id,
            author: user.email.clone(),
            timestamp: commit.timestamp,
            latex_content: commit.latex_content,
            annotation_count: commit.annotation_count,
        };
        self.repository
            .push_commit(id, user.id, &commit, MAX_COMMITS)
            .await
            .map_err(storage)?;
        self.get(user.id, id).await
    }

    pub async fn delete(&self, user: Uuid, id: Uuid) -> AppResult<()> {
        self.require_owner(user, id).await?;
        self.repository
            .soft_delete(id, user)
            .await
            .map_err(storage)?;
        self.revocations.revoke(id, None);
        Ok(())
    }

    pub async fn members(&self, user: Uuid, id: Uuid) -> AppResult<Vec<Member>> {
        Ok(self.get(user, id).await?.0.members)
    }

    /// Inviting the owner or an existing member changes nothing.
    pub async fn invite(&self, user: Uuid, id: Uuid, email: &str) -> AppResult<Member> {
        let room = self.require_owner(user, id).await?;
        let invited = self
            .identity
            .find_by_email(email)
            .await
            .map_err(|error| AppError::Infra(format!("identity: {error}")))?
            .ok_or_else(|| {
                AppError::Validation(
                    "no account uses that email; ask the person to sign up first".into(),
                )
            })?;
        let existing = room.role_of(invited.id);
        if existing.is_none() && room.members.len() >= MAX_MEMBERS {
            return Err(AppError::Validation(format!(
                "a room can be shared with at most {MAX_MEMBERS} people"
            )));
        }
        let member = Member {
            user_id: invited.id.to_string(),
            email: invited.email,
            role: existing.unwrap_or(Role::Member),
        };
        if existing.is_none() {
            self.repository
                .add_member(id, user, &member)
                .await
                .map_err(storage)?;
        }
        Ok(member)
    }

    /// The owner removes people; a member may remove themselves.
    pub async fn remove_member(&self, user: Uuid, id: Uuid, member: Uuid) -> AppResult<()> {
        let (_, role) = self.get(user, id).await?;
        if role != Role::Owner && member != user {
            return Err(owner_only());
        }
        let removed = self
            .repository
            .remove_member(id, user, member)
            .await
            .map_err(storage)?;
        if !removed {
            return Err(AppError::Validation(
                "that person is not an invited member".into(),
            ));
        }
        self.revocations.revoke(id, Some(member));
        Ok(())
    }

    /// Resolves when `user` loses access. Call before checking access, so that
    /// a removal made in between is not missed.
    pub fn watch(&self, id: Uuid, user: Uuid) -> impl std::future::Future<Output = ()> {
        self.revocations.watch(id, user)
    }
}

fn owner_only() -> AppError {
    AppError::Forbidden("only the owner can do this".into())
}

fn storage(error: mongodb::error::Error) -> AppError {
    AppError::Internal(format!("mongo: {error}"))
}
