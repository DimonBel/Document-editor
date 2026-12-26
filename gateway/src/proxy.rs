//! Reverse-proxy: forward `/api/v1/{svc}/{path:path}` to an upstream service.
//!
//! The request and response bodies are streamed, each capped at 16 MiB, and the
//! caller's credentials are replaced by a token naming the signed-in user that
//! only the addressed service accepts.

use axum::{
    body::{Body, HttpBody},
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use futures::StreamExt;
use http_body_util::{BodyStream, LengthLimitError, Limited};

use crate::error::{self, AppError, AppResult};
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
        .ok_or(AppError::NotFound)?;

    let upstream = state.upstream(&svc).ok_or(AppError::NotFound)?;

    let mut url = format!("{}/{}", upstream.base_url.trim_end_matches('/'), path);
    // Forward the raw query string as it is (#211).
    if let Some(query) = raw_query.filter(|query| !query.is_empty()) {
        url.push('?');
        url.push_str(&query);
    }

    // Filter incoming headers. Issue #210: strip client-supplied
    // `Authorization` so the gateway-injected internal token is the only
    // credential seen by the upstream.
    let mut req = state.http.request(method.clone(), &url);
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
    }

    // Tell the service who is asking.
    let internal = ed_auth::issue_internal_token(&upstream.token_secret, &current.user)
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

    // Stream the body through, refusing it as soon as it passes the cap.
    if !body.is_end_stream() {
        let limited = Limited::new(body, MAX_BODY);
        req = req.body(reqwest::Body::wrap_stream(
            BodyStream::new(limited).filter_map(|frame| async move {
                match frame {
                    Ok(frame) => frame.into_data().ok().map(Ok),
                    Err(error) => Some(Err(error)),
                }
            }),
        ));
    }

    let upstream_resp = req.send().await.map_err(|error| {
        if caused_by_limit(&error) {
            AppError::Validation("request body is larger than 16 MiB".into())
        } else {
            error::upstream(error)
        }
    })?;
    if upstream_resp
        .content_length()
        .is_some_and(|length| length > MAX_BODY as u64)
    {
        return Err(AppError::Infra("upstream response too large".into()));
    }

    let status =
        StatusCode::from_u16(upstream_resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut response_headers = HeaderMap::new();
    for (name, value) in upstream_resp.headers() {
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
        // Appending keeps headers the service sent more than once.
        response_headers.append(name.clone(), value.clone());
    }
    if let Ok(value) = HeaderValue::from_str(&cid) {
        response_headers.insert("x-correlation-id", value);
    }

    tracing::info!(method = %method, svc = %svc, path = %path, status = %status, "proxied");

    let body = Body::new(Limited::new(reqwest::Body::from(upstream_resp), MAX_BODY));
    Ok((status, response_headers, body).into_response())
}

fn caused_by_limit(error: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(error), |error| error.source())
        .any(|error| error.is::<LengthLimitError>())
}
