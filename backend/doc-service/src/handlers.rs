//! `doc-service` handlers -- real Postgres-backed CRUD + outbox.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Extension, Json,
};
use chrono::{DateTime, SecondsFormat, Utc};
use ed_auth::User;
use ed_contracts::{
    events::document::{DocumentCreatedEvent, DocumentDeletedEvent, DocumentUpdatedEvent},
    topics, EventMessage,
};
use ed_domain::{validate_name, Document};
use ed_errors::AppError;
use ed_persistence_postgres::make_outbox;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    access::{db_error, require_member, require_owner, Role},
    app::AppState,
};

const MAX_OWNED_DOCUMENTS: i64 = 1000;

#[derive(Debug, Serialize)]
pub struct DocumentOut {
    pub id: Uuid,
    pub title: String,
    pub version: i64,
    pub role: Role,
}

#[derive(Debug, Serialize)]
pub struct ListDocumentsOut {
    pub items: Vec<DocumentOut>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDocumentIn {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDocumentIn {
    pub title: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct ListQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

/// A cursor is `<created_at>:<id>` of the last item on the previous page.
fn format_cursor(created_at: DateTime<Utc>, id: Uuid) -> String {
    format!(
        "{}:{id}",
        created_at.to_rfc3339_opts(SecondsFormat::Micros, true)
    )
}

fn parse_cursor(cursor: &str) -> Result<(DateTime<Utc>, Uuid), AppError> {
    // The timestamp contains colons, the id does not: split at the last one.
    cursor
        .rsplit_once(':')
        .and_then(|(created_at, id)| {
            let created_at = DateTime::parse_from_rfc3339(created_at).ok()?;
            Some((created_at.with_timezone(&Utc), Uuid::parse_str(id).ok()?))
        })
        .ok_or_else(|| AppError::Validation("invalid cursor".into()))
}

pub async fn list_documents(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Query(q): Query<ListQuery>,
) -> Result<Json<ListDocumentsOut>, AppError> {
    let limit = q.limit.unwrap_or(200).clamp(1, 1000);
    let after = q.cursor.as_deref().map(parse_cursor).transpose()?;
    // Issue #224: cursor pagination via (created_at, id) -- avoids OFFSET
    // scans and stays correct when new rows are inserted.
    let rows = sqlx::query(
        "SELECT d.id, d.title, d.version_seq, d.created_at, m.role
         FROM documents d
         JOIN document_members m ON m.document_id = d.id AND m.user_id = $1
         WHERE d.is_deleted = false
           AND ($2::timestamptz IS NULL OR (d.created_at, d.id) < ($2::timestamptz, $3::uuid))
         ORDER BY d.created_at DESC, d.id DESC LIMIT $4",
    )
    .bind(user.id)
    .bind(after.map(|(created_at, _)| created_at))
    .bind(after.map(|(_, id)| id))
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(db_error)?;

    let items = rows
        .iter()
        .map(|row| {
            Ok(DocumentOut {
                id: row.try_get("id")?,
                title: row.try_get("title")?,
                version: row.try_get("version_seq")?,
                role: Role::from_column(row.try_get("role")?),
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()
        .map_err(db_error)?;
    let next_cursor = match rows.last() {
        Some(row) if rows.len() as i64 == limit => Some(format_cursor(
            row.try_get("created_at").map_err(db_error)?,
            row.try_get("id").map_err(db_error)?,
        )),
        _ => None,
    };
    Ok(Json(ListDocumentsOut { items, next_cursor }))
}

pub async fn create_document(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<CreateDocumentIn>,
) -> Result<(StatusCode, Json<DocumentOut>), AppError> {
    let domain = Document::new(body.title)?;
    let id: Uuid = domain.id().into();
    let owned: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM document_members m
         JOIN documents d ON d.id = m.document_id
         WHERE m.user_id = $1 AND m.role = 'owner' AND d.is_deleted = false",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await
    .map_err(db_error)?;
    if owned >= MAX_OWNED_DOCUMENTS {
        return Err(AppError::Validation(format!(
            "you already own {MAX_OWNED_DOCUMENTS} documents; delete some first"
        )));
    }

    let mut transaction = state.pool.begin().await.map_err(db_error)?;
    sqlx::query(
        "INSERT INTO documents (id, title, content_ref, version_seq, created_by, created_at, updated_at, is_deleted)
         VALUES ($1, $2, '', 0, $3, now(), now(), false)",
    )
    .bind(id)
    .bind(&domain.title)
    .bind(user.id)
    .execute(&mut *transaction)
    .await
    .map_err(db_error)?;
    sqlx::query(
        "INSERT INTO document_members (document_id, user_id, email, role)
         VALUES ($1, $2, $3, 'owner')",
    )
    .bind(id)
    .bind(user.id)
    .bind(&user.email)
    .execute(&mut *transaction)
    .await
    .map_err(db_error)?;
    transaction.commit().await.map_err(db_error)?;

    let event = EventMessage::new(
        topics::document::CREATED,
        topics::document::CREATED,
        DocumentCreatedEvent {
            document_id: id,
            title: domain.title.clone(),
            created_by: user.id,
            occurred_at: Utc::now(),
        },
        "doc-service",
    );
    publish(&state, topics::document::CREATED, id, &event).await;

    Ok((
        StatusCode::CREATED,
        Json(DocumentOut {
            id,
            title: domain.title,
            version: 0,
            role: Role::Owner,
        }),
    ))
}

pub async fn get_document(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentOut>, AppError> {
    let role = require_member(&state.pool, id, user.id).await?;
    let row = sqlx::query(
        "SELECT title, version_seq FROM documents WHERE id = $1 AND is_deleted = false",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_error)?
    .ok_or(AppError::NotFound)?;
    Ok(Json(DocumentOut {
        id,
        title: row.try_get("title").map_err(db_error)?,
        version: row.try_get("version_seq").map_err(db_error)?,
        role,
    }))
}

pub async fn delete_document(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    require_owner(&state.pool, id, user.id).await?;
    sqlx::query("UPDATE documents SET is_deleted = true, deleted_at = now() WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await
        .map_err(db_error)?;
    state.revocations.revoke(id, None);

    let event = EventMessage::new(
        topics::document::DELETED,
        topics::document::DELETED,
        DocumentDeletedEvent {
            document_id: id,
            deleted_by: user.id,
        },
        "doc-service",
    );
    publish(&state, topics::document::DELETED, id, &event).await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_document(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateDocumentIn>,
) -> Result<Json<DocumentOut>, AppError> {
    let title = validate_name(&body.title, "title")?;
    let role = require_member(&state.pool, id, user.id).await?;

    // Issue #246: collapse SELECT-then-UPDATE into one UPDATE ... RETURNING.
    let version: i64 = sqlx::query_scalar(
        "UPDATE documents SET title = $1, version_seq = version_seq + 1, updated_at = now()
         WHERE id = $2 AND is_deleted = false
         RETURNING version_seq",
    )
    .bind(&title)
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_error)?
    .ok_or(AppError::NotFound)?;

    let event = EventMessage::new(
        topics::document::UPDATED,
        topics::document::UPDATED,
        DocumentUpdatedEvent {
            document_id: id,
            title: title.clone(),
            new_version_seq: version as u64,
        },
        "doc-service",
    );
    publish(&state, topics::document::UPDATED, id, &event).await;

    Ok(Json(DocumentOut {
        id,
        title,
        version,
        role,
    }))
}

async fn publish<T: Serialize>(
    state: &AppState,
    topic: &str,
    document: Uuid,
    event: &EventMessage<T>,
) {
    let message = make_outbox::<T>(topic, "Document", &document.to_string(), event);
    if let Err(error) = state.outbox.append(&message).await {
        tracing::warn!(%error, %document, topic, "failed to record event");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trip_keeps_timestamp_and_id() {
        let created_at = DateTime::parse_from_rfc3339("2026-12-26T01:02:03.456789Z")
            .expect("timestamp")
            .with_timezone(&Utc);
        let id = Uuid::from_u128(7);
        let cursor = format_cursor(created_at, id);
        assert_eq!(parse_cursor(&cursor).expect("cursor"), (created_at, id));
    }

    #[test]
    fn parse_cursor_rejects_garbage() {
        assert!(parse_cursor("nonsense").is_err());
    }
}
