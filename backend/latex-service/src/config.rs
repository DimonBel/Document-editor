#[derive(Clone)]
pub struct Config {
    /// Verifies the tokens the gateway signs for this service.
    pub token_secret: String,
    /// Compilations that may run at once.
    pub max_concurrency: usize,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            token_secret: ed_auth::secret_from_env("SERVICE_TOKEN_SECRET")?,
            max_concurrency: std::env::var("LATEX_MAX_CONCURRENCY")
                .ok()
                .and_then(|value| value.parse().ok())
                .filter(|workers| *workers > 0)
                .unwrap_or(1),
        })
    }
}
