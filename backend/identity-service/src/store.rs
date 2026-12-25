use serde::Serialize;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(FromRow, Serialize)]
pub struct User {
    pub id: Uuid,
    pub email: String,
}

#[derive(FromRow)]
pub struct UserCredentials {
    pub id: Uuid,
    pub email: String,
    pub password_hash: String,
}

pub async fn create(pool: &PgPool, email: &str, password_hash: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "INSERT INTO identity_users (id, email, password_hash)
         VALUES ($1, $2, $3)
         ON CONFLICT (email) DO NOTHING
         RETURNING id, email",
    )
    .bind(Uuid::now_v7())
    .bind(email)
    .bind(password_hash)
    .fetch_optional(pool)
    .await
}

pub async fn by_email(pool: &PgPool, email: &str) -> sqlx::Result<Option<UserCredentials>> {
    sqlx::query_as("SELECT id, email, password_hash FROM identity_users WHERE email = $1")
        .bind(email)
        .fetch_optional(pool)
        .await
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<User>> {
    sqlx::query_as("SELECT id, email FROM identity_users WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}
