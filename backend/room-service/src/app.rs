//! Wiring of the room service.

use axum::{
    extract::State,
    http::StatusCode,
    routing::{delete, get, post},
    Router,
};
use ed_auth::{IdentityClient, ServiceAuth};
use ed_collab::{Frame, Hub};
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::handlers::{
    add_member, commit_latex, create_room, delete_room, get_room, list_members, list_rooms,
    remove_member, rename_room,
};
use crate::log::RoomLog;
use crate::repository::RoomRepository;
use crate::service::RoomService;
use crate::ws::ws_handler;

#[derive(Clone)]
pub struct AppState {
    pub rooms: RoomService,
    pub hub: Hub<Frame>,
    pub log: RoomLog,
}

pub async fn run() -> anyhow::Result<()> {
    let cfg = Config::from_env()?;
    ed_observability::init_tracing("room-service", true);

    let database = ed_persistence_mongo::MongoDb::connect(&cfg.mongo_url, "ed").await?;
    let log = RoomLog::new(&database);
    log.create_indexes().await?;
    let repository = RoomRepository::new(database);
    repository.create_indexes().await?;

    let identity = IdentityClient::new(&cfg.identity_url, &cfg.lookup_token)?;
    let app = AppState {
        rooms: RoomService::new(repository, identity),
        hub: Hub::default(),
        log,
    };

    // Every route except the health check needs a gateway token naming the user.
    let protected = Router::new()
        .route("/api/rooms", get(list_rooms).post(create_room))
        .route(
            "/api/rooms/:id",
            get(get_room).put(rename_room).delete(delete_room),
        )
        .route("/api/rooms/:id/commits", post(commit_latex))
        .route("/api/rooms/:id/members", get(list_members).post(add_member))
        .route("/api/rooms/:id/members/:user_id", delete(remove_member))
        .route("/api/v1/room-service/ws/room/:id", get(ws_handler))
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

/// Readiness: every dependency the service needs must answer.
async fn healthz(State(app): State<AppState>) -> (StatusCode, &'static str) {
    if !app.rooms.ready().await {
        return (StatusCode::SERVICE_UNAVAILABLE, "mongodb unavailable");
    }
    (StatusCode::OK, "ok")
}
