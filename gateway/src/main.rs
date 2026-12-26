//! `gateway` -- binary entrypoint.

use ed_observability::init_tracing;
use gateway::{app::build_router, config::Config, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing("gateway", true);

    let config = Config::from_env()?;
    let address = config.bind_addr().parse()?;
    let state = AppState::new(config)?;

    let router = build_router(state);
    ed_service::serve(router, address).await
}
