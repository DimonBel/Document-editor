//! Sharing a room with other accounts.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use ed_auth::User;
use ed_errors::AppError;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    handlers::RoomAppState,
    room::{db_error, require_member, require_owner, visible_to, Member, Role},
};

const MAX_MEMBERS: usize = 50;

#[derive(Debug, Deserialize)]
pub struct InviteIn {
    pub email: String,
}

pub async fn list_members(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Member>>, AppError> {
    let (room, _) = require_member(&state.repo, id, user.id).await?;
    Ok(Json(room.members))
}

pub async fn add_member(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<InviteIn>,
) -> Result<(StatusCode, Json<Member>), AppError> {
    let room = require_owner(&state.repo, id, user.id).await?;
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
    // Inviting the owner or an existing member changes nothing.
    if let Some(role) = room.role_of(invited.id) {
        return Ok((
            StatusCode::CREATED,
            Json(Member {
                user_id: invited.id.to_string(),
                email: invited.email,
                role,
            }),
        ));
    }
    if room.members.len() >= MAX_MEMBERS {
        return Err(AppError::Validation(format!(
            "a room can be shared with at most {MAX_MEMBERS} people"
        )));
    }
    let member = Member {
        user_id: invited.id.to_string(),
        email: invited.email,
        role: Role::Member,
    };
    let value = bson::to_bson(&member).map_err(db_error)?;
    let mut filter = visible_to(id, user.id);
    filter.insert(
        "$nor",
        vec![bson::doc! { "members.user_id": &member.user_id }],
    );
    state
        .repo
        .collection()
        .update_one(filter, bson::doc! { "$push": { "members": value } })
        .await
        .map_err(db_error)?;
    Ok((StatusCode::CREATED, Json(member)))
}

/// The owner removes people; a member may remove themselves.
pub async fn remove_member(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path((id, member)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    let (_, role) = require_member(&state.repo, id, user.id).await?;
    if role != Role::Owner && member != user.id {
        return Err(AppError::Forbidden("only the owner can do this".into()));
    }
    let removed = state
        .repo
        .collection()
        .update_one(
            visible_to(id, user.id),
            bson::doc! { "$pull": { "members": { "user_id": member.to_string(), "role": "member" } } },
        )
        .await
        .map_err(db_error)?;
    if removed.modified_count == 0 {
        return Err(AppError::Validation(
            "that person is not an invited member".into(),
        ));
    }
    state.revocations.revoke(id, Some(member));
    Ok(StatusCode::NO_CONTENT)
}
