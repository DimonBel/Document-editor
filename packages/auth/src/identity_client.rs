use std::{sync::Arc, time::Duration};

use reqwest::StatusCode;

use crate::token::User;

/// Looks accounts up in the identity service, so that an item can be shared
/// with a person by email address.
#[derive(Clone)]
pub struct IdentityClient {
    http: reqwest::Client,
    base_url: Arc<str>,
    /// Good for account lookups and nothing else.
    lookup_token: Arc<str>,
}

impl IdentityClient {
    pub fn new(base_url: &str, lookup_token: &str) -> Result<Self, reqwest::Error> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()?,
            base_url: base_url.trim_end_matches('/').into(),
            lookup_token: lookup_token.into(),
        })
    }

    /// `None` when no account uses this address.
    pub async fn find_by_email(&self, email: &str) -> Result<Option<User>, reqwest::Error> {
        let response = self
            .http
            .post(format!("{}/internal/users/by-email", self.base_url))
            .bearer_auth(&self.lookup_token)
            .json(&std::collections::HashMap::from([("email", email)]))
            .send()
            .await?;
        if matches!(
            response.status(),
            StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST
        ) {
            return Ok(None);
        }
        Ok(Some(response.error_for_status()?.json().await?))
    }
}
