//! Reverse-proxy: forward `/api/v1/{svc}/{path:path}` to an upstream service.
//!
//! Request flow:
//!   1. Look up the service in `AppState::services` (404 if unknown).
//!   2. Require a session (auth middleware).
//!   3. Build the upstream URL: `<base_url>/<path>`.
//!   4. Forward method, query, headers (filtered), and body.
//!   5. Inject a token naming the user, and `X-Correlation-Id`.
//!   6. Buffer the upstream response and return it (capped at 16 MiB).
//!      Issue #261: this is NOT a streaming implementation -- the
//!      doc-comment previously claimed it was.

use axum::{
    body::{to_bytes, Body},
    extract::{Path, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use bytes::Bytes;
use std::str::FromStr;

use crate::error::{AppError, AppResult};
use crate::security::middleware::CurrentUser;
use crate::state::AppState;

const MAX_BODY: usize = 16 * 1024 * 1024; // 16 MiB

/// Use raw `Bytes` for the query so duplicate keys (`?tag=a&tag=b`) and
/// ordering are preserved (issue #211). The HashMap extractor dropped both.
#[derive(Debug, Default)]
pub struct RawQuery(pub Option<String>);

#[async_trait::async_trait]
impl<S> axum::extract::FromRequestParts<S> for RawQuery
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        Ok(RawQuery(parts.uri.query().map(|s| s.to_string())))
    }
}

pub async fn proxy(
    State(state): State<AppState>,
    Extension(current): Extension<CurrentUser>,
    method: Method,
    Path(captured_path): Path<String>,
    RawQuery(raw_query): RawQuery,
    headers: HeaderMap,
    body: Body,
) -> AppResult<Response> {
    let (svc, path) = captured_path
        .split_once('/')
        .map(|(svc, path)| (svc.to_string(), path.to_string()))
        .ok_or_else(|| AppError::NotFound {
            what: "service path is missing".to_string(),
        })?;

    let upstream = state.upstream(&svc).ok_or_else(|| AppError::NotFound {
        what: format!("unknown service '{svc}'"),
    })?;

    let mut url = format!("{}/{}", upstream.base_url.trim_end_matches('/'), path);
    // Forward the raw query string as it is (#211).
    if let Some(query) = raw_query.filter(|query| !query.is_empty()) {
        url.push('?');
        url.push_str(&query);
    }

    // Read body (cap at 16 MiB)
    let body_bytes: Bytes = to_bytes(body, MAX_BODY)
        .await
        .map_err(|e| AppError::BadRequest(format!("body read: {e}")))?;

    // Filter incoming headers. Issue #210: strip client-supplied
    // `Authorization` so the gateway-injected internal token is the only
    // credential seen by the upstream.
    let mut req = state.http.request(method.clone(), &url);
    let mut header_count = 0;
    for (k, v) in headers.iter() {
        let name = k.as_str().to_lowercase();
        if matches!(
            name.as_str(),
            "host"
                | "content-length"
                | "connection"
                | "transfer-encoding"
                | "keep-alive"
                | "upgrade"
                | "authorization"
                | "cookie"
                | "x-gateway"
        ) {
            continue;
        }
        req = req.header(k.as_str(), v.as_bytes());
        header_count += 1;
    }

    // Tell the service who is asking.
    let internal =
        ed_auth::issue_internal_token(&state.config.internal_service_token_secret, &current.user)
            .map_err(|error| AppError::Internal(format!("internal token: {error}")))?;
    req = req.header("Authorization", format!("Bearer {internal}"));
    req = req.header("X-Gateway", "ed-gateway");

    // Forward correlation id (or generate one). Issue #256: we use the
    // caller-supplied X-Correlation-Id (or generate a new one), and
    // the SAME id is echoed back on the response below.
    let cid = headers
        .get("x-correlation-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    req = req.header("X-Correlation-Id", cid.clone());

    // Attach body
    if !body_bytes.is_empty() {
        req = req.body(body_bytes);
    }

    // Send
    let upstream_resp = req
        .send()
        .await
        .map_err(|e| AppError::Upstream(format!("send: {e}")))?;

    // Build response
    let status =
        StatusCode::from_u16(upstream_resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut response_headers = HeaderMap::new();
    for (k, v) in upstream_resp.headers().iter() {
        let name = k.as_str().to_lowercase();
        if matches!(
            name.as_str(),
            "content-encoding"
                | "transfer-encoding"
                | "content-length"
                | "connection"
                | "keep-alive"
        ) {
            continue;
        }
        if let (Ok(hname), Ok(hval)) = (
            HeaderName::from_str(k.as_str()),
            HeaderValue::from_bytes(v.as_bytes()),
        ) {
            response_headers.insert(hname, hval);
        }
    }
    response_headers.insert("X-Correlation-Id", HeaderValue::from_str(&cid).unwrap());
    // Issue #209: cap the upstream body read at MAX_BODY (16 MiB) to
    // avoid OOM on runaway upstream responses.
    let body = upstream_resp
        .bytes()
        .await
        .map_err(|e| AppError::Upstream(format!("body read: {e}")))?;
    if body.len() > MAX_BODY {
        return Err(AppError::Upstream(format!(
            "upstream response too large: {} bytes (cap {})",
            body.len(),
            MAX_BODY
        )));
    }

    tracing::info!(
        method = %method, svc = %svc, path = %path, status = %status, headers = header_count,
        bytes = body.len(), "proxied"
    );

    Ok((status, response_headers, body).into_response())
}
