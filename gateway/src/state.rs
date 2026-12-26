//! Shared application state, wired into every handler via `axum::extract::State`.

use std::sync::Arc;

use deadpool_redis::Pool as RedisPool;
use tokio::sync::broadcast;

use crate::config::{Config, UpstreamConfig};

/// Process-wide state. Cheap to clone (everything inside is `Arc`).
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub redis: RedisPool,
    pub http: reqwest::Client,
    pub identity_http: reqwest::Client,
    /// Keys of sessions that were just ended; open sockets listen for theirs.
    pub ended_sessions: broadcast::Sender<Arc<str>>,
}

impl AppState {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        let cfg = Arc::new(config);

        // Redis pool
        let redis_cfg = deadpool_redis::Config::from_url(&cfg.redis_url);
        let redis = redis_cfg.create_pool(Some(deadpool_redis::Runtime::Tokio1))?;

        // HTTP client for upstream proxy
        let http = reqwest::Client::builder()
            .user_agent("ed-gateway/0.1")
            .timeout(std::time::Duration::from_secs(90))
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .build()?;

        let identity_http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(10))
            .build()?;

        Ok(Self {
            config: cfg,
            redis,
            http,
            identity_http,
            ended_sessions: broadcast::channel(256).0,
        })
    }

    /// Look up an upstream config by service name.
    pub fn upstream(&self, svc: &str) -> Option<UpstreamConfig> {
        self.config.services.get(svc).cloned()
    }
}
