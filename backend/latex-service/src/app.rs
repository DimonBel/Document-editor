//! `latex-service` -- axum, real vertical slice with bounded execution.
//!
//! Per #146 (vertical-slice) + per #138 (LaTeX DoS hardening):
//!   - `/api/latex/compile` runs `pdflatex` with `-no-shell-escape`,
//!     a 30 s wall-clock timeout (via `tokio::time::timeout`), and a
//!     1 MiB source guard.
//!   - `/api/latex/to-docx` converts LaTeX using sandboxed Pandoc.
//!   - A semaphore caps concurrency at 1 (single-worker); bump via
//!     `LATEX_MAX_CONCURRENCY` when scaling out.

use axum::{
    extract::State,
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use ed_cache::Cache;
use ed_messaging_rabbitmq::{IEventBus, OutboxRelayService};
use ed_persistence_postgres::{EfOutboxStore, OutboxStore};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::Semaphore;
use tower_http::trace::TraceLayer;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub cache: Cache,
    pub outbox: Arc<dyn OutboxStore>,
    pub event_bus: Arc<dyn IEventBus>,
    pub relay: Arc<OutboxRelayService>,
    pub permit: Arc<Semaphore>,
    pub max_bytes: usize,
    pub timeout_secs: u64,
}

#[derive(Debug, Deserialize)]
pub struct CompileIn {
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct CompileOut {
    pub status: &'static str,
    pub pdf_bytes: usize,
    pub seconds: f64,
}

pub async fn run() -> anyhow::Result<()> {
    let cfg = Config::from_env()?;
    ed_observability::init_tracing("latex-service", true);

    let pool = sqlx::PgPool::connect(&cfg.database_url).await?;
    sqlx::migrate!("../../packages/persistence-postgres/src/migrations")
        .run(&pool)
        .await
        .map_err(|e| anyhow::anyhow!("migration failed: {e}"))?;

    let outbox: Arc<dyn OutboxStore> = Arc::new(EfOutboxStore { pool });
    let redis = deadpool_redis::Config::from_url(&cfg.redis_url)
        .create_pool(Some(deadpool_redis::Runtime::Tokio1))?;
    let cache = Cache::new(redis);

    let event_bus = ed_messaging_rabbitmq::RabbitEventBus::connect(
        &cfg.rabbit_url,
        ed_messaging_rabbitmq::Topology::default(),
    )
    .await?;
    let event_bus = Arc::new(event_bus) as Arc<dyn IEventBus>;
    let relay = Arc::new(OutboxRelayService {
        store: Arc::clone(&outbox),
        bus: Arc::clone(&event_bus),
        poll_interval: std::time::Duration::from_millis(500),
        batch_size: 50,
        max_attempts: 5,
        backoff_base_ms: 500,
        lease_secs: 60,
        backoff_max_ms: 60_000,
        relay_id: format!("latex-service@{}", uuid::Uuid::new_v4()),
    });
    let relay_clone = Arc::clone(&relay);
    tokio::spawn(async move {
        relay_clone.run().await;
    });

    let max_conc = std::env::var("LATEX_MAX_CONCURRENCY")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let app = AppState {
        cache,
        outbox: Arc::clone(&outbox),
        event_bus: Arc::clone(&event_bus),
        relay,
        permit: Arc::new(Semaphore::new(max_conc)),
        max_bytes: 1_048_576, // 1 MiB
        timeout_secs: 30,
    };

    // Issue #217: enforce internal-JWT auth on every non-healthz route.
    let internal_secret =
        std::env::var("INTERNAL_SERVICE_TOKEN_SECRET").unwrap_or_else(|_| "dev-only-secret".into());
    let verifier = Arc::new(ed_auth::JwtVerifier::new_from_secret(
        internal_secret.as_bytes(),
        "ed-gateway",
        "internal",
    ));

    let router = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/latex/compile", post(compile))
        .route("/api/latex/to-docx", post(to_docx))
        .with_state(app)
        // Issue #217+#221: require internal JWT auth. Previously
        // /api/latex/* was open to the public; a JWT minted by the
        // gateway is now mandatory.
        .layer(axum::middleware::from_fn_with_state(
            verifier.clone(),
            crate::auth::require_internal_auth,
        ))
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(addr = %addr, max_conc, "latex-service listening");
    Ok(axum::serve(listener, router).await?)
}

pub async fn compile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CompileIn>,
) -> Result<Response, ed_errors::AppError> {
    use ed_errors::AppError;
    if body.source.len() > state.max_bytes {
        return Err(AppError::Validation(format!(
            "source exceeds {} bytes",
            state.max_bytes
        )));
    }

    // Bounded concurrency: never more than `LATEX_MAX_CONCURRENCY`
    // concurrent `pdflatex` children. Acquired before computing so
    // the timeout below can fail fast.
    let _permit = state
        .permit
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| AppError::Internal("latex concurrency: semaphore closed".into()))?;

    let started = std::time::Instant::now();
    let work_dir = tempfile::tempdir()
        .map_err(|e| AppError::Internal(format!("pdflatex temporary directory: {e}")))?;
    tokio::fs::write(work_dir.path().join("document.tex"), body.source)
        .await
        .map_err(|e| AppError::Internal(format!("pdflatex source write: {e}")))?;

    let mut command = Command::new("pdflatex");
    command
        .current_dir(work_dir.path())
        .args([
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "-halt-on-error",
            "document.tex",
        ])
        .env("openin_any", "p")
        .env("openout_any", "p")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    let timeout = Duration::from_secs(state.timeout_secs);
    let status = tokio::time::timeout(timeout, command.status())
        .await
        .map_err(|_| {
            AppError::Internal(format!(
                "pdflatex exceeded timeout of {}s",
                state.timeout_secs
            ))
        })?
        .map_err(|e| AppError::Internal(format!("pdflatex execution: {e}")))?;
    if !status.success() {
        return Err(AppError::Validation(
            "pdflatex could not compile the source".into(),
        ));
    }

    let pdf_path = work_dir.path().join("document.pdf");
    let pdf_size = tokio::fs::metadata(&pdf_path)
        .await
        .map_err(|e| AppError::Internal(format!("pdflatex PDF output: {e}")))?
        .len();
    let wants_pdf = headers
        .get(header::ACCEPT)
        .and_then(|accept| accept.to_str().ok())
        .is_some_and(|accept| {
            accept
                .split(',')
                .any(|media| media.trim() == "application/pdf")
        });
    if wants_pdf {
        if pdf_size > 16 * 1024 * 1024 {
            return Err(AppError::Validation("generated PDF exceeds 16 MiB".into()));
        }
        let pdf = tokio::fs::read(&pdf_path)
            .await
            .map_err(|e| AppError::Internal(format!("pdflatex PDF read: {e}")))?;
        return Ok(([(header::CONTENT_TYPE, "application/pdf")], pdf).into_response());
    }
    Ok(Json(CompileOut {
        status: "ok",
        pdf_bytes: pdf_size as usize,
        seconds: started.elapsed().as_secs_f64(),
    })
    .into_response())
}

pub async fn to_docx(
    State(state): State<AppState>,
    Json(body): Json<CompileIn>,
) -> Result<Response, ed_errors::AppError> {
    use ed_errors::AppError;
    if body.source.len() > state.max_bytes {
        return Err(AppError::Validation(format!(
            "source exceeds {} bytes",
            state.max_bytes
        )));
    }
    let _permit = state
        .permit
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| AppError::Internal("latex concurrency: semaphore closed".into()))?;
    let work_dir = tempfile::tempdir()
        .map_err(|e| AppError::Internal(format!("DOCX temporary directory: {e}")))?;
    tokio::fs::write(work_dir.path().join("document.tex"), body.source)
        .await
        .map_err(|e| AppError::Internal(format!("DOCX source write: {e}")))?;
    tokio::fs::write(work_dir.path().join("strip.lua"), DOCX_FILTER)
        .await
        .map_err(|e| AppError::Internal(format!("DOCX filter write: {e}")))?;
    // Step 1 parses the untrusted LaTeX inside pandoc's sandbox, so it cannot
    // read other files.
    run_pandoc(
        work_dir.path(),
        &[
            "--sandbox",
            "--from=latex",
            "--to=json",
            "--output=document.json",
            "document.tex",
        ],
        state.timeout_secs,
    )
    .await?;
    // Step 2 writes the DOCX from the parsed tree. The sandbox is off here
    // because the writer needs pandoc's data files; the filter removes every
    // element that could make it open a file named by the source.
    run_pandoc(
        work_dir.path(),
        &[
            "--from=json",
            "--to=docx",
            "--lua-filter=strip.lua",
            "--output=document.docx",
            "document.json",
        ],
        state.timeout_secs,
    )
    .await?;
    let path = work_dir.path().join("document.docx");
    let size = tokio::fs::metadata(&path)
        .await
        .map_err(|e| AppError::Internal(format!("DOCX output: {e}")))?
        .len();
    if size > 16 * 1024 * 1024 {
        return Err(AppError::Validation("generated DOCX exceeds 16 MiB".into()));
    }
    let data = tokio::fs::read(path)
        .await
        .map_err(|e| AppError::Internal(format!("DOCX read: {e}")))?;
    Ok((
        [(
            header::CONTENT_TYPE,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        )],
        data,
    )
        .into_response())
}

/// Images are replaced by their caption and raw markup is dropped, so the
/// DOCX writer never reads a path or injects markup that came from the source.
const DOCX_FILTER: &str = "function Image(el) return el.caption end\n\
function RawInline() return {} end\n\
function RawBlock() return {} end\n";

async fn run_pandoc(
    dir: &std::path::Path,
    args: &[&str],
    timeout_secs: u64,
) -> Result<(), ed_errors::AppError> {
    use ed_errors::AppError;
    let mut command = Command::new("pandoc");
    command
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(Duration::from_secs(timeout_secs), command.status())
        .await
        .map_err(|_| AppError::Internal("DOCX conversion timed out".into()))?
        .map_err(|e| AppError::Internal(format!("DOCX conversion: {e}")))?;
    if !status.success() {
        return Err(AppError::Validation(
            "could not convert LaTeX to DOCX".into(),
        ));
    }
    Ok(())
}
