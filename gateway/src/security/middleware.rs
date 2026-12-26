//! Auth middleware: verifies a bearer token or browser session and injects a
//! `CurrentUser` into request extensions for downstream handlers.

use axum::{
    extract::{Request, State},
    http::{
        header::{AUTHORIZATION, ORIGIN},
        Method,
    },
    middleware::Next,
    response::Response,
};
use ed_domain::UserId;
use std::sync::Arc;

use super::session;
use crate::error::AppError;
use crate::security::jwt::Claims;
use crate::state::AppState;

/// Verified user attached to a request after the auth middleware runs.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub id: UserId,
    pub sub: String,
    pub roles: Vec<String>,
    pub scopes: Vec<String>,
    pub correlation_id: Option<String>,
}

impl CurrentUser {
    pub fn has_role(&self, r: &str) -> bool {
        self.roles.iter().any(|x| x == r)
    }
    pub fn has_scope(&self, s: &str) -> bool {
        self.scopes.iter().any(|x| x == s)
    }
    /// Returns true iff this user has any of the given scopes. Issue #218:
    /// callers were previously not invoking these helpers at all.
    pub fn has_any_scope(&self, scopes: &[&str]) -> bool {
        scopes.iter().any(|s| self.has_scope(s))
    }
}

/// Helper for handlers / downstream middleware that need to enforce a
/// scope on the request. Returns `Forbidden` if the user lacks it.
pub fn require_scope(user: &CurrentUser, scope: &str) -> Result<(), AppError> {
    if user.has_scope(scope) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "missing required scope: {scope}"
        )))
    }
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    // Skip auth for well-known public paths
    let path = req.uri().path();
    if path == "/healthz"
        || path == "/.well-known/jwks.json"
        || path == "/.well-known/openid-configuration"
        || path.starts_with("/auth/")
    {
        return Ok(next.run(req).await);
    }

    let user = if let Some(header) = req.headers().get(AUTHORIZATION) {
        let value = header
            .to_str()
            .map_err(|_| AppError::Unauthorized("invalid authorization header".into()))?;
        let (_, token) = value
            .split_once(' ')
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .ok_or_else(|| AppError::Unauthorized("invalid bearer token".into()))?;
        let claims: Claims =
            state
                .keys
                .verify(token, &state.config.jwt_issuer, &state.config.jwt_audience)?;
        let id = uuid::Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("sub is not a UUID".into()))?;
        CurrentUser {
            id: id.into(),
            sub: claims.sub,
            roles: claims.roles,
            scopes: claims.scopes,
            correlation_id: claims.correlation_id,
        }
    } else {
        if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
            || path.starts_with("/ws/")
            || req.headers().contains_key(ORIGIN)
        {
            session::check_origin(&state, req.headers())?;
        }
        let identity = session::find_user(&state, req.headers()).await?;
        CurrentUser {
            id: identity.id.into(),
            sub: identity.id.to_string(),
            roles: vec!["user".into()],
            scopes: [
                "rooms:read",
                "rooms:write",
                "documents:read",
                "documents:write",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
            correlation_id: None,
        }
    };
    req.extensions_mut().insert(Arc::new(user));
    Ok(next.run(req).await)
}
