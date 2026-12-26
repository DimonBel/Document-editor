use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header::AUTHORIZATION, StatusCode},
    middleware::Next,
    response::Response,
};

use crate::token::verify_internal_token;

#[derive(Clone)]
pub struct ServiceAuth {
    secret: Arc<str>,
}

impl ServiceAuth {
    pub fn new(secret: impl Into<Arc<str>>) -> Self {
        Self {
            secret: secret.into(),
        }
    }
}

/// Rejects requests without a valid gateway token and makes the
/// [`User`](crate::User) available as `Extension<User>`.
pub async fn require_user(
    State(auth): State<ServiceAuth>,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let user = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(|token| verify_internal_token(&auth.secret, token).ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}
