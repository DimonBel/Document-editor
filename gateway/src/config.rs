//! Environment configuration.

use std::collections::HashMap;
use std::env;

#[derive(Clone, Debug)]
pub struct UpstreamConfig {
    pub name: String,
    pub base_url: String,
    /// Signs the tokens only this service accepts.
    pub token_secret: String,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub service_name: String,
    pub redis_url: String,
    /// The gateway's credential with identity.
    pub identity_token_secret: String,
    pub identity_url: String,
    pub editor_origin: String,
    pub allowed_origins: String,
    /// Set when a reverse proxy in front of the gateway overwrites
    /// `X-Forwarded-For`. Without it the header is ignored.
    pub trust_proxy: bool,
    pub services: HashMap<String, UpstreamConfig>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Build the configuration from any key/value source, so tests can
    /// supply values without touching the process environment.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let host = lookup("GATEWAY_HOST").unwrap_or_else(|| "0.0.0.0".into());
        let port: u16 = lookup("GATEWAY_PORT")
            .and_then(|s| s.parse().ok())
            .unwrap_or(8080);
        let service_name = lookup("SERVICE_NAME").unwrap_or_else(|| "gateway".into());
        let redis_url = lookup("REDIS_URL").unwrap_or_else(|| "redis://redis:6379".into());

        let secret = |name: &'static str| -> Result<String, ed_auth::SecretError> {
            let value = lookup(name).ok_or(ed_auth::SecretError::Missing(name))?;
            ed_auth::validate_secret(name, &value)?;
            Ok(value)
        };
        let identity_token_secret = secret("IDENTITY_TOKEN_SECRET")?;

        let identity_url =
            lookup("IDENTITY_SERVICE_URL").unwrap_or_else(|| "http://identity-service:8080".into());
        let origin = lookup("EDITOR_ORIGIN").unwrap_or_else(|| "http://localhost:5173".into());
        let editor_url = url::Url::parse(&origin)?;
        let editor_origin = editor_url.origin().ascii_serialization();
        anyhow::ensure!(
            matches!(editor_url.scheme(), "http" | "https")
                && origin.trim_end_matches('/') == editor_origin,
            "EDITOR_ORIGIN must be an HTTP or HTTPS origin"
        );
        let allowed_origins =
            lookup("GATEWAY_ALLOWED_ORIGINS").unwrap_or_else(|| editor_origin.clone());
        let trust_proxy = lookup("GATEWAY_TRUST_PROXY").is_some_and(|value| value == "true");

        // Upstream services
        let mut services = HashMap::new();
        for (svc, secret_name) in [
            ("room-service", "ROOM_TOKEN_SECRET"),
            ("doc-service", "DOC_TOKEN_SECRET"),
            ("latex-service", "LATEX_TOKEN_SECRET"),
        ] {
            let base = lookup(&format!("{}_URL", svc.to_uppercase().replace('-', "_")))
                .unwrap_or_else(|| format!("http://{svc}:8080"));
            services.insert(
                svc.to_string(),
                UpstreamConfig {
                    name: svc.into(),
                    base_url: base,
                    token_secret: secret(secret_name)?,
                },
            );
        }

        Ok(Self {
            host,
            port,
            service_name,
            redis_url,
            identity_token_secret,
            identity_url,
            editor_origin,
            allowed_origins,
            trust_proxy,
            services,
        })
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
