use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

const ISSUER: &str = "ed-gateway";
const AUDIENCE: &str = "ed-internal";
const TTL_SECS: i64 = 60;
const LEEWAY_SECS: u64 = 5;

/// The signed-in person a request is made for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub email: String,
}

#[derive(Debug, Error)]
#[error("invalid internal token: {0}")]
pub struct TokenError(#[from] jsonwebtoken::errors::Error);

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    email: String,
    iss: String,
    aud: String,
    iat: i64,
    exp: i64,
}

pub fn issue_internal_token(secret: &str, user: &User) -> Result<String, TokenError> {
    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        sub: user.id,
        email: user.email.clone(),
        iss: ISSUER.into(),
        aud: AUDIENCE.into(),
        iat: now,
        exp: now + TTL_SECS,
    };
    Ok(encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )?)
}

pub fn verify_internal_token(secret: &str, token: &str) -> Result<User, TokenError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = LEEWAY_SECS;
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[AUDIENCE]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )?
    .claims;
    Ok(User {
        id: claims.sub,
        email: claims.email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "unit-test-secret-that-is-long-enough-0123";

    fn alice() -> User {
        User {
            id: Uuid::from_u128(1),
            email: "alice@example.test".into(),
        }
    }

    #[test]
    fn token_round_trip_keeps_the_user() {
        let token = issue_internal_token(SECRET, &alice()).expect("token");
        assert_eq!(
            verify_internal_token(SECRET, &token).expect("user"),
            alice()
        );
    }

    #[test]
    fn token_signed_with_another_secret_is_rejected() {
        let token = issue_internal_token(SECRET, &alice()).expect("token");
        let other = "another-secret-that-is-long-enough-456789";
        assert!(verify_internal_token(other, &token).is_err());
    }
}
