//! `room-service` -- axum + tokio, real vertical slice.
//!
//! Per #146:
//!   - REST CRUD for rooms is real (Mongo + Redis read-through cache).
//!   - WS collaboration at `/api/v1/room-service/ws/room/{id}` relays
//!     ops to peers and persists them to the Postgres outbox.
//!   - Background Postgres outbox relay publishes events to RabbitMQ.

use axum::{extract::State, http::StatusCode, routing::get, Router};
use ed_auth::{IdentityClient, Revocations, ServiceAuth};
use ed_messaging_rabbitmq::{IEventBus, OutboxRelayService};
use ed_persistence_mongo::MongoRepo;
use sqlx::PgPool;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::handlers::{commit_latex, create_room, delete_room, get_room, list_rooms, RoomAppState};
use crate::members::{add_member, list_members, remove_member};
use crate::ws::ws_handler;

pub async fn run() -> anyhow::Result<()> {
    let cfg = Config::from_env()?;
    ed_observability::init_tracing("room-service", true);

    let mongo = ed_persistence_mongo::MongoDb::connect(&cfg.mongo_url, "ed")
        .await
        .map_err(|e| anyhow::anyhow!("mongo: {e}"))?;
    let health_mongo = mongo.clone();
    let mongo_repo = MongoRepo::new(mongo);

    let pool = PgPool::connect(&cfg.database_url).await?;
    let outbox: Arc<dyn ed_persistence_postgres::OutboxStore> =
        Arc::new(ed_persistence_postgres::EfOutboxStore { pool: pool.clone() });
    sqlx::migrate!("../../packages/persistence-postgres/src/migrations")
        .run(&pool)
        .await
        .map_err(|e| anyhow::anyhow!("migration failed: {e}"))?;

    let event_bus = ed_messaging_rabbitmq::RabbitEventBus::connect(
        &cfg.rabbit_url,
        ed_messaging_rabbitmq::Topology::default(),
    )
    .await?;
    let event_bus = Arc::new(event_bus) as Arc<dyn IEventBus>;
    let relay = Arc::new(OutboxRelayService {
        store: Arc::clone(&outbox) as Arc<dyn ed_persistence_postgres::OutboxStore>,
        bus: Arc::clone(&event_bus),
        poll_interval: std::time::Duration::from_millis(500),
        batch_size: 50,
        max_attempts: 5,
        backoff_base_ms: 500,
        lease_secs: 60,
        relay_id: format!("room-service@{}", uuid::Uuid::new_v4()),
        backoff_max_ms: 60_000,
    });
    let relay_clone = Arc::clone(&relay);
    tokio::spawn(async move {
        relay_clone.run().await;
    });

    mongo_repo
        .collection()
        .create_index(
            mongodb::IndexModel::builder()
                .keys(bson::doc! { "members.user_id": 1 })
                .build(),
        )
        .await
        .map_err(|e| anyhow::anyhow!("mongo index: {e}"))?;
    let room_state = RoomAppState {
        repo: mongo_repo,
        hub: crate::ws::RoomHub::default(),
        outbox,
        identity: IdentityClient::new(&cfg.identity_url, &cfg.internal_secret)?,
        revocations: Revocations::default(),
    };
    let janitor_hub = room_state.hub.clone();
    tokio::spawn(async move {
        // Issue #249: idle-room janitor. Every 60 s, evict rooms
        // whose last activity is older than 5 minutes.
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            interval.tick().await;
            let evicted = janitor_hub.evict_idle(std::time::Duration::from_secs(300));
            if evicted > 0 {
                tracing::info!(evicted, "evicted idle WS rooms");
            }
        }
    });

    // Issue #217: every route except the health check needs a gateway token
    // naming the user.
    let protected = Router::new()
        .route("/api/rooms", get(list_rooms).post(create_room))
        .route("/api/rooms/:id", get(get_room).delete(delete_room))
        .route("/api/rooms/:id/commits", axum::routing::post(commit_latex))
        .route("/api/rooms/:id/members", get(list_members).post(add_member))
        .route(
            "/api/rooms/:id/members/:user_id",
            axum::routing::delete(remove_member),
        )
        .route("/api/v1/room-service/ws/room/:id", get(ws_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            ServiceAuth::new(cfg.internal_secret.clone()),
            ed_auth::require_user,
        ))
        .with_state(room_state);
    let health = Router::new()
        .route("/healthz", get(healthz))
        .with_state(Health {
            mongo: health_mongo,
            pool: pool.clone(),
            event_bus: Arc::clone(&event_bus),
        });
    let router = health.merge(protected).layer(TraceLayer::new_for_http());

    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(addr = %addr, "room-service listening");
    Ok(axum::serve(listener, router).await?)
}

#[derive(Clone)]
struct Health {
    mongo: ed_persistence_mongo::MongoDb,
    pool: PgPool,
    event_bus: Arc<dyn IEventBus>,
}

/// Readiness: every dependency the service needs must answer.
async fn healthz(State(health): State<Health>) -> (StatusCode, &'static str) {
    if health
        .mongo
        .database()
        .run_command(bson::doc! { "ping": 1 })
        .await
        .is_err()
    {
        return (StatusCode::SERVICE_UNAVAILABLE, "mongodb unavailable");
    }
    if sqlx::query("SELECT 1").execute(&health.pool).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, "postgres unavailable");
    }
    if !health.event_bus.is_healthy().await {
        return (StatusCode::SERVICE_UNAVAILABLE, "rabbitmq unavailable");
    }
    (StatusCode::OK, "ok")
}
