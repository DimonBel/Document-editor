//! The collaboration socket of a room.

use axum::{
    extract::{ws::WebSocketUpgrade, Path, State},
    response::Response,
    Extension,
};
use ed_auth::User;
use ed_errors::AppResult;
use uuid::Uuid;

use crate::app::AppState;

pub async fn ws_handler(
    State(app): State<AppState>,
    Extension(user): Extension<User>,
    Path(room): Path<Uuid>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    // Watch before checking, so that a removal in between is not missed.
    let revoked = app.rooms.watch(room, user.id);
    app.rooms.get(user.id, room).await?;
    Ok(ws
        .max_message_size(ed_collab::MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| async move {
            ed_collab::serve(socket, &app.log, &app.hub, room, revoked).await;
        }))
}
