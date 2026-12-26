//! Who may touch a document.

use ed_errors::AppError;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Member,
}

impl Role {
    pub fn from_column(value: &str) -> Self {
        if value == "owner" {
            Self::Owner
        } else {
            Self::Member
        }
    }
}

pub fn db_error(error: sqlx::Error) -> AppError {
    AppError::Internal(format!("pg: {error}"))
}

/// The caller's role. A document the caller may not see is reported as missing,
/// so that its existence is not disclosed.
pub async fn require_member(pool: &PgPool, document: Uuid, user: Uuid) -> Result<Role, AppError> {
    sqlx::query_scalar::<_, String>(
        "SELECT m.role FROM document_members m
         JOIN documents d ON d.id = m.document_id
         WHERE m.document_id = $1 AND m.user_id = $2 AND d.is_deleted = false",
    )
    .bind(document)
    .bind(user)
    .fetch_optional(pool)
    .await
    .map_err(db_error)?
    .map(|role| Role::from_column(&role))
    .ok_or(AppError::NotFound)
}

pub async fn require_owner(pool: &PgPool, document: Uuid, user: Uuid) -> Result<(), AppError> {
    match require_member(pool, document, user).await? {
        Role::Owner => Ok(()),
        Role::Member => Err(AppError::Forbidden("only the owner can do this".into())),
    }
}
