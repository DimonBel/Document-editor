//! Wiring of the document service.

use axum::{
    extract::State,
    http::StatusCode,
    routing::{delete, get},
    Router,
};
use ed_auth::{IdentityClient, ServiceAuth};
use ed_collab::{Frame, Hub};
use ed_messaging_rabbitmq::{IEventBus, OutboxRelayService, RabbitEventBus, Topology};
use ed_persistence_postgres::EfOutboxStore;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::handlers::{
    add_member, create_document, delete_document, get_document, legacy_content, list_documents,
    list_members, remove_member, update_document,
};
use crate::log::DocumentLog;
use crate::service::DocumentService;
use crate::ws::ws_handler;

#[derive(Clone)]
pub struct AppState {
    pub documents: DocumentService,
    pub hub: Hub<Frame>,
    pub log: DocumentLog,
    pool: PgPool,
    event_bus: Arc<dyn IEventBus>,
}

pub async fn run() -> anyhow::Result<()> {
    let cfg = Config::from_env()?;
    ed_observability::init_tracing("doc-service", true);

    let pool = ed_persistence_postgres::connect_in_schema(&cfg.database_url, "documents").await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let event_bus: Arc<dyn IEventBus> =
        Arc::new(RabbitEventBus::connect(&cfg.rabbit_url, Topology::default()).await?);
    start_relay(pool.clone(), Arc::clone(&event_bus));

    let identity = IdentityClient::new(&cfg.identity_url, &cfg.lookup_token)?;
    let app = AppState {
        documents: DocumentService::new(pool.clone(), identity),
        hub: Hub::default(),
        log: DocumentLog::new(pool.clone()),
        pool,
        event_bus,
    };

    // Every route except the health check needs a gateway token naming the user.
    let protected = Router::new()
        .route("/api/documents", get(list_documents).post(create_document))
        .route(
            "/api/documents/:id",
            get(get_document)
                .put(update_document)
                .delete(delete_document),
        )
        .route("/api/documents/:id/legacy-content", get(legacy_content))
        .route(
            "/api/documents/:id/members",
            get(list_members).post(add_member),
        )
        .route("/api/documents/:id/members/:user_id", delete(remove_member))
        .route("/api/v1/doc-service/ws/doc/:id", get(ws_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            ServiceAuth::new(cfg.token_secret),
            ed_auth::require_user,
        ));

    let router = Router::new()
        .route("/healthz", get(healthz))
        .merge(protected)
        .with_state(app)
        .layer(TraceLayer::new_for_http());

    ed_service::serve(router, ed_service::bind_address()?).await
}

/// Publishes recorded events to the broker.
fn start_relay(pool: PgPool, bus: Arc<dyn IEventBus>) {
    let relay = Arc::new(OutboxRelayService {
        store: Arc::new(EfOutboxStore { pool }),
        bus,
        poll_interval: Duration::from_millis(500),
        batch_size: 50,
        max_attempts: 5,
        backoff_base_ms: 500,
        lease_secs: 60,
        backoff_max_ms: 60_000,
        relay_id: format!("doc-service@{}", uuid::Uuid::new_v4()),
    });
    tokio::spawn(relay.run());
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
