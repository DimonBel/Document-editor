use crate::AppError;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    pub detail: Option<String>,
    pub instance: Option<String>,
}
impl ProblemDetails {
    pub fn from_app(err: &AppError, instance: Option<String>) -> Self {
        let status = err.http_status();
        let title = match err {
            AppError::Domain(_) => "Domain error",
            AppError::Infra(_) => "Infrastructure error",
            AppError::Broker(_) => "Broker error",
            AppError::Auth(_) => "Unauthorized",
            AppError::BadRequest(_) => "Bad request",
            AppError::Conflict(_) => "Conflict",
            AppError::Forbidden(_) => "Forbidden",
            AppError::Busy(_) => "Too busy",
            AppError::Validation(_) => "Validation failed",
            AppError::NotFound => "Not found",
            AppError::Internal(_) => "Internal server error",
        }
        .to_string();
        // Server-side failures are logged, never described to the caller: the
        // message can contain database or broker internals.
        let detail = match err {
            AppError::Infra(_) | AppError::Broker(_) | AppError::Internal(_) => None,
            AppError::Validation(message)
            | AppError::BadRequest(message)
            | AppError::Conflict(message)
            | AppError::Auth(message)
            | AppError::Forbidden(message)
            | AppError::Busy(message) => Some(message.clone()),
            AppError::Domain(ed_domain::DomainError::Validation(message)) => Some(message.clone()),
            AppError::Domain(error) => Some(error.to_string()),
            AppError::NotFound => Some("not found".to_string()),
        };
        Self {
            kind: format!("about:blank#{status}"),
            title,
            status,
            detail,
            instance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_errors_are_not_described_to_the_caller() {
        let error = AppError::Internal("pg: password authentication failed".into());
        assert_eq!(ProblemDetails::from_app(&error, None).detail, None);
    }

    #[test]
    fn validation_errors_keep_their_message() {
        let error = AppError::Validation("title is too long".into());
        let problem = ProblemDetails::from_app(&error, None);
        assert_eq!(problem.detail.as_deref(), Some("title is too long"));
    }
}
