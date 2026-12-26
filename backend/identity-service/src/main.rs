mod app;
mod credentials;
mod store;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    ed_observability::init_tracing("identity-service", true);

    let database_url = ed_service::required_env("DATABASE_URL")?;
    let tokens = app::Tokens {
        gateway: header_secret("IDENTITY_TOKEN_SECRET")?,
        lookup: header_secret("IDENTITY_LOOKUP_TOKEN")?,
    };

    let pool = ed_persistence_postgres::connect_in_schema(&database_url, "identity").await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let router = app::router(pool, tokens)?;
    ed_service::serve(router, ed_service::bind_address()?).await
}

/// A secret that is sent as is in a header.
fn header_secret(name: &'static str) -> anyhow::Result<std::sync::Arc<[u8]>> {
    let secret = ed_auth::secret_from_env(name)?;
    anyhow::ensure!(
        secret.bytes().all(|byte| byte.is_ascii_graphic()),
        "{name} must contain only visible ASCII characters"
    );
    Ok(secret.into_bytes().into())
}
