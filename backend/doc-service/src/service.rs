//! The rules of documents: who may do what, and which events a change records.

use chrono::{DateTime, Utc};
use ed_auth::{IdentityClient, Revocations, User};
use ed_contracts::{
    events::document::{DocumentCreatedEvent, DocumentDeletedEvent, DocumentUpdatedEvent},
    topics, EventMessage,
};
use ed_domain::validate_name;
use ed_errors::{AppError, AppResult};
use ed_persistence_postgres::make_outbox;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    model::{Document, Member, Role},
    repository,
};

const MAX_OWNED_DOCUMENTS: i64 = 1000;
const MAX_MEMBERS: i64 = 50;
pub const MAX_CONTENT_BYTES: usize = 1024 * 1024;

#[derive(Clone)]
pub struct DocumentService {
    pool: PgPool,
    identity: IdentityClient,
    revocations: Revocations,
}

impl DocumentService {
    pub fn new(pool: PgPool, identity: IdentityClient) -> Self {
        Self {
            pool,
            identity,
            revocations: Revocations::default(),
        }
    }

    /// The document as `user` sees it. One the user may not see is reported as
    /// missing, so that its existence is not disclosed.
    pub async fn get(&self, user: Uuid, id: Uuid) -> AppResult<Document> {
        repository::find(&self.pool, user, id)
            .await
            .map_err(storage)?
            .ok_or(AppError::NotFound)
    }

    async fn require_owner(&self, user: Uuid, id: Uuid) -> AppResult<Document> {
        let document = self.get(user, id).await?;
        match document.role {
            Role::Owner => Ok(document),
            Role::Member => Err(owner_only()),
        }
    }

    pub async fn list(
        &self,
        user: Uuid,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> AppResult<Vec<Document>> {
        repository::list(&self.pool, user, after, limit)
            .await
            .map_err(storage)
    }

    pub async fn create(&self, user: &User, title: &str) -> AppResult<Document> {
        let title = validate_name(title, "title")?;
        let id = Uuid::new_v4();
        let mut transaction = self.pool.begin().await.map_err(storage)?;
        let owned = repository::count_owned(&mut transaction, user.id)
            .await
            .map_err(storage)?;
        if owned >= MAX_OWNED_DOCUMENTS {
            return Err(AppError::Validation(format!(
                "you already own {MAX_OWNED_DOCUMENTS} documents; delete some first"
            )));
        }
        repository::insert(&mut transaction, id, &title, user)
            .await
            .map_err(storage)?;
        record(
            &mut transaction,
            topics::document::CREATED,
            id,
            DocumentCreatedEvent {
                document_id: id,
                title,
                created_by: user.id,
                occurred_at: Utc::now(),
            },
        )
        .await?;
        transaction.commit().await.map_err(storage)?;
        self.get(user.id, id).await
    }

    pub async fn rename(&self, user: Uuid, id: Uuid, title: &str) -> AppResult<Document> {
        let title = validate_name(title, "title")?;
        let document = self.get(user, id).await?;
        let mut transaction = self.pool.begin().await.map_err(storage)?;
        let version = repository::rename(&mut transaction, id, &title)
            .await
            .map_err(storage)?
            .ok_or(AppError::NotFound)?;
        record(
            &mut transaction,
            topics::document::UPDATED,
            id,
            DocumentUpdatedEvent {
                document_id: id,
                title: title.clone(),
                new_version_seq: version.unsigned_abs(),
            },
        )
        .await?;
        transaction.commit().await.map_err(storage)?;
        Ok(Document {
            title,
            version_seq: version,
            ..document
        })
    }

    pub async fn delete(&self, user: Uuid, id: Uuid) -> AppResult<()> {
        self.require_owner(user, id).await?;
        let mut transaction = self.pool.begin().await.map_err(storage)?;
        repository::soft_delete(&mut transaction, id)
            .await
            .map_err(storage)?;
        record(
            &mut transaction,
            topics::document::DELETED,
            id,
            DocumentDeletedEvent {
                document_id: id,
                deleted_by: user,
            },
        )
        .await?;
        transaction.commit().await.map_err(storage)?;
        self.revocations.revoke(id, None);
        Ok(())
    }

    pub async fn members(&self, user: Uuid, id: Uuid) -> AppResult<Vec<Member>> {
        self.get(user, id).await?;
        repository::members(&self.pool, id).await.map_err(storage)
    }

    pub async fn invite(&self, user: Uuid, id: Uuid, email: &str) -> AppResult<Member> {
        self.require_owner(user, id).await?;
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
        let count = repository::count_members(&self.pool, id)
            .await
            .map_err(storage)?;
        if count >= MAX_MEMBERS {
            return Err(AppError::Validation(format!(
                "a document can be shared with at most {MAX_MEMBERS} people"
            )));
        }
        repository::add_member(&self.pool, id, &invited)
            .await
            .map_err(storage)
    }

    /// The owner removes people; a member may remove themselves.
    pub async fn remove_member(&self, user: Uuid, id: Uuid, member: Uuid) -> AppResult<()> {
        let document = self.get(user, id).await?;
        if document.role != Role::Owner && member != user {
            return Err(owner_only());
        }
        let removed = repository::remove_member(&self.pool, id, member)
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

    pub async fn content(&self, id: Uuid) -> AppResult<String> {
        repository::content(&self.pool, id).await.map_err(storage)
    }

    pub async fn save_content(&self, id: Uuid, content: &str) -> AppResult<()> {
        if !repository::save_content(&self.pool, id, content)
            .await
            .map_err(storage)?
        {
            return Err(AppError::NotFound);
        }
        Ok(())
    }
}

/// Records an event in the transaction of the change it describes.
async fn record<T: Serialize>(
    connection: &mut PgConnection,
    topic: &str,
    document: Uuid,
    data: T,
) -> AppResult<()> {
    let event = EventMessage::new(topic, topic, data, "doc-service");
    let message = make_outbox(topic, "Document", &document.to_string(), &event);
    ed_persistence_postgres::append(connection, &message)
        .await
        .map_err(|error| AppError::Internal(format!("outbox: {error}")))
}

fn owner_only() -> AppError {
    AppError::Forbidden("only the owner can do this".into())
}

fn storage(error: sqlx::Error) -> AppError {
    AppError::Internal(format!("postgres: {error}"))
}
