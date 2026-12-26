//! Sharing a document with other accounts.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use ed_auth::User;
use ed_errors::AppError;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    access::{db_error, require_member, require_owner, Role},
    app::AppState,
};

const MAX_MEMBERS: i64 = 50;

#[derive(Debug, Serialize)]
pub struct Member {
    pub user_id: Uuid,
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Deserialize)]
pub struct InviteIn {
    pub email: String,
}

pub async fn list_members(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Member>>, AppError> {
    require_member(&state.pool, id, user.id).await?;
    let rows = sqlx::query(
        "SELECT user_id, email, role FROM document_members
         WHERE document_id = $1 ORDER BY role = 'owner' DESC, added_at, email",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_error)?;
    let members = rows
        .iter()
        .map(|row| {
            Ok(Member {
                user_id: row.try_get("user_id")?,
                email: row.try_get("email")?,
                role: Role::from_column(row.try_get("role")?),
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()
        .map_err(db_error)?;
    Ok(Json(members))
}

pub async fn add_member(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<InviteIn>,
) -> Result<(StatusCode, Json<Member>), AppError> {
    require_owner(&state.pool, id, user.id).await?;
    let invited = state
        .identity
        .find_by_email(&body.email)
        .await
        .map_err(|error| AppError::Infra(format!("identity: {error}")))?
        .ok_or_else(|| {
            AppError::Validation(
                "no account uses that email; ask the person to sign up first".into(),
            )
        })?;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM document_members WHERE document_id = $1")
            .bind(id)
            .fetch_one(&state.pool)
            .await
            .map_err(db_error)?;
    if count >= MAX_MEMBERS {
        return Err(AppError::Validation(format!(
            "a document can be shared with at most {MAX_MEMBERS} people"
        )));
    }
    // Inviting the owner or an existing member changes nothing.
    let role: String = sqlx::query_scalar(
        "INSERT INTO document_members (document_id, user_id, email, role)
         VALUES ($1, $2, $3, 'member')
         ON CONFLICT (document_id, user_id) DO UPDATE SET email = EXCLUDED.email
         RETURNING role",
    )
    .bind(id)
    .bind(invited.id)
    .bind(&invited.email)
    .fetch_one(&state.pool)
    .await
    .map_err(db_error)?;
    Ok((
        StatusCode::CREATED,
        Json(Member {
            user_id: invited.id,
            email: invited.email,
            role: Role::from_column(&role),
        }),
    ))
}

/// The owner removes people; a member may remove themselves.
pub async fn remove_member(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path((id, member)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    let role = require_member(&state.pool, id, user.id).await?;
    if role != Role::Owner && member != user.id {
        return Err(AppError::Forbidden("only the owner can do this".into()));
    }
    let removed = sqlx::query(
        "DELETE FROM document_members
         WHERE document_id = $1 AND user_id = $2 AND role = 'member'",
    )
    .bind(id)
    .bind(member)
    .execute(&state.pool)
    .await
    .map_err(db_error)?;
    if removed.rows_affected() == 0 {
        return Err(AppError::Validation(
            "that person is not an invited member".into(),
        ));
    }
    state.revocations.revoke(id, Some(member));
    Ok(StatusCode::NO_CONTENT)
}
