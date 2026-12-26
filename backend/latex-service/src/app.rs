//! HTTP surface of the compiler. The service keeps no data.

use axum::{
    extract::State,
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
use ed_auth::{ServiceAuth, User};
use ed_errors::AppResult;
use serde::{Deserialize, Serialize};
use tower_http::trace::TraceLayer;

use crate::{compiler, config::Config, queue::CompileQueue};

/// People waiting for or using the compiler at once.
const MAX_QUEUED_USERS: usize = 8;
const DOCX_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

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

    // /api/latex/* needs a gateway token naming the user.
    let protected = Router::new()
        .route("/api/latex/compile", post(compile))
        .route("/api/latex/to-docx", post(to_docx))
        .route_layer(axum::middleware::from_fn_with_state(
            ServiceAuth::new(cfg.token_secret),
            ed_auth::require_user,
        ));

    let router = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .merge(protected)
        .with_state(CompileQueue::new(cfg.max_concurrency, MAX_QUEUED_USERS))
        .layer(TraceLayer::new_for_http());

    ed_service::serve(router, ed_service::bind_address()?).await
}

/// Answers with the PDF when the client accepts one, otherwise with a summary.
pub async fn compile(
    State(queue): State<CompileQueue>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
    Json(body): Json<CompileIn>,
) -> AppResult<Response> {
    let _slot = queue.enter(user.id).await?;
    let started = std::time::Instant::now();
    let pdf = compiler::pdf(&body.source).await?;

    let wants_pdf = headers
        .get(header::ACCEPT)
        .and_then(|accept| accept.to_str().ok())
        .is_some_and(|accept| {
            accept
                .split(',')
                .any(|media| media.trim() == "application/pdf")
        });
    Ok(if wants_pdf {
        ([(header::CONTENT_TYPE, "application/pdf")], pdf).into_response()
    } else {
        Json(CompileOut {
            status: "ok",
            pdf_bytes: pdf.len(),
            seconds: started.elapsed().as_secs_f64(),
        })
        .into_response()
    })
}

pub async fn to_docx(
    State(queue): State<CompileQueue>,
    Extension(user): Extension<User>,
    Json(body): Json<CompileIn>,
) -> AppResult<Response> {
    let _slot = queue.enter(user.id).await?;
    let document = compiler::docx(&body.source).await?;
    Ok(([(header::CONTENT_TYPE, DOCX_TYPE)], document).into_response())
}
