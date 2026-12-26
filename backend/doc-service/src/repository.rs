//! The SQL of the document service. Rules live in the service layer.

use chrono::{DateTime, Utc};
use ed_auth::User;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::model::{Document, Member};

const SELECT_VISIBLE: &str = "SELECT d.id, d.title, d.version_seq, m.role, d.created_at
     FROM documents d
     JOIN document_members m ON m.document_id = d.id AND m.user_id = $1
     WHERE d.is_deleted = false";

pub async fn find(pool: &PgPool, user: Uuid, document: Uuid) -> sqlx::Result<Option<Document>> {
    sqlx::query_as(&format!("{SELECT_VISIBLE} AND d.id = $2"))
        .bind(user)
        .bind(document)
        .fetch_optional(pool)
        .await
}

/// Newest first, starting after the `(created_at, id)` of `after`.
pub async fn list(
    pool: &PgPool,
    user: Uuid,
    after: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Document>> {
    sqlx::query_as(&format!(
        "{SELECT_VISIBLE}
           AND ($2::timestamptz IS NULL OR (d.created_at, d.id) < ($2::timestamptz, $3::uuid))
         ORDER BY d.created_at DESC, d.id DESC LIMIT $4"
    ))
    .bind(user)
    .bind(after.map(|(created_at, _)| created_at))
    .bind(after.map(|(_, id)| id))
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn count_owned(connection: &mut PgConnection, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM document_members m
         JOIN documents d ON d.id = m.document_id
         WHERE m.user_id = $1 AND m.role = 'owner' AND d.is_deleted = false",
    )
    .bind(user)
    .fetch_one(connection)
    .await
}

/// Inserts the document and makes `owner` its owner.
pub async fn insert(
    connection: &mut PgConnection,
    id: Uuid,
    title: &str,
    owner: &User,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO documents (id, title, content_ref, version_seq, created_by)
         VALUES ($1, $2, '', 0, $3)",
    )
    .bind(id)
    .bind(title)
    .bind(owner.id)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "INSERT INTO document_members (document_id, user_id, email, role)
         VALUES ($1, $2, $3, 'owner')",
    )
    .bind(id)
    .bind(owner.id)
    .bind(&owner.email)
    .execute(connection)
    .await?;
    Ok(())
}

/// Returns the new version, or `None` when the document is gone.
pub async fn rename(
    connection: &mut PgConnection,
    id: Uuid,
    title: &str,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "UPDATE documents SET title = $2, version_seq = version_seq + 1, updated_at = now()
         WHERE id = $1 AND is_deleted = false
         RETURNING version_seq",
    )
    .bind(id)
    .bind(title)
    .fetch_optional(connection)
    .await
}

pub async fn soft_delete(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE documents SET is_deleted = true, deleted_at = now() WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn members(pool: &PgPool, document: Uuid) -> sqlx::Result<Vec<Member>> {
    sqlx::query_as(
        "SELECT user_id, email, role FROM document_members
         WHERE document_id = $1 ORDER BY role = 'owner' DESC, added_at, email",
    )
    .bind(document)
    .fetch_all(pool)
    .await
}

pub async fn count_members(pool: &PgPool, document: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM document_members WHERE document_id = $1")
        .bind(document)
        .fetch_one(pool)
        .await
}

/// Adding someone who is already there keeps their role.
pub async fn add_member(pool: &PgPool, document: Uuid, user: &User) -> sqlx::Result<Member> {
    sqlx::query_as(
        "INSERT INTO document_members (document_id, user_id, email, role)
         VALUES ($1, $2, $3, 'member')
         ON CONFLICT (document_id, user_id) DO UPDATE SET email = EXCLUDED.email
         RETURNING user_id, email, role",
    )
    .bind(document)
    .bind(user.id)
    .bind(&user.email)
    .fetch_one(pool)
    .await
}

/// Removes an invited member; the owner cannot be removed.
pub async fn remove_member(pool: &PgPool, document: Uuid, user: Uuid) -> sqlx::Result<bool> {
    let removed = sqlx::query(
        "DELETE FROM document_members
         WHERE document_id = $1 AND user_id = $2 AND role = 'member'",
    )
    .bind(document)
    .bind(user)
    .execute(pool)
    .await?;
    Ok(removed.rows_affected() == 1)
}

pub async fn content(pool: &PgPool, document: Uuid) -> sqlx::Result<String> {
    let content = sqlx::query_scalar("SELECT content FROM document_content WHERE document_id = $1")
        .bind(document)
        .fetch_optional(pool)
        .await?;
    Ok(content.unwrap_or_default())
}

/// Returns false when the document no longer exists.
pub async fn save_content(pool: &PgPool, document: Uuid, content: &str) -> sqlx::Result<bool> {
    let saved = sqlx::query(
        "INSERT INTO document_content (document_id, content)
         SELECT id, $2 FROM documents WHERE id = $1 AND is_deleted = false
         ON CONFLICT (document_id) DO UPDATE SET content = EXCLUDED.content, updated_at = now()",
    )
    .bind(document)
    .bind(content)
    .execute(pool)
    .await?;
    Ok(saved.rows_affected() == 1)
}
