//! Build the `axum::Router` for the gateway.

use axum::{
    http::{header, Method},
    middleware::{from_fn, from_fn_with_state},
    routing::{any, get, post},
    Router,
};
use std::net::SocketAddr;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::auth::{browser_session, login, logout, register};
use crate::health::healthz;
use crate::middleware::{
    correlation::correlation_middleware, idempotency::idempotency_middleware,
    logging::logging_middleware, rate_limit::rate_limit_middleware,
};
use crate::proxy::proxy;
use crate::security::middleware::auth_middleware;
use crate::state::AppState;
use crate::ws::ws_handler;

pub fn build_router(state: AppState) -> Router {
    // Issue #243: replace CorsLayer::permissive() with a constrained
    // allowlist sourced from `GATEWAY_ALLOWED_ORIGINS` (comma-separated),
    // which defaults to the editor's own origin.
    let origins: Vec<axum::http::HeaderValue> = state
        .config
        .allowed_origins
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE])
        .allow_credentials(true);

    Router::new()
        // Public
        .route("/healthz", get(healthz))
        // Auth (the handlers check origin and session themselves)
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/session", get(browser_session))
        .route("/auth/logout", post(logout))
        // Reverse proxy: /api/v1/{svc}/{path:path}. Axum 0.8 requires a
        // catch-all parameter to be the only parameter in its route, so the
        // handlers split the service name from the captured path.
        .route("/api/v1/*path", any(proxy))
        // WebSocket proxy: /ws/{svc}/{path:path}
        .route("/ws/*path", get(ws_handler))
        // The last layer added runs first, so a request is authenticated
        // before it is rate-limited or replayed: both are keyed by user.
        .layer(from_fn_with_state(state.clone(), idempotency_middleware))
        .layer(from_fn_with_state(state.clone(), rate_limit_middleware))
        .layer(from_fn_with_state(state.clone(), auth_middleware))
        .layer(from_fn(correlation_middleware))
        .layer(from_fn(logging_middleware))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

pub async fn serve(router: Router, addr: SocketAddr) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "gateway listening");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
