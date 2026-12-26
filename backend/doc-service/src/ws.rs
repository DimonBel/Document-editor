//! The collaboration socket of a document.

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
    Path(document): Path<Uuid>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    // Watch before checking, so that a removal in between is not missed.
    let revoked = app.documents.watch(document, user.id);
    app.documents.get(user.id, document).await?;
    Ok(ws
        .max_message_size(ed_collab::MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| async move {
            ed_collab::serve(socket, &app.log, &app.hub, document, revoked).await;
        }))
}
