//! The gateway answers with the same errors as the services. These map the
//! failures of its own dependencies; the underlying message is logged by
//! `AppError` and never sent to the caller.

pub use ed_errors::{AppError, AppResult};

pub fn upstream(error: reqwest::Error) -> AppError {
    AppError::Infra(format!("upstream: {error}"))
}

pub fn session_store(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("redis: {error}"))
}
