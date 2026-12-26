use ed_service::required_env;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub rabbit_url: String,
    pub identity_url: String,
    /// Verifies the tokens the gateway signs for this service.
    pub token_secret: String,
    /// Lets this service look accounts up in identity.
    pub lookup_token: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: required_env("DATABASE_URL")?,
            rabbit_url: required_env("RABBITMQ_URL")?,
            identity_url: required_env("IDENTITY_SERVICE_URL")?,
            token_secret: ed_auth::secret_from_env("SERVICE_TOKEN_SECRET")?,
            lookup_token: ed_auth::secret_from_env("IDENTITY_LOOKUP_TOKEN")?,
        })
    }
}
