//! The rules and queries of documents against a real PostgreSQL.
//!
//! Needs `DATABASE_URL`: `cargo test -p doc-service -- --ignored`. Every test
//! makes its own users and documents, so they share one database safely.

use std::{collections::HashMap, time::Duration};

use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use doc_service::{log::DocumentLog, model::Role, service::DocumentService};
use ed_auth::{IdentityClient, User};
use ed_collab::UpdateLog;
use ed_errors::AppError;
use sqlx::PgPool;
use tokio::sync::OnceCell;
use uuid::Uuid;
use yrs::{Doc, GetString, ReadTxn, StateVector, Text, Transact, Update};

static MIGRATED: OnceCell<()> = OnceCell::const_new();

async fn pool() -> PgPool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL names a test database");
    MIGRATED
        .get_or_init(|| async {
            let pool = ed_persistence_postgres::connect_in_schema(&url, "documents")
                .await
                .expect("connect");
            sqlx::migrate!("./migrations")
                .run(&pool)
                .await
                .expect("migrate");
        })
        .await;
    ed_persistence_postgres::connect_in_schema(&url, "documents")
        .await
        .expect("connect")
}

fn user(name: &str) -> User {
    let id = Uuid::new_v4();
    User {
        id,
        email: format!("{name}-{id}@example.test"),
    }
}

/// An identity service that knows exactly the given accounts.
async fn identity(known: &[&User]) -> IdentityClient {
    let accounts: HashMap<String, User> = known
        .iter()
        .map(|user| (user.email.clone(), (*user).clone()))
        .collect();
    async fn find(
        State(accounts): State<HashMap<String, User>>,
        Json(body): Json<HashMap<String, String>>,
    ) -> Result<Json<User>, StatusCode> {
        body.get("email")
            .and_then(|email| accounts.get(email))
            .cloned()
            .map(Json)
            .ok_or(StatusCode::NOT_FOUND)
    }
    let router = Router::new()
        .route("/internal/users/by-email", post(find))
        .with_state(accounts);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    IdentityClient::new(&format!("http://{address}"), "lookup").expect("client")
}

async fn service(known: &[&User]) -> DocumentService {
    DocumentService::new(pool().await, identity(known).await)
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn a_document_is_hidden_from_everyone_but_its_creator() {
    let (owner, stranger) = (user("owner"), user("stranger"));
    let documents = service(&[]).await;

    let created = documents.create(&owner, "Plan").await.expect("create");

    assert_eq!(created.role, Role::Owner);
    assert!(matches!(
        documents.get(stranger.id, created.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        documents.rename(stranger.id, created.id, "Mine").await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        documents.delete(stranger.id, created.id).await,
        Err(AppError::NotFound)
    ));
    let theirs = documents.list(stranger.id, None, 100).await.expect("list");
    assert!(theirs.is_empty());
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn an_invited_member_can_edit_but_not_delete_or_invite() {
    let (owner, member) = (user("owner"), user("member"));
    let documents = service(&[&member]).await;
    let id = documents.create(&owner, "Plan").await.expect("create").id;

    documents
        .invite(owner.id, id, &member.email)
        .await
        .expect("invite");

    let renamed = documents
        .rename(member.id, id, "Ours")
        .await
        .expect("rename");
    assert_eq!(renamed.title, "Ours");
    assert!(matches!(
        documents.delete(member.id, id).await,
        Err(AppError::Forbidden(_))
    ));
    assert!(matches!(
        documents.invite(member.id, id, &member.email).await,
        Err(AppError::Forbidden(_))
    ));
    assert!(matches!(
        documents.remove_member(member.id, id, owner.id).await,
        Err(AppError::Forbidden(_))
    ));
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn inviting_an_unknown_address_is_refused() {
    let owner = user("owner");
    let documents = service(&[]).await;
    let id = documents.create(&owner, "Plan").await.expect("create").id;

    let invited = documents.invite(owner.id, id, "nobody@example.test").await;

    assert!(matches!(invited, Err(AppError::Validation(_))));
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn a_removed_member_loses_access_and_is_told_at_once() {
    let (owner, member) = (user("owner"), user("member"));
    let documents = service(&[&member]).await;
    let id = documents.create(&owner, "Plan").await.expect("create").id;
    documents
        .invite(owner.id, id, &member.email)
        .await
        .expect("invite");
    let revoked = documents.watch(id, member.id);

    documents
        .remove_member(owner.id, id, member.id)
        .await
        .expect("remove");

    tokio::time::timeout(Duration::from_secs(1), revoked)
        .await
        .expect("the open socket is told");
    assert!(matches!(
        documents.get(member.id, id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn every_change_is_recorded_for_publishing() {
    let owner = user("owner");
    let documents = service(&[]).await;
    let id = documents.create(&owner, "Plan").await.expect("create").id;
    documents
        .rename(owner.id, id, "Later")
        .await
        .expect("rename");
    documents.delete(owner.id, id).await.expect("delete");

    let topics: Vec<String> = sqlx::query_scalar(
        "SELECT topic FROM outbox_messages WHERE aggregate_id = $1 ORDER BY occurred_at",
    )
    .bind(id.to_string())
    .fetch_all(&pool().await)
    .await
    .expect("outbox");

    assert_eq!(
        topics,
        ["document.created", "document.updated", "document.deleted"]
    );
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn listing_by_pages_returns_each_document_once() {
    let owner = user("owner");
    let documents = service(&[]).await;
    let mut created = Vec::new();
    for title in ["a", "b", "c", "d", "e"] {
        created.push(documents.create(&owner, title).await.expect("create").id);
    }

    let mut seen = Vec::new();
    let mut after = None;
    loop {
        let page = documents.list(owner.id, after, 2).await.expect("list");
        let Some(last) = page.last() else { break };
        after = Some((last.created_at, last.id));
        seen.extend(page.iter().map(|document| document.id));
    }

    created.reverse();
    assert_eq!(seen, created);
}

/// The updates a client sends while typing `parts` one after another.
fn typing(parts: &[&str]) -> Vec<Vec<u8>> {
    let doc = Doc::new();
    let text = doc.get_or_insert_text("body");
    parts
        .iter()
        .map(|part| {
            let mut transaction = doc.transact_mut();
            let end = text.len(&transaction);
            text.insert(&mut transaction, end, part);
            transaction.encode_update_v1()
        })
        .collect()
}

fn read(updates: &[Vec<u8>]) -> String {
    use yrs::updates::decoder::Decode;

    let doc = Doc::new();
    let text = doc.get_or_insert_text("body");
    for update in updates {
        doc.transact_mut()
            .apply_update(Update::decode_v1(update).expect("update"))
            .expect("apply");
    }
    let transaction = doc.transact();
    assert_ne!(transaction.state_vector(), StateVector::default());
    text.get_string(&transaction)
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn compacting_a_log_keeps_the_text() {
    let owner = user("owner");
    let pool = pool().await;
    let id = service(&[])
        .await
        .create(&owner, "Plan")
        .await
        .expect("create")
        .id;
    let log = DocumentLog::new(pool);
    for update in typing(&["one ", "two ", "three"]) {
        log.append(id, &update).await.expect("append");
    }

    log.compact(id).await.expect("compact");

    let stored = log.load(id).await.expect("load");
    assert_eq!(stored.len(), 1);
    assert_eq!(read(&stored), "one two three");
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn a_deleted_document_takes_no_more_updates() {
    let owner = user("owner");
    let documents = service(&[]).await;
    let id = documents.create(&owner, "Plan").await.expect("create").id;
    documents.delete(owner.id, id).await.expect("delete");

    let log = DocumentLog::new(pool().await);
    let appended = log.append(id, &typing(&["late"])[0]).await;

    assert!(appended.is_err());
}
