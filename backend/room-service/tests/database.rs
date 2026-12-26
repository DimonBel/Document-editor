//! The rules and queries of rooms against a real MongoDB.
//!
//! Needs `MONGO_URL`: `cargo test -p room-service -- --ignored`. Every test
//! makes its own users and rooms, so they share one database safely.

use std::{collections::HashMap, time::Duration};

use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use ed_auth::{IdentityClient, User};
use ed_collab::UpdateLog;
use ed_errors::AppError;
use ed_persistence_mongo::MongoDb;
use room_service::{
    log::{RoomLog, LATEX_TEXT},
    repository::RoomRepository,
    room::Role,
    service::{NewCommit, RoomService},
};
use uuid::Uuid;
use yrs::{updates::decoder::Decode, Doc, GetString, Text, Transact, Update};

async fn database() -> MongoDb {
    let url = std::env::var("MONGO_URL").expect("MONGO_URL names a test server");
    MongoDb::connect(&url, "ed_test").await.expect("connect")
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

async fn service(known: &[&User]) -> RoomService {
    RoomService::new(RoomRepository::new(database().await), identity(known).await)
}

async fn create(rooms: &RoomService, owner: &User) -> Uuid {
    let room = rooms.create(owner, "Board".into()).await.expect("create");
    room.id.parse().expect("room id")
}

fn commit(id: &str, latex: &str) -> NewCommit {
    NewCommit {
        id: id.into(),
        timestamp: 0,
        latex_content: latex.into(),
        annotation_count: 0,
    }
}

#[tokio::test]
#[ignore = "needs MongoDB"]
async fn a_room_is_hidden_from_everyone_but_its_creator() {
    let (owner, stranger) = (user("owner"), user("stranger"));
    let rooms = service(&[]).await;

    let id = create(&rooms, &owner).await;

    assert!(matches!(
        rooms.get(stranger.id, id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        rooms.commit(&stranger, id, commit("1", "x")).await,
        Err(AppError::NotFound)
    ));
    assert!(rooms.list(stranger.id).await.expect("list").is_empty());
}

#[tokio::test]
#[ignore = "needs MongoDB"]
async fn an_invited_member_can_edit_but_not_delete_and_can_be_removed() {
    let (owner, member) = (user("owner"), user("member"));
    let rooms = service(&[&member]).await;
    let id = create(&rooms, &owner).await;

    rooms
        .invite(owner.id, id, &member.email)
        .await
        .expect("invite");

    let (renamed, role) = rooms.rename(member.id, id, "Ours").await.expect("rename");
    assert_eq!((renamed.name.as_str(), role), ("Ours", Role::Member));
    assert!(matches!(
        rooms.delete(member.id, id).await,
        Err(AppError::Forbidden(_))
    ));

    let revoked = rooms.watch(id, member.id);
    rooms
        .remove_member(owner.id, id, member.id)
        .await
        .expect("remove");
    tokio::time::timeout(Duration::from_secs(1), revoked)
        .await
        .expect("the open socket is told");
    assert!(matches!(
        rooms.get(member.id, id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
#[ignore = "needs MongoDB"]
async fn a_deleted_room_is_gone() {
    let owner = user("owner");
    let rooms = service(&[]).await;
    let id = create(&rooms, &owner).await;

    rooms.delete(owner.id, id).await.expect("delete");

    assert!(matches!(
        rooms.get(owner.id, id).await,
        Err(AppError::NotFound)
    ));
    assert!(rooms.list(owner.id).await.expect("list").is_empty());
}

#[tokio::test]
#[ignore = "needs MongoDB"]
async fn versions_name_their_author_and_only_the_newest_are_kept() {
    let owner = user("owner");
    let rooms = service(&[]).await;
    let id = create(&rooms, &owner).await;

    for number in 0..52 {
        rooms
            .commit(&owner, id, commit(&number.to_string(), "text"))
            .await
            .expect("commit");
    }
    // The same version sent again, as after a lost response.
    let (room, _) = rooms
        .commit(&owner, id, commit("51", "text"))
        .await
        .expect("repeat");

    assert_eq!(room.commits.len(), 50);
    assert_eq!(room.commits[0].id, "2");
    assert!(room.commits.iter().all(|kept| kept.author == owner.email));
}

fn latex(updates: &[Vec<u8>]) -> String {
    let doc = Doc::new();
    let text = doc.get_or_insert_text(LATEX_TEXT);
    for update in updates {
        doc.transact_mut()
            .apply_update(Update::decode_v1(update).expect("update"))
            .expect("apply");
    }
    let transaction = doc.transact();
    text.get_string(&transaction)
}

#[tokio::test]
#[ignore = "needs MongoDB"]
async fn source_saved_before_collaboration_seeds_the_room_once() {
    let owner = user("owner");
    let rooms = service(&[]).await;
    let id = create(&rooms, &owner).await;
    rooms
        .commit(&owner, id, commit("1", "old source"))
        .await
        .expect("commit");
    let log = RoomLog::new(&database().await);

    let first = log.load(id).await.expect("load");
    let second = log.load(id).await.expect("load again");

    assert_eq!(latex(&first), "old source");
    assert_eq!(latex(&second), "old source");
}

#[tokio::test]
#[ignore = "needs MongoDB"]
async fn compacting_a_log_keeps_the_text() {
    let room = Uuid::new_v4();
    let log = RoomLog::new(&database().await);
    let doc = Doc::new();
    let text = doc.get_or_insert_text(LATEX_TEXT);
    for part in ["one ", "two ", "three"] {
        let update = {
            let mut transaction = doc.transact_mut();
            let end = text.len(&transaction);
            text.insert(&mut transaction, end, part);
            transaction.encode_update_v1()
        };
        log.append(room, &update).await.expect("append");
    }

    log.compact(room).await.expect("compact");

    let stored = log.load(room).await.expect("load");
    assert_eq!(stored.len(), 1);
    assert_eq!(latex(&stored), "one two three");
}
