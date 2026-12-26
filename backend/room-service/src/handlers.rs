//! HTTP for rooms and their members.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use ed_auth::User;
use ed_errors::AppResult;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    app::AppState,
    room::{LatexCommit, Member, Role, RoomDoc},
    service::NewCommit,
};

#[derive(Debug, Deserialize)]
pub struct CreateRoomIn {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct CommitIn {
    pub id: String,
    pub timestamp: i64,
    #[serde(rename = "latexContent")]
    pub latex_content: String,
    #[serde(rename = "annotationCount")]
    pub annotation_count: i64,
}

#[derive(Debug, Deserialize)]
pub struct InviteIn {
    pub email: String,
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
    fn new(room: RoomDoc, role: Role) -> Self {
        Self {
            id: Uuid::parse_str(&room.id).unwrap_or_else(|_| Uuid::nil()),
            name: room.name,
            created_by: Uuid::parse_str(&room.created_by).unwrap_or_else(|_| Uuid::nil()),
            version: room.snapshot_seq.unsigned_abs(),
            latex_source: room.latex_source,
            commits: room.commits,
            role,
        }
    }
}

/// Listed rooms carry no content or history; fetch one room to get them.
pub async fn list_rooms(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
) -> AppResult<Json<Vec<RoomOut>>> {
    let rooms = app.rooms.list(user.id).await?;
    Ok(Json(
        rooms
            .into_iter()
            .map(|(room, role)| RoomOut::new(room, role))
            .collect(),
    ))
}

pub async fn rename_room(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<CreateRoomIn>,
) -> AppResult<Json<RoomOut>> {
    let (room, role) = app.rooms.rename(user.id, id, &body.name).await?;
    Ok(Json(RoomOut::new(room, role)))
}

pub async fn create_room(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Json(body): Json<CreateRoomIn>,
) -> AppResult<(StatusCode, Json<RoomOut>)> {
    let room = app.rooms.create(&user, body.name).await?;
    Ok((StatusCode::CREATED, Json(RoomOut::new(room, Role::Owner))))
}

pub async fn get_room(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<RoomOut>> {
    let (room, role) = app.rooms.get(user.id, id).await?;
    Ok(Json(RoomOut::new(room, role)))
}

pub async fn commit_latex(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<CommitIn>,
) -> AppResult<Json<RoomOut>> {
    let commit = NewCommit {
        id: body.id,
        timestamp: body.timestamp,
        latex_content: body.latex_content,
        annotation_count: body.annotation_count,
    };
    let (room, role) = app.rooms.commit(&user, id, commit).await?;
    Ok(Json(RoomOut::new(room, role)))
}

pub async fn delete_room(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    app.rooms.delete(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_members(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<Member>>> {
    Ok(Json(app.rooms.members(user.id, id).await?))
}

pub async fn add_member(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(id): Path<Uuid>,
    Json(body): Json<InviteIn>,
) -> AppResult<(StatusCode, Json<Member>)> {
    let member = app.rooms.invite(user.id, id, &body.email).await?;
    Ok((StatusCode::CREATED, Json(member)))
}

pub async fn remove_member(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path((id, member)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    app.rooms.remove_member(user.id, id, member).await?;
    Ok(StatusCode::NO_CONTENT)
}
