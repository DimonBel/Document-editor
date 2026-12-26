//! `/auth/*` -- browser registration, login, session and logout.
//!
//! Accounts and password hashes belong to identity-service; the gateway only
//! keeps sessions.

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use ed_auth::User;
use serde::{Deserialize, Serialize};

use crate::error::{self, AppError, AppResult};
use crate::security::session;
use crate::state::AppState;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EmailLogin {
    email: String,
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<EmailLogin>,
) -> AppResult<Response> {
    browser_login(&state, &headers, &body, "verify", StatusCode::OK).await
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
        .bearer_auth(&state.config.identity_token_secret)
        .json(body)
        .send()
        .await
        .map_err(error::upstream)?;
    let user: User = match identity.status() {
        status if status.is_success() => identity.json().await.map_err(error::upstream)?,
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
            return Err(AppError::Validation("invalid email or password".into()));
        }
        StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND => {
            return Err(AppError::Auth("invalid email or password".into()));
        }
        StatusCode::CONFLICT => {
            return Err(AppError::Conflict("email is already registered".into()));
        }
        StatusCode::SERVICE_UNAVAILABLE => {
            return Err(AppError::Busy(
                "too many sign-ins at once; try again in a moment".into(),
            ));
        }
        _ => return Err(AppError::Infra("identity request failed".into())),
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
    if headers.contains_key(axum::http::header::ORIGIN) {
        session::check_origin(&state, &headers)?;
    }
    let (user, _) = session::find(&state, &headers).await?;
    let mut response = Json(user).into_response();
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
