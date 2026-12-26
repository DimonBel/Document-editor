//! `gateway` -- binary entrypoint.

use ed_observability::init_tracing;
use gateway::{app::build_router, config::Config, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing("gateway", true);

    let config = Config::from_env()?;
    let bind = config.bind_addr();
    let state = AppState::new(config)?;

    let router = build_router(state);
    let addr: std::net::SocketAddr = bind.parse()?;
    gateway::app::serve(router, addr).await
}
