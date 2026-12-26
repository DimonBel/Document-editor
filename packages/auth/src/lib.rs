//! Identity shared by the gateway and the services behind it.
//!
//! The gateway authenticates the browser session and forwards a short-lived
//! token naming the user. Services verify it with [`require_user`] and decide
//! for themselves what that user may touch.

mod identity_client;
mod middleware;
mod revocation;
mod secret;
mod token;

pub use identity_client::IdentityClient;
pub use middleware::{require_user, ServiceAuth};
pub use revocation::{Revocation, Revocations};
pub use secret::{secret_from_env, validate_secret, SecretError};
pub use token::{issue_internal_token, verify_internal_token, TokenError, User};
