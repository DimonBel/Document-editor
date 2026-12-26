//! `doc-service` -- axum, real vertical slice.
//!
//! Per #146: REST CRUD persists to Postgres; WS at
//! `/api/v1/doc-service/ws/doc/{id}` relays ops to peers and persists
//! them to the Postgres outbox. Background relay publishes to RabbitMQ.

use axum::{extract::State, http::StatusCode, routing::get, Router};
use ed_auth::{IdentityClient, Revocations, ServiceAuth};
use ed_messaging_rabbitmq::{IEventBus, OutboxRelayService};
use sqlx::PgPool;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::handlers::{
    create_document, delete_document, get_document, list_documents, update_document,
};
use crate::members::{add_member, list_members, remove_member};
use crate::ws::ws_handler;
use crate::ws::DocHub;
use ed_persistence_postgres::{EfOutboxStore, OutboxStore};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub identity: IdentityClient,
    pub revocations: Revocations,
    pub outbox: Arc<dyn OutboxStore>,
    pub event_bus: Arc<dyn IEventBus>,
    pub relay: Arc<OutboxRelayService>,
    pub hub: DocHub,
}

pub async fn run() -> anyhow::Result<()> {
    let cfg = Config::from_env()?;
    ed_observability::init_tracing("doc-service", true);

    let pool = PgPool::connect(&cfg.database_url).await?;
    // Issue #225: don't swallow migration failures -- the previous
    // `.await.ok()` would let the service start on a stale schema.
    sqlx::migrate!("../../packages/persistence-postgres/src/migrations")
        .run(&pool)
        .await
        .map_err(|e| anyhow::anyhow!("migration failed: {e}"))?;

    let outbox: Arc<dyn OutboxStore> = Arc::new(EfOutboxStore { pool: pool.clone() });

    let event_bus = ed_messaging_rabbitmq::RabbitEventBus::connect(
        &cfg.rabbit_url,
        ed_messaging_rabbitmq::Topology::default(),
    )
    .await?;
    let event_bus = Arc::new(event_bus) as Arc<dyn IEventBus>;
    let relay = Arc::new(OutboxRelayService {
        store: Arc::clone(&outbox),
        bus: Arc::clone(&event_bus),
        poll_interval: std::time::Duration::from_millis(500),
        batch_size: 50,
        max_attempts: 5,
        backoff_base_ms: 500,
        lease_secs: 60,
        backoff_max_ms: 60_000,
        relay_id: format!("doc-service@{}", uuid::Uuid::new_v4()),
    });
    let relay_clone = Arc::clone(&relay);
    tokio::spawn(async move {
        relay_clone.run().await;
    });

    let app = AppState {
        pool: pool.clone(),
        identity: IdentityClient::new(&cfg.identity_url, &cfg.internal_secret)?,
        revocations: Revocations::default(),
        outbox: Arc::clone(&outbox),
        event_bus: Arc::clone(&event_bus),
        relay: Arc::clone(&relay),
        hub: DocHub::default(),
    };

    // Issue #217: every route except the health check needs a gateway token
    // naming the user.
    let protected = Router::new()
        .route("/api/documents", get(list_documents).post(create_document))
        // Issue #222: register the previously-orphaned update handler on PUT.
        .route(
            "/api/documents/:id",
            get(get_document)
                .put(update_document)
                .delete(delete_document),
        )
        .route(
            "/api/documents/:id/members",
            get(list_members).post(add_member),
        )
        .route(
            "/api/documents/:id/members/:user_id",
            axum::routing::delete(remove_member),
        )
        .route("/api/v1/doc-service/ws/doc/:id", get(ws_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            ServiceAuth::new(cfg.internal_secret.clone()),
            ed_auth::require_user,
        ));

    let router = Router::new()
        .route("/healthz", get(healthz))
        .merge(protected)
        .with_state(app)
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(addr = %addr, "doc-service listening");
    Ok(axum::serve(listener, router).await?)
}

/// Readiness: every dependency the service needs must answer.
async fn healthz(State(app): State<AppState>) -> (StatusCode, &'static str) {
    if sqlx::query("SELECT 1").execute(&app.pool).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, "postgres unavailable");
    }
    if !app.event_bus.is_healthy().await {
        return (StatusCode::SERVICE_UNAVAILABLE, "rabbitmq unavailable");
    }
    (StatusCode::OK, "ok")
}
