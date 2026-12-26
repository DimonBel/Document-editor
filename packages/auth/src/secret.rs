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
    #[error("{0} is not set")]
    Missing(&'static str),
    #[error("{0} needs at least {MIN_SECRET_LEN} characters")]
    TooShort(&'static str),
    #[error("{0} is published in the repository; generate your own")]
    Published(&'static str),
}

/// Checks the secret read from the variable `name`.
pub fn validate_secret(name: &'static str, secret: &str) -> Result<(), SecretError> {
    if PUBLISHED.contains(&secret) {
        return Err(SecretError::Published(name));
    }
    if secret.len() < MIN_SECRET_LEN {
        return Err(SecretError::TooShort(name));
    }
    Ok(())
}

pub fn secret_from_env(name: &'static str) -> Result<String, SecretError> {
    let secret = std::env::var(name).map_err(|_| SecretError::Missing(name))?;
    validate_secret(name, &secret)?;
    Ok(secret)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_secret_rejects_short_values() {
        assert_eq!(
            validate_secret("S", "short"),
            Err(SecretError::TooShort("S"))
        );
    }

    #[test]
    fn validate_secret_rejects_committed_values() {
        assert_eq!(
            validate_secret("S", "local-development-secret-change-me-32-bytes"),
            Err(SecretError::Published("S"))
        );
    }

    #[test]
    fn validate_secret_accepts_a_long_private_value() {
        assert_eq!(validate_secret("S", &"k".repeat(48)), Ok(()));
    }
}
