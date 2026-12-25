//! Browser sessions are stored in Redis and authenticated with an HttpOnly cookie.

use axum::{
    http::{header, HeaderMap, HeaderValue},
    response::Response,
};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::users::{random_token, sha256_hex};
use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

const COOKIE_NAME: &str = "ed_session";
const SESSION_SECONDS: u64 = 8 * 60 * 60;

#[derive(Serialize, Deserialize)]
pub struct IdentityUser {
    pub id: Uuid,
    pub email: String,
}

pub fn check_origin(state: &AppState, headers: &HeaderMap) -> AppResult<()> {
    let mut origins = headers.get_all(header::ORIGIN).iter();
    let expected = state.config.editor_origin.as_str();
    if origins.next().and_then(|value| value.to_str().ok()) != Some(expected)
        || origins.next().is_some()
    {
        return Err(AppError::Forbidden("invalid request origin".into()));
    }
    Ok(())
}

fn cookie_token(headers: &HeaderMap) -> Option<&str> {
    let mut tokens = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|field| field.trim().split_once('='))
        .filter(|(name, _)| *name == COOKIE_NAME)
        .map(|(_, value)| value);
    let token = tokens.next()?;
    if tokens.next().is_some()
        || token.len() != 43
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return None;
    }
    Some(token)
}

fn session_key(token: &str) -> String {
    format!("browser-session:{}", sha256_hex(token))
}

pub async fn find_user(state: &AppState, headers: &HeaderMap) -> AppResult<IdentityUser> {
    let token =
        cookie_token(headers).ok_or_else(|| AppError::Unauthorized("sign in required".into()))?;
    let mut redis = state.redis.get().await?;
    let user: Option<String> = redis.get(session_key(token)).await?;
    let user = user.ok_or_else(|| AppError::Unauthorized("session expired".into()))?;
    Ok(serde_json::from_str(&user)?)
}

pub async fn revoke(state: &AppState, headers: &HeaderMap) -> AppResult<()> {
    if let Some(token) = cookie_token(headers) {
        let mut redis = state.redis.get().await?;
        let _: () = redis.del(session_key(token)).await?;
    }
    Ok(())
}

pub async fn issue(state: &AppState, user: &IdentityUser) -> AppResult<String> {
    let token = random_token();
    let mut redis = state.redis.get().await?;
    let _: () = redis
        .set_ex(
            session_key(&token),
            serde_json::to_string(user)?,
            SESSION_SECONDS,
        )
        .await?;
    Ok(token)
}

pub fn prevent_caching(response: &mut Response) {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

/// Pass an empty token to expire the browser cookie.
pub fn set_cookie(state: &AppState, response: &mut Response, token: &str) -> AppResult<()> {
    let secure = if state.config.editor_origin.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    let age = if token.is_empty() { 0 } else { SESSION_SECONDS };
    let value =
        format!("{COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}");
    let cookie = HeaderValue::from_str(&value)
        .map_err(|_| AppError::Internal("invalid session cookie header".into()))?;
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    prevent_caching(response);
    Ok(())
}
