//! Configuration and error mapping of the gateway.

use axum::http::StatusCode;
use gateway::config::Config;
use gateway::error::AppError;

const TEST_SECRET: &str = "unit-test-secret-that-is-long-enough-0123";

fn config_with(extra: &[(&str, &str)]) -> anyhow::Result<Config> {
    Config::from_lookup(|key| {
        extra
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| (*value).to_string())
            .or_else(|| {
                key.ends_with("_TOKEN_SECRET")
                    .then(|| TEST_SECRET.to_string())
            })
    })
}

#[test]
fn config_uses_defaults_when_only_the_secrets_are_set() {
    let cfg = config_with(&[]).expect("config");
    assert!(cfg.services.contains_key("room-service"));
    assert!(cfg.services.contains_key("doc-service"));
    assert!(cfg.services.contains_key("latex-service"));
    assert_eq!(cfg.allowed_origins, cfg.editor_origin);
    assert!(!cfg.trust_proxy);
}

#[test]
fn config_without_secret_is_rejected() {
    assert!(Config::from_lookup(|_| None).is_err());
}

#[test]
fn config_rejects_the_secret_published_in_the_repository() {
    let published = "local-development-secret-change-me-32-bytes";
    assert!(config_with(&[("DOC_TOKEN_SECRET", published)]).is_err());
}

#[test]
fn config_has_no_development_bypass_for_the_secret() {
    let weak = [("ED_DEV_MODE", "1"), ("IDENTITY_TOKEN_SECRET", "short")];
    assert!(config_with(&weak).is_err());
}

#[test]
fn config_bind_addr_includes_host_and_port() {
    let cfg = config_with(&[]).expect("config");
    assert!(cfg.bind_addr().contains(':'));
}

#[test]
fn app_error_status_mapping() {
    let cases = [
        (AppError::NotFound, StatusCode::NOT_FOUND),
        (AppError::Auth("x".into()), StatusCode::UNAUTHORIZED),
        (AppError::Forbidden("x".into()), StatusCode::FORBIDDEN),
        (AppError::Busy("x".into()), StatusCode::TOO_MANY_REQUESTS),
        (AppError::Infra("x".into()), StatusCode::BAD_GATEWAY),
    ];
    for (error, status) in cases {
        assert_eq!(error.http_status(), status.as_u16(), "{error}");
    }
}

#[test]
fn app_error_problem_hides_internal_detail() {
    let problem = AppError::Internal("redis password rejected".into()).to_problem(None);
    assert_eq!(problem.status, 500);
    assert_eq!(problem.detail, None);
}
