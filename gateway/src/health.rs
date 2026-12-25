//! Health + JWKS endpoints.

use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::state::AppState;

/// Readiness: sessions and rate limits need Redis.
pub async fn healthz(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let redis_ok = match state.redis.get().await {
        Ok(mut conn) => redis::cmd("PING")
            .query_async::<String>(&mut *conn)
            .await
            .is_ok(),
        Err(_) => false,
    };
    let (status, label) = if redis_ok {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "redis unavailable")
    };
    let body = json!({
        "status": label,
        "service": state.config.service_name,
        "version": env!("CARGO_PKG_VERSION"),
    });
    (status, Json(body))
}
