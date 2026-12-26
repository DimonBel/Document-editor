//! Idempotency-Key middleware: a signed-in client that repeats a write with the
//! same key gets the first successful response instead of a second write.
//!
//! - Only authenticated requests take part, and entries are keyed by user id,
//!   so one person can never receive another's response.
//! - Only successful responses are kept, and only their status, content type,
//!   location and body: never cookies.

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, HeaderName, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::Engine;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::AppError;
use crate::security::middleware::CurrentUser;
use crate::state::AppState;

const HEADER_KEY: &str = "idempotency-key";
const TTL_SECS: u64 = 24 * 60 * 60;
const MAX_KEY_LEN: usize = 128;
/// Larger requests are refused and larger responses are not stored.
const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_RESPONSE: usize = 16 * 1024 * 1024;
const STORED_HEADERS: [HeaderName; 2] = [header::CONTENT_TYPE, header::LOCATION];

#[derive(Debug, Serialize, Deserialize)]
struct Cached {
    status: u16,
    headers: Vec<(String, String)>,
    /// base64(bytes) -- lossless binary-safe storage.
    body_b64: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn cache_key(user: Uuid, method: &Method, target: &str, key: &str, body: &[u8]) -> String {
    let mut hash = Sha256::new();
    for part in [target.as_bytes(), key.as_bytes(), body] {
        // Length prefixes keep the parts from running into each other.
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    format!("idem:{user}:{method}:{}", hex(&hash.finalize()))
}

fn replay(cached: Cached) -> Option<Response> {
    let body = base64::engine::general_purpose::STANDARD
        .decode(cached.body_b64)
        .ok()?;
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = StatusCode::from_u16(cached.status).ok()?;
    for (name, value) in cached.headers {
        response.headers_mut().insert(
            HeaderName::try_from(name).ok()?,
            HeaderValue::from_str(&value).ok()?,
        );
    }
    response
        .headers_mut()
        .insert("x-idempotent-replay", HeaderValue::from_static("true"));
    Some(response)
}

pub async fn idempotency_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let user = req
        .extensions()
        .get::<CurrentUser>()
        .map(|current| current.user.id);
    let key = req
        .headers()
        .get(HEADER_KEY)
        .and_then(|value| value.to_str().ok())
        .filter(|key| !key.is_empty())
        .map(str::to_string);
    let (Some(user), Some(key)) = (user, key) else {
        return next.run(req).await;
    };
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }
    if key.len() > MAX_KEY_LEN {
        return AppError::Validation("Idempotency-Key is too long".into()).into_response();
    }

    let method = req.method().clone();
    let target = req
        .uri()
        .path_and_query()
        .map_or_else(|| req.uri().path().to_string(), ToString::to_string);
    let (parts, body) = req.into_parts();
    let Ok(body) = to_bytes(body, MAX_BODY).await else {
        return AppError::BadRequest("request body is too large to replay".into()).into_response();
    };
    let redis_key = cache_key(user, &method, &target, &key, &body);

    if let Ok(mut connection) = state.redis.get().await {
        if let Ok(Some(stored)) = connection.get::<_, Option<String>>(&redis_key).await {
            if let Some(response) = serde_json::from_str(&stored).ok().and_then(replay) {
                return response;
            }
        }
    }

    let response = next.run(Request::from_parts(parts, Body::from(body))).await;
    if !response.status().is_success() {
        return response;
    }
    let (parts, body) = response.into_parts();
    let Ok(body) = to_bytes(body, MAX_RESPONSE).await else {
        return AppError::Upstream("response body".into()).into_response();
    };
    if body.len() <= MAX_BODY {
        let cached = Cached {
            status: parts.status.as_u16(),
            headers: STORED_HEADERS
                .iter()
                .filter_map(|name| {
                    let value = parts.headers.get(name)?.to_str().ok()?;
                    Some((name.as_str().to_string(), value.to_string()))
                })
                .collect(),
            body_b64: base64::engine::general_purpose::STANDARD.encode(&body),
        };
        if let (Ok(json), Ok(mut connection)) =
            (serde_json::to_string(&cached), state.redis.get().await)
        {
            let stored: Result<(), _> = connection.set_ex(&redis_key, json, TTL_SECS).await;
            if let Err(error) = stored {
                tracing::warn!(%error, "failed to store idempotent response");
            }
        }
    }
    Response::from_parts(parts, Body::from(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_is_separate_for_each_user_and_body() {
        let (alice, bob) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let base = cache_key(alice, &Method::POST, "/a", "k", b"one");
        assert_eq!(base, cache_key(alice, &Method::POST, "/a", "k", b"one"));
        assert_ne!(base, cache_key(bob, &Method::POST, "/a", "k", b"one"));
        assert_ne!(base, cache_key(alice, &Method::POST, "/a", "k", b"two"));
    }

    #[test]
    fn replay_restores_status_and_marks_the_response() {
        let response = replay(Cached {
            status: 201,
            headers: vec![("content-type".into(), "application/json".into())],
            body_b64: "e30=".into(),
        })
        .expect("response");
        assert_eq!(response.status(), StatusCode::CREATED);
        assert!(response.headers().contains_key("x-idempotent-replay"));
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
}
