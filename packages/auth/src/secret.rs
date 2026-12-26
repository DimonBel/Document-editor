use thiserror::Error;

const MIN_SECRET_LEN: usize = 32;

/// Values that have been committed to this repository. Anyone can read them,
/// so accepting one would let anyone sign a token for any user.
const PUBLISHED: &[&str] = &[
    "local-development-secret-change-me-32-bytes",
    "change-me-change-me-change-me-change-me",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SecretError {
    #[error("INTERNAL_SERVICE_TOKEN_SECRET is not set")]
    Missing,
    #[error("INTERNAL_SERVICE_TOKEN_SECRET needs at least {MIN_SECRET_LEN} characters")]
    TooShort,
    #[error("INTERNAL_SERVICE_TOKEN_SECRET is published in the repository; generate your own")]
    Published,
}

pub fn validate_secret(secret: &str) -> Result<(), SecretError> {
    if PUBLISHED.contains(&secret) {
        return Err(SecretError::Published);
    }
    if secret.len() < MIN_SECRET_LEN {
        return Err(SecretError::TooShort);
    }
    Ok(())
}

pub fn secret_from_env() -> Result<String, SecretError> {
    let secret =
        std::env::var("INTERNAL_SERVICE_TOKEN_SECRET").map_err(|_| SecretError::Missing)?;
    validate_secret(&secret)?;
    Ok(secret)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_secret_rejects_short_values() {
        assert_eq!(validate_secret("short"), Err(SecretError::TooShort));
    }

    #[test]
    fn validate_secret_rejects_committed_values() {
        assert_eq!(
            validate_secret("local-development-secret-change-me-32-bytes"),
            Err(SecretError::Published)
        );
    }

    #[test]
    fn validate_secret_accepts_a_long_private_value() {
        assert_eq!(validate_secret(&"k".repeat(48)), Ok(()));
    }
}
