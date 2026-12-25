mod app;
mod credentials;
mod store;

use std::env;

use anyhow::Context;
use sqlx::{postgres::PgPoolOptions, Connection, PgConnection};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    ed_observability::init_tracing("identity-service", true);

    let database_url = env::var("DATABASE_URL").context("DATABASE_URL is required")?;
    let internal_secret = env::var("INTERNAL_SERVICE_TOKEN_SECRET")
        .context("INTERNAL_SERVICE_TOKEN_SECRET is required")?;
    anyhow::ensure!(
        internal_secret.len() >= 32 && internal_secret.bytes().all(|byte| byte.is_ascii_graphic()),
        "INTERNAL_SERVICE_TOKEN_SECRET must contain at least 32 visible ASCII characters"
    );

    let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into());
    let port = env::var("PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse::<u16>()
        .context("invalid PORT")?;

    let mut bootstrap = PgConnection::connect(&database_url).await?;
    sqlx::query("CREATE SCHEMA IF NOT EXISTS identity")
        .execute(&mut bootstrap)
        .await?;
    bootstrap.close().await?;

    let pool = PgPoolOptions::new()
        .max_connections(8)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET search_path TO identity")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(&database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let router = app::router(pool, &internal_secret)?;
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
    tracing::info!(address = %listener.local_addr()?, "identity-service listening");
    axum::serve(listener, router).await?;
    Ok(())
}
