//! HTTP for documents and their members.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Extension, Json,
};
use chrono::{DateTime, SecondsFormat, Utc};
use ed_auth::User;
use ed_errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    app::AppState,
    model::{Document, Member, Role},
};

#[derive(Debug, Serialize)]
pub struct DocumentOut {
    pub id: Uuid,
    pub title: String,
    pub version: i64,
    pub role: Role,
}

impl From<Document> for DocumentOut {
    fn from(document: Document) -> Self {
        Self {
            id: document.id,
            title: document.title,
            version: document.version_seq,
            role: document.role,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ListDocumentsOut {
    pub items: Vec<DocumentOut>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TitleIn {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct InviteIn {
    pub email: String,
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

fn parse_cursor(cursor: &str) -> AppResult<(DateTime<Utc>, Uuid)> {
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
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Query(query): Query<ListQuery>,
) -> AppResult<Json<ListDocumentsOut>> {
    let limit = query.limit.unwrap_or(200).clamp(1, 1000);
    let after = query.cursor.as_deref().map(parse_cursor).transpose()?;
    let documents = app.documents.list(user.id, after, limit).await?;
    let next_cursor = documents
        .last()
        .filter(|_| documents.len() as i64 == limit)
        .map(|last| format_cursor(last.created_at, last.id));
    Ok(Json(ListDocumentsOut {
        items: documents.into_iter().map(DocumentOut::from).collect(),
        next_cursor,
    }))
}

pub async fn create_document(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<TitleIn>,
) -> AppResult<(StatusCode, Json<DocumentOut>)> {
    let document = app.documents.create(&user, &body.title).await?;
    Ok((StatusCode::CREATED, Json(document.into())))
}

pub async fn get_document(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<DocumentOut>> {
    Ok(Json(app.documents.get(user.id, id).await?.into()))
}

pub async fn update_document(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<TitleIn>,
) -> AppResult<Json<DocumentOut>> {
    let document = app.documents.rename(user.id, id, &body.title).await?;
    Ok(Json(document.into()))
}

pub async fn delete_document(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    app.documents.delete(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize)]
pub struct LegacyContentOut {
    pub content: Option<String>,
}

pub async fn legacy_content(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<LegacyContentOut>> {
    let content = app.documents.legacy_content(user.id, id).await?;
    Ok(Json(LegacyContentOut { content }))
}

pub async fn list_members(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<Member>>> {
    Ok(Json(app.documents.members(user.id, id).await?))
}

pub async fn add_member(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<InviteIn>,
) -> AppResult<(StatusCode, Json<Member>)> {
    let member = app.documents.invite(user.id, id, &body.email).await?;
    Ok((StatusCode::CREATED, Json(member)))
}

pub async fn remove_member(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path((id, member)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    app.documents.remove_member(user.id, id, member).await?;
    Ok(StatusCode::NO_CONTENT)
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
