//! Room CRUD -- real Mongo-backed storage.
//!
//! Per #146 vertical-slice: replaces the placeholder handlers with
//! real persisted CRUD. Event publishing to the relay is wired in
//! but the payload is a simple `room.updated` notification -- richer
//! `room.created/deleted/updated` payloads will arrive with the M3
//! custom-event backfill.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use chrono::Utc;
use ed_auth::{IdentityClient, Revocations, User};
use ed_domain::{Room, UserId};
use ed_errors::AppError;
use ed_persistence_mongo::{AuditFields, MongoRepo};
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    room::{
        db_error, require_member, require_owner, visible_to, LatexCommit, Member, Role, RoomDoc,
    },
    ws::RoomHub,
};

const MAX_OWNED_ROOMS: u64 = 200;
/// A Mongo document holds at most 16 MiB, so the history is bounded.
const MAX_COMMITS: i32 = 50;
const MAX_COMMIT_BYTES: usize = 256 * 1024;

#[derive(Clone)]
pub struct RoomAppState {
    pub repo: MongoRepo<RoomDoc>,
    pub hub: RoomHub,
    pub outbox: Arc<dyn ed_persistence_postgres::OutboxStore>,
    pub identity: IdentityClient,
    pub revocations: Revocations,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoomIn {
    pub name: String,
}

/// The author is not part of the request: it is the signed-in user.
#[derive(Debug, Deserialize)]
pub struct CommitIn {
    pub id: String,
    pub timestamp: i64,
    #[serde(rename = "latexContent")]
    pub latex_content: String,
    #[serde(rename = "annotationCount")]
    pub annotation_count: i64,
}

#[derive(Debug, Serialize)]
pub struct RoomOut {
    pub id: Uuid,
    pub name: String,
    pub created_by: Uuid,
    pub version: u64,
    pub latex_source: Option<String>,
    pub commits: Vec<LatexCommit>,
    pub role: Role,
}

impl RoomOut {
    fn new(doc: RoomDoc, role: Role) -> Self {
        Self {
            id: Uuid::parse_str(&doc.id).unwrap_or_else(|_| Uuid::nil()),
            name: doc.name,
            created_by: Uuid::parse_str(&doc.created_by).unwrap_or_else(|_| Uuid::nil()),
            version: doc.snapshot_seq as u64,
            latex_source: doc.latex_source,
            commits: doc.commits,
            role,
        }
    }
}

pub async fn list_rooms(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<RoomOut>>, AppError> {
    let rooms: Vec<RoomDoc> = state
        .repo
        .collection()
        .find(bson::doc! {
            "members.user_id": user.id.to_string(),
            "audit.is_deleted": { "$ne": true },
        })
        .sort(bson::doc! { "audit.created_at": -1 })
        .limit(200)
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    Ok(Json(
        rooms
            .into_iter()
            .filter_map(|doc| {
                let role = doc.role_of(user.id)?;
                Some(RoomOut::new(doc, role))
            })
            .collect(),
    ))
}

pub async fn create_room(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Json(body): Json<CreateRoomIn>,
) -> Result<(StatusCode, Json<RoomOut>), AppError> {
    let domain = Room::new(body.name, UserId::from(user.id))?;
    let owned = state
        .repo
        .collection()
        .count_documents(bson::doc! {
            "members": { "$elemMatch": { "user_id": user.id.to_string(), "role": "owner" } },
            "audit.is_deleted": { "$ne": true },
        })
        .await
        .map_err(db_error)?;
    if owned >= MAX_OWNED_ROOMS {
        return Err(AppError::Validation(format!(
            "you already own {MAX_OWNED_ROOMS} rooms; delete some first"
        )));
    }
    let doc = RoomDoc {
        id: domain.id().to_string(),
        name: domain.name.clone(),
        created_by: user.id.to_string(),
        latex_source: None,
        commits: Vec::new(),
        snapshot_seq: domain.audit.entity.version as i64,
        audit: AuditFields::new(),
        members: vec![Member {
            user_id: user.id.to_string(),
            email: user.email,
            role: Role::Owner,
        }],
    };
    state.repo.insert(&doc).await.map_err(db_error)?;
    Ok((StatusCode::CREATED, Json(RoomOut::new(doc, Role::Owner))))
}

pub async fn commit_latex(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(input): Json<CommitIn>,
) -> Result<Json<RoomOut>, AppError> {
    if input.id.is_empty() || input.id.len() > 128 || input.annotation_count < 0 {
        return Err(AppError::Validation("invalid commit".into()));
    }
    if input.latex_content.len() > MAX_COMMIT_BYTES {
        return Err(AppError::Validation(
            "the document is larger than 256 KiB and cannot be committed".into(),
        ));
    }
    require_member(&state.repo, id, user.id).await?;
    let commit = LatexCommit {
        id: input.id,
        author: user.email,
        timestamp: input.timestamp,
        latex_content: input.latex_content,
        annotation_count: input.annotation_count,
    };
    let value = bson::to_bson(&commit).map_err(db_error)?;
    let mut filter = visible_to(id, user.id);
    filter.insert("commits.id", bson::doc! { "$ne": &commit.id });
    state
        .repo
        .collection()
        .update_one(
            filter,
            bson::doc! {
                "$set": { "latex_source": &commit.latex_content },
                "$push": { "commits": { "$each": [value], "$slice": -MAX_COMMITS } },
                "$inc": { "snapshot_seq": 1_i64 },
            },
        )
        .await
        .map_err(db_error)?;
    let (doc, role) = require_member(&state.repo, id, user.id).await?;
    Ok(Json(RoomOut::new(doc, role)))
}

pub async fn get_room(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<Json<RoomOut>, AppError> {
    let (doc, role) = require_member(&state.repo, id, user.id).await?;
    Ok(Json(RoomOut::new(doc, role)))
}

pub async fn delete_room(
    State(state): State<RoomAppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    require_owner(&state.repo, id, user.id).await?;
    let now = bson::to_bson(&Utc::now()).map_err(db_error)?;
    state
        .repo
        .collection()
        .update_one(
            visible_to(id, user.id),
            bson::doc! { "$set": {
                "audit.is_deleted": true,
                "audit.deleted_at": now.clone(),
                "audit.updated_at": now,
            } },
        )
        .await
        .map_err(db_error)?;
    state.revocations.revoke(id, None);
    Ok(StatusCode::NO_CONTENT)
}
