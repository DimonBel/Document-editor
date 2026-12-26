use std::{sync::Arc, time::Duration};

use axum::{
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{credentials, store, store::User};

/// Password checks are deliberately slow and memory hungry.
const PASSWORD_WORKERS: usize = 2;
/// How long a sign-in waits for its turn before being told to try again.
const PASSWORD_WAIT: Duration = Duration::from_secs(5);

/// The credentials callers present.
#[derive(Clone)]
pub struct Tokens {
    /// Held by the gateway: may register and verify accounts.
    pub gateway: Arc<[u8]>,
    /// Held by services that share things: may only look accounts up.
    pub lookup: Arc<[u8]>,
}

#[derive(Clone)]
struct AppState {
    pool: PgPool,
    password_workers: Arc<Semaphore>,
    dummy_hash: Arc<str>,
}

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

struct ApiError(StatusCode, &'static str);

impl ApiError {
    fn internal(error: impl std::fmt::Display) -> Self {
        tracing::error!(%error, "identity operation failed");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "identity operation failed",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(ErrorBody { error: self.1 })).into_response()
    }
}

pub fn router(pool: PgPool, tokens: Tokens) -> anyhow::Result<Router> {
    let state = AppState {
        pool,
        password_workers: Arc::new(Semaphore::new(PASSWORD_WORKERS)),
        dummy_hash: credentials::hash_password(&Uuid::new_v4().to_string())?.into(),
    };
    let gateway_only = Router::new()
        .route("/internal/users/register", post(register))
        .route("/internal/users/verify", post(verify))
        .route("/internal/users/:id", get(find_user))
        .route_layer(middleware::from_fn_with_state(
            vec![Arc::clone(&tokens.gateway)],
            authorize,
        ));
    let lookup = Router::new()
        .route("/internal/users/by-email", post(find_user_by_email))
        .route_layer(middleware::from_fn_with_state(
            vec![tokens.gateway, tokens.lookup],
            authorize,
        ));

    Ok(Router::new()
        .route("/healthz", get(healthz))
        .merge(gateway_only)
        .merge(lookup)
        .layer(DefaultBodyLimit::max(8 * 1024))
        .with_state(state))
}

/// Readiness: the database must answer.
async fn healthz(State(state): State<AppState>) -> (StatusCode, &'static str) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "postgres unavailable"),
    }
}

async fn authorize(
    State(accepted): State<Vec<Arc<[u8]>>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let authorized = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|header| header.as_bytes().strip_prefix(b"Bearer "))
        .is_some_and(|token| {
            accepted
                .iter()
                .any(|expected| bool::from(token.ct_eq(expected)))
        });

    if !authorized {
        return Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "invalid service credentials",
        ));
    }
    Ok(next.run(request).await)
}

async fn register(
    State(state): State<AppState>,
    Json(body): Json<Credentials>,
) -> Result<(StatusCode, Json<User>), ApiError> {
    let email = credentials::normalize_email(&body.email).ok_or(ApiError(
        StatusCode::BAD_REQUEST,
        "enter a valid email address",
    ))?;
    if !credentials::valid_password(&body.password) {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "password must be 8 to 128 bytes",
        ));
    }

    let password_hash =
        run_password_task(&state, move || credentials::hash_password(&body.password)).await?;
    let user = store::create(&state.pool, &email, &password_hash)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError(
            StatusCode::CONFLICT,
            "an account already exists for this email",
        ))?;
    Ok((StatusCode::CREATED, Json(user)))
}

async fn verify(
    State(state): State<AppState>,
    Json(body): Json<Credentials>,
) -> Result<Json<User>, ApiError> {
    let invalid = || ApiError(StatusCode::UNAUTHORIZED, "invalid email or password");
    let email = credentials::normalize_email(&body.email).ok_or_else(invalid)?;
    if !credentials::valid_password(&body.password) {
        return Err(invalid());
    }

    let found = store::by_email(&state.pool, &email)
        .await
        .map_err(ApiError::internal)?;
    let dummy_hash = state.dummy_hash.clone();
    run_password_task(&state, move || {
        let hash = found
            .as_ref()
            .map(|record| record.password_hash.as_str())
            .unwrap_or(&dummy_hash);
        if !credentials::verify_password(&body.password, hash)? {
            return Ok(None);
        }
        Ok(found.map(|record| User {
            id: record.id,
            email: record.email,
        }))
    })
    .await?
    .map(Json)
    .ok_or_else(invalid)
}

#[derive(Deserialize)]
struct EmailLookup {
    email: String,
}

/// Lets a service share an item with an existing account.
async fn find_user_by_email(
    State(state): State<AppState>,
    Json(body): Json<EmailLookup>,
) -> Result<Json<User>, ApiError> {
    let not_found = || ApiError(StatusCode::NOT_FOUND, "account not found");
    let email = credentials::normalize_email(&body.email).ok_or_else(not_found)?;
    store::by_email(&state.pool, &email)
        .await
        .map_err(ApiError::internal)?
        .map(|record| {
            Json(User {
                id: record.id,
                email: record.email,
            })
        })
        .ok_or_else(not_found)
}

async fn find_user(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<User>, ApiError> {
    store::by_id(&state.pool, id)
        .await
        .map_err(ApiError::internal)?
        .map(Json)
        .ok_or(ApiError(StatusCode::NOT_FOUND, "account not found"))
}

async fn run_password_task<T: Send + 'static>(
    state: &AppState,
    task: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<T, ApiError> {
    let busy = || ApiError(StatusCode::SERVICE_UNAVAILABLE, "identity service is busy");
    let permit = tokio::time::timeout(
        PASSWORD_WAIT,
        state.password_workers.clone().acquire_owned(),
    )
    .await
    .map_err(|_| busy())?
    .map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        task()
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(ApiError::internal)
}
