//! Rate-limit middleware: Redis token-bucket per authenticated user, or per
//! client address for requests made before sign-in.
//!
//! Per issue #142: the limiter MUST use the authenticated principal as the key
//! (not a spoofable `X-Forwarded-For`). Addresses are hashed so raw client IPs
//! are never stored at rest. Redis failures log and fail closed.

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;

use crate::error::ProblemDetails;
use crate::security::middleware::CurrentUser;
use crate::state::AppState;

/// `capacity` requests per `window_secs`, refilled continuously.
#[derive(Debug, PartialEq, Eq)]
struct Limit {
    bucket: &'static str,
    capacity: u32,
    window_secs: u32,
}

const fn per_minute(bucket: &'static str, capacity: u32) -> Limit {
    Limit {
        bucket,
        capacity,
        window_secs: 60,
    }
}

fn limit_for(path: &str, method: &Method) -> Option<Limit> {
    let is_write = matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if matches!(path, "/auth/login" | "/auth/register") {
        Some(per_minute("auth", 10))
    } else if path.starts_with("/ws/") {
        Some(per_minute("ws", 60))
    } else if path.starts_with("/api/v1/latex-service/") {
        Some(per_minute("latex", 20))
    } else if path.starts_with("/api/v1/") {
        Some(if is_write {
            per_minute("write", 60)
        } else {
            per_minute("read", 300)
        })
    } else {
        None
    }
}

/// The address to count an anonymous request against.
fn client_address(state: &AppState, req: &Request) -> String {
    let forwarded = state
        .config
        .trust_proxy
        .then(|| req.headers().get("x-forwarded-for"))
        .flatten()
        .and_then(|value| value.to_str().ok())
        // Issue #252: the rightmost entry is the one our proxy added.
        .and_then(|value| value.rsplit(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match forwarded {
        Some(address) => address.to_string(),
        None => req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(|| "unknown".into(), |info| info.0.ip().to_string()),
    }
}

/// Atomic refill-and-take. Returns 1 when the request is allowed.
const TOKEN_BUCKET: &str = r#"
    local capacity = tonumber(ARGV[1])
    local now      = tonumber(ARGV[2])
    local window   = tonumber(ARGV[3])
    local bucket = tonumber(redis.call('GET', KEYS[1]) or capacity)
    local last   = tonumber(redis.call('GET', KEYS[2]) or now)
    local refill = math.max(0, now - last) * capacity / (window * 1000)
    bucket = math.min(capacity, bucket + refill)
    if bucket < 1 then
      return 0
    end
    redis.call('SET', KEYS[1], tostring(bucket - 1), 'EX', window)
    redis.call('SET', KEYS[2], now, 'EX', window)
    return 1
"#;

pub async fn rate_limit_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let Some(limit) = limit_for(req.uri().path(), req.method()) else {
        return next.run(req).await;
    };
    let who = match req.extensions().get::<CurrentUser>() {
        Some(current) => format!("u:{}", current.user.id),
        None => {
            let digest = Sha256::digest(client_address(&state, &req).as_bytes());
            let short: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
            format!("ip:{short}")
        }
    };
    let bucket_key = format!("rl:{}:{who}", limit.bucket);

    let mut connection = match state.redis.get().await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::error!(%error, "rate-limit redis error; refusing request");
            return rejection(req.uri().path(), &limit);
        }
    };
    let allowed: Result<i64, _> = redis::Script::new(TOKEN_BUCKET)
        .key(&bucket_key)
        .key(format!("{bucket_key}:ts"))
        .arg(limit.capacity)
        .arg(chrono::Utc::now().timestamp_millis())
        .arg(limit.window_secs)
        .invoke_async(&mut *connection)
        .await;
    drop(connection);

    match allowed {
        Ok(1) => next.run(req).await,
        Ok(_) => rejection(req.uri().path(), &limit),
        Err(error) => {
            tracing::error!(%error, "rate-limit script failed; refusing request");
            rejection(req.uri().path(), &limit)
        }
    }
}

fn rejection(path: &str, limit: &Limit) -> Response {
    let problem = ProblemDetails {
        kind: "https://docs.ed/errors/rate-limited".into(),
        title: "Rate limit exceeded".into(),
        status: 429,
        detail: Some("too many requests; wait a moment".into()),
        instance: Some(path.to_string()),
    };
    let mut response = (StatusCode::TOO_MANY_REQUESTS, axum::Json(problem)).into_response();
    // Time for one token to come back.
    let retry_after = limit.window_secs.div_ceil(limit.capacity);
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(retry_after));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_for_counts_sign_in_attempts_separately() {
        assert_eq!(
            limit_for("/auth/login", &Method::POST),
            Some(per_minute("auth", 10))
        );
        assert_eq!(limit_for("/auth/session", &Method::GET), None);
    }

    #[test]
    fn limit_for_is_tighter_for_compilation_than_for_reads() {
        let compile = limit_for("/api/v1/latex-service/api/latex/compile", &Method::POST);
        assert_eq!(compile, Some(per_minute("latex", 20)));
        let read = limit_for("/api/v1/doc-service/api/documents", &Method::GET);
        assert_eq!(read, Some(per_minute("read", 300)));
    }
}
