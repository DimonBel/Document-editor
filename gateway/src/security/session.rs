//! Browser sessions are stored in Redis and authenticated with an HttpOnly cookie.

use axum::{
    http::{header, HeaderMap, HeaderValue},
    response::Response,
};
use base64::Engine;
use ed_auth::User;
use rand::RngCore;
use redis::AsyncCommands;
use sha2::{Digest, Sha256};
use std::sync::Arc;

use crate::{
    error::{self, AppError, AppResult},
    state::AppState,
};

const COOKIE_NAME: &str = "ed_session";
const SESSION_SECONDS: u64 = 8 * 60 * 60;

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

/// 256 random bits, URL-safe.
fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Redis holds only a hash, so reading the database does not yield cookies.
fn session_key(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("browser-session:{hex}")
}

/// The signed-in user and the key identifying this session.
pub async fn find(state: &AppState, headers: &HeaderMap) -> AppResult<(User, Arc<str>)> {
    let token = cookie_token(headers).ok_or_else(|| AppError::Auth("sign in required".into()))?;
    let key = session_key(token);
    let mut redis = state.redis.get().await.map_err(error::session_store)?;
    let user: Option<String> = redis.get(&key).await.map_err(error::session_store)?;
    let user = user.ok_or_else(|| AppError::Auth("session expired".into()))?;
    Ok((serde_json::from_str(&user)?, key.into()))
}

pub async fn is_live(state: &AppState, key: &str) -> bool {
    let Ok(mut redis) = state.redis.get().await else {
        return false;
    };
    redis.exists(key).await.unwrap_or(false)
}

/// Ends the session named by the request and closes its open sockets.
pub async fn revoke(state: &AppState, headers: &HeaderMap) -> AppResult<()> {
    if let Some(token) = cookie_token(headers) {
        let key = session_key(token);
        let mut redis = state.redis.get().await.map_err(error::session_store)?;
        let _: () = redis.del(&key).await.map_err(error::session_store)?;
        // Sending fails only when no socket is open.
        let _ = state.ended_sessions.send(key.into());
    }
    Ok(())
}

pub async fn issue(state: &AppState, user: &User) -> AppResult<String> {
    let token = random_token();
    let mut redis = state.redis.get().await.map_err(error::session_store)?;
    let _: () = redis
        .set_ex(
            session_key(&token),
            serde_json::to_string(user)?,
            SESSION_SECONDS,
        )
        .await
        .map_err(error::session_store)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_token_has_the_shape_the_cookie_parser_accepts() {
        let token = random_token();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("{COOKIE_NAME}={token}").parse().expect("header"),
        );
        assert_eq!(cookie_token(&headers), Some(token.as_str()));
    }

    #[test]
    fn cookie_token_rejects_a_duplicated_cookie() {
        let token = random_token();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("{COOKIE_NAME}={token}; {COOKIE_NAME}={token}")
                .parse()
                .expect("header"),
        );
        assert_eq!(cookie_token(&headers), None);
    }
}
