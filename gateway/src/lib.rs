//! `gateway` -- Rust API gateway (replaces the previous Python FastAPI one).
//!
//! Responsibilities:
//! - **Auth**: browser sessions (HttpOnly cookie, stored in Redis)
//! - **Reverse-proxy**: `/api/v1/{svc}/{path:path}` -> upstream Rust service,
//!   with a short-lived token naming the signed-in user
//! - **WebSocket proxy**: `/ws/{svc}/{path:path}` -> upstream Rust service,
//!   closed when the session ends
//! - **Rate limiting**: Redis token-bucket per user (or client address)
//! - **Idempotency**: `Idempotency-Key` header replay (Redis-backed)
//! - **Correlation**: `X-Correlation-Id` propagation across hops
//!
//! Configuration via env (see `config.rs`).

pub mod app;
pub mod auth;
pub mod config;
pub mod error;
pub mod health;
pub mod middleware;
pub mod proxy;
pub mod security;
pub mod state;
pub mod ws;
