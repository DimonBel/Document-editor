//! Each service owns one schema and sees nothing else by default.

use std::time::Duration;

use sqlx::{postgres::PgPoolOptions, Connection, Executor, PgConnection, PgPool};

use crate::error::PgError;

/// Creates `schema` if needed and returns a pool that works inside it.
///
/// `schema` is a name chosen by the service, never input from outside.
pub async fn connect_in_schema(url: &str, schema: &'static str) -> Result<PgPool, PgError> {
    let mut bootstrap = PgConnection::connect(url).await?;
    bootstrap
        .execute(format!("CREATE SCHEMA IF NOT EXISTS {schema}").as_str())
        .await?;
    bootstrap.close().await?;

    let pool = PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(Duration::from_secs(5))
        .after_connect(move |connection, _| {
            Box::pin(async move {
                connection
                    .execute(format!("SET search_path TO {schema}").as_str())
                    .await?;
                Ok(())
            })
        })
        .connect(url)
        .await?;
    Ok(pool)
}
