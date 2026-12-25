//! Environment configuration.

use std::collections::HashMap;
use std::env;

#[derive(Clone, Debug)]
pub struct UpstreamConfig {
    pub name: String,
    pub base_url: String,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub service_name: String,
    pub database_url: String,
    pub mongo_url: String,
    pub redis_url: String,
    pub rabbitmq_url: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub jwks_url: String,
    pub internal_service_token_secret: String,
    pub otel_endpoint: String,
    pub identity_url: String,
    pub editor_origin: String,
    pub rate_limit: HashMap<String, (u32, u32)>,  // prefix -> (capacity, refill_per_sec)
    pub services: HashMap<String, UpstreamConfig>,
    /// Path on disk where the gateway persists its RSA keypair (issue #212).
    /// Defaults to `/var/lib/ed/gateway/keys.json`; operators can override
    /// with `GATEWAY_KEYS_PATH`. In dev mode (`ED_DEV_MODE=1`) keys are
    /// regenerated every restart unless the file already exists.
    pub keys_path: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        // Issue #253: treat ED_DEV_MODE as truthy (1/true/yes), not
        // merely "set". Operators occasionally leave it set as "" in
        // shared env files and end up with dev-mode silently enabled.
        let dev_mode = matches!(
            env::var("ED_DEV_MODE").ok().as_deref().map(str::to_ascii_lowercase).as_deref(),
            Some("1") | Some("true") | Some("yes") | Some("on")
        );

        let host = env::var("GATEWAY_HOST").unwrap_or_else(|_| "0.0.0.0".into());
        let port: u16 = env::var("GATEWAY_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(8080);
        let service_name = env::var("SERVICE_NAME").unwrap_or_else(|_| "gateway".into());
        let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://ed:ed@postgres:5432/ed".into());
        let mongo_url = env::var("MONGO_URL").unwrap_or_else(|_| "mongodb://mongo:27017/ed".into());
        let redis_url = env::var("REDIS_URL").unwrap_or_else(|_| "redis://redis:6379".into());
        let rabbitmq_url = env::var("RABBITMQ_URL").unwrap_or_else(|_| "amqp://guest:guest@rabbit:5672/%2f".into());
        let jwt_issuer = env::var("JWT_ISSUER").unwrap_or_else(|_| "ed-gateway".into());
        let jwt_audience = env::var("JWT_AUDIENCE").unwrap_or_else(|_| "ed-services".into());
        let jwks_url = env::var("JWKS_URL").unwrap_or_else(|_| "http://gateway:8080/.well-known/jwks.json".into());

        // Required production secrets: refuse weak defaults unless `ED_DEV_MODE` is set.
        let internal_service_token_secret = env::var("INTERNAL_SERVICE_TOKEN_SECRET")
            .unwrap_or_else(|_| {
                if dev_mode { "dev-only-secret".to_string() }
                else {
                    eprintln!("FATAL: INTERNAL_SERVICE_TOKEN_SECRET is not set. Refusing to start with the placeholder.");
                    std::process::exit(78);
                }
            });
        if !dev_mode && (internal_service_token_secret.len() < 32 || internal_service_token_secret == "changeme") {
            eprintln!("FATAL: INTERNAL_SERVICE_TOKEN_SECRET is weak (length {}). Refusing to start.", internal_service_token_secret.len());
            std::process::exit(78);
        }

        let identity_url = env::var("IDENTITY_SERVICE_URL")
            .unwrap_or_else(|_| "http://identity-service:8080".into());
        let origin = env::var("EDITOR_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:5173".into());
        let editor_url = url::Url::parse(&origin)?;
        let editor_origin = editor_url.origin().ascii_serialization();
        anyhow::ensure!(
            matches!(editor_url.scheme(), "http" | "https")
                && origin.trim_end_matches('/') == editor_origin,
            "EDITOR_ORIGIN must be an HTTP or HTTPS origin"
        );

        let otel_endpoint = env::var("OTEL_EXPORTER_OTLP_ENDPOINT").unwrap_or_default();

        // Default rate-limit: 100 req / 60 sec for /api/v1/*
        let mut rate_limit = HashMap::new();
        rate_limit.insert("/api/v1/room-service".to_string(),  (100, 60));
        rate_limit.insert("/api/v1/doc-service".to_string(),   (100, 60));
        rate_limit.insert("/api/v1/latex-service".to_string(), ( 20, 60));

        // Upstream services
        let mut services = HashMap::new();
        for svc in ["room-service", "doc-service", "latex-service"] {
            let base = env::var(format!("{}_URL", svc.to_uppercase().replace('-', "_")))
                .unwrap_or_else(|_| format!("http://{}:8080", svc));
            services.insert(svc.to_string(), UpstreamConfig { name: svc.into(), base_url: base });
        }

        let keys_path = env::var("GATEWAY_KEYS_PATH")
            .unwrap_or_else(|_| "/var/lib/ed/gateway/keys.json".into());

        Ok(Self { host, port, service_name, database_url, mongo_url, redis_url, rabbitmq_url,
                  jwt_issuer, jwt_audience, jwks_url, internal_service_token_secret, otel_endpoint, identity_url, editor_origin,
                  rate_limit, services, keys_path })
    }

    pub fn bind_addr(&self) -> String { format!("{}:{}", self.host, self.port) }
}
