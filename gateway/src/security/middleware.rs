//! Requires a browser session and attaches the user to the request.

use axum::{
    extract::{Request, State},
    http::{header::ORIGIN, Method},
    middleware::Next,
    response::Response,
};
use ed_auth::User;
use std::sync::Arc;

use super::session;
use crate::error::AppError;
use crate::state::AppState;

/// Verified user attached to a request after the auth middleware runs.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub user: User,
    /// Identifies the session, so that signing out can close its sockets.
    pub session: Arc<str>,
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let path = req.uri().path();
    // `/auth/*` handlers check the origin and session themselves.
    if path == "/healthz" || path.starts_with("/auth/") {
        return Ok(next.run(req).await);
    }

    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
        || path.starts_with("/ws/")
        || req.headers().contains_key(ORIGIN)
    {
        session::check_origin(&state, req.headers())?;
    }
    let (user, session) = session::find(&state, req.headers()).await?;
    req.extensions_mut().insert(CurrentUser { user, session });
    Ok(next.run(req).await)
}
