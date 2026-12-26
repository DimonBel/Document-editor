//! The error every HTTP surface returns, as RFC 7807 problem details.

pub mod problem;
pub use problem::ProblemDetails;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "details")]
pub enum AppError {
    #[error(transparent)]
    Domain(ed_domain::DomainError),
    #[error("infra: {0}")]
    Infra(String),
    #[error("broker: {0}")]
    Broker(String),
    #[error("auth: {0}")]
    Auth(String),
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("validation: {0}")]
    Validation(String),
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("busy: {0}")]
    Busy(String),
    #[error("not found")]
    NotFound,
    #[error("internal: {0}")]
    Internal(String),
}

impl AppError {
    pub fn http_status(&self) -> u16 {
        match self {
            AppError::Domain(d) => match d {
                ed_domain::DomainError::NotFound { .. } => 404,
                ed_domain::DomainError::Validation(_) => 422,
                ed_domain::DomainError::Conflict(_) => 409,
                ed_domain::DomainError::Unauthorized(_) => 401,
                ed_domain::DomainError::Forbidden(_) => 403,
                ed_domain::DomainError::Invariant(_) => 400,
            },
            AppError::BadRequest(_) => 400,
            AppError::Auth(_) => 401,
            AppError::Forbidden(_) => 403,
            AppError::NotFound => 404,
            AppError::Conflict(_) => 409,
            AppError::Validation(_) => 422,
            AppError::Busy(_) => 429,
            AppError::Internal(_) => 500,
            AppError::Infra(_) | AppError::Broker(_) => 502,
        }
    }

    pub fn to_problem(&self, instance: Option<String>) -> ProblemDetails {
        ProblemDetails::from_app(self, instance)
    }
}

pub type AppResult<T> = std::result::Result<T, AppError>;

impl From<ed_domain::DomainError> for AppError {
    fn from(v: ed_domain::DomainError) -> Self {
        AppError::Domain(v)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        AppError::Internal(format!("json: {error}"))
    }
}

#[cfg(feature = "axum")]
impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        if matches!(
            self,
            AppError::Infra(_) | AppError::Broker(_) | AppError::Internal(_)
        ) {
            tracing::error!(error = %self, "request failed");
        }
        let status = http::StatusCode::from_u16(self.http_status())
            .unwrap_or(http::StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = (status, axum::Json(self.to_problem(None))).into_response();
        let headers = response.headers_mut();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("application/problem+json"),
        );
        if matches!(self, AppError::Busy(_)) {
            headers.insert(
                http::header::RETRY_AFTER,
                http::HeaderValue::from_static("2"),
            );
        }
        response
    }
}
