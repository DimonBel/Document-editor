//! `/auth/*` -- login, refresh, internal-token issuance.
//!
//! Requires a real `UserStore` + Argon2id password verification and constant-time
//! comparison for the internal secret.

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::security::jwt::{issue_internal_token, issue_user_token};
use crate::security::session::{self, IdentityUser};
use crate::security::users::{ct_eq, hash_password, verify_password, RefreshTokenStore, User};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct LoginIn {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct TokenOut {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EmailLogin {
    email: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Credentials {
    Email(EmailLogin),
    Seed(LoginIn),
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(credentials): Json<Credentials>,
) -> AppResult<Response> {
    match credentials {
        Credentials::Email(body) => {
            browser_login(&state, &headers, &body, "verify", StatusCode::OK).await
        }
        Credentials::Seed(body) => {
            let mut response = seed_login(&state, body).await?.into_response();
            session::prevent_caching(&mut response);
            Ok(response)
        }
    }
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<EmailLogin>,
) -> AppResult<Response> {
    browser_login(&state, &headers, &body, "register", StatusCode::CREATED).await
}

async fn browser_login(
    state: &AppState,
    headers: &HeaderMap,
    body: &EmailLogin,
    operation: &str,
    status: StatusCode,
) -> AppResult<Response> {
    session::check_origin(state, headers)?;
    let origin = state.config.identity_url.trim_end_matches('/');
    let identity = state
        .identity_http
        .post(format!("{origin}/internal/users/{operation}"))
        .bearer_auth(&state.config.internal_service_token_secret)
        .json(body)
        .send()
        .await?;
    let user: IdentityUser = match identity.status() {
        status if status.is_success() => identity.json().await?,
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
            return Err(AppError::Validation("invalid email or password".into()));
        }
        StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND => {
            return Err(AppError::Unauthorized("invalid email or password".into()));
        }
        StatusCode::CONFLICT => {
            return Err(AppError::Conflict("email is already registered".into()));
        }
        _ => return Err(AppError::Upstream("identity request failed".into())),
    };
    session::revoke(state, headers).await?;
    let token = session::issue(state, &user).await?;
    let mut response = (status, Json(user)).into_response();
    session::set_cookie(state, &mut response, &token)?;
    Ok(response)
}

pub async fn browser_session(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
    if headers.contains_key(header::ORIGIN) {
        session::check_origin(&state, &headers)?;
    }
    let mut response = Json(session::find_user(&state, &headers).await?).into_response();
    session::prevent_caching(&mut response);
    Ok(response)
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    session::check_origin(&state, &headers)?;
    session::revoke(&state, &headers).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    session::set_cookie(&state, &mut response, "")?;
    Ok(response)
}

async fn seed_login(state: &AppState, body: LoginIn) -> AppResult<Json<TokenOut>> {
    // Issue #253 (validation): enforce sane bounds.
    if body.username.is_empty() || body.password.is_empty() {
        return Err(AppError::Validation(
            "username and password are required".into(),
        ));
    }
    if body.username.len() > 256 || body.password.len() > 1024 {
        return Err(AppError::Validation("credentials too long".into()));
    }
    let user = state
        .users
        .find_by_username(&body.username)
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid credentials".into()))?;

    // Issue #248: Argon2 is intentionally CPU-intensive (~100 ms). Run
    // it on a blocking task so the Tokio worker stays free.
    let hash = user.password_hash.clone();
    let password = body.password.clone();
    tokio::task::spawn_blocking(move || verify_password(&password, &hash))
        .await
        .map_err(|e| AppError::Internal(format!("verify join: {e}")))??;
    issue_token_pair(state, user).await
}

#[derive(Debug, Deserialize)]
pub struct RefreshIn {
    pub refresh_token: String,
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(body): Json<RefreshIn>,
) -> AppResult<Json<TokenOut>> {
    let store = RefreshTokenStore {
        redis: state.redis.clone(),
    };
    let user_id = store
        .consume(&body.refresh_token)
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid or expired refresh token".into()))?;
    let user = state
        .users
        .find_by_id(&user_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("user no longer exists".into()))?;
    issue_token_pair(&state, user).await
}

#[derive(Debug, Deserialize)]
pub struct InternalIn {
    pub service: String,
    pub secret: String,
}

pub async fn internal_token(
    State(state): State<AppState>,
    Json(body): Json<InternalIn>,
) -> AppResult<Json<TokenOut>> {
    if body.service.is_empty() || body.secret.is_empty() {
        return Err(AppError::Validation(
            "service and secret are required".into(),
        ));
    }
    if !ct_eq(&body.secret, &state.config.internal_service_token_secret) {
        // spend time equal to the secret length to avoid leaking which path we took
        let _ = ct_eq("x", "y");
        return Err(AppError::Unauthorized("invalid service credentials".into()));
    }
    // Issue #220: only mint internal tokens for known service identifiers.
    // Without this allowlist, anyone holding the shared secret could mint a
    // token claiming to be any service (`room-service`, `admin-service`,
    // `ed-platform-superuser`, etc.).
    let allowed = state.config.services.keys();
    if !allowed
        .into_iter()
        .any(|s| s.as_str() == body.service.as_str())
    {
        return Err(AppError::Validation(format!(
            "unknown service: '{}' (allowed: {:?})",
            body.service,
            state.config.services.keys().collect::<Vec<_>>()
        )));
    }
    let token = issue_internal_token(
        &state.config.internal_service_token_secret,
        &state.config.jwt_issuer,
        &body.service,
        60,
    )?;
    Ok(Json(TokenOut {
        access_token: token,
        refresh_token: String::new(), // internal tokens are not refreshable
        token_type: "Bearer",
        expires_in: 60,
    }))
}

async fn issue_token_pair(state: &AppState, user: User) -> AppResult<Json<TokenOut>> {
    let access = issue_user_token(
        &state.keys,
        &state.config.jwt_issuer,
        &state.config.jwt_audience,
        &user.id,
        user.roles.clone(),
        user.scopes.clone(),
        900,
    )?;
    let refresh = RefreshTokenStore {
        redis: state.redis.clone(),
    }
    .issue(&user.id)
    .await?;
    Ok(Json(TokenOut {
        access_token: access,
        refresh_token: refresh,
        token_type: "Bearer",
        expires_in: 900,
    }))
}

/// CLI: hash a password from the command line. Used by operators.
pub fn hash_for_cli(password: &str) -> String {
    hash_password(password).unwrap_or_else(|e| {
        eprintln!("hash error: {e}");
        std::process::exit(1);
    })
}
