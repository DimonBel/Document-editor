//! A session over a real socket, with updates kept in memory.

use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    extract::{ws::WebSocketUpgrade, State},
    routing::get,
    Router,
};
use ed_collab::{Frame, Hub, UpdateLog, ACCESS_REMOVED, MAX_MESSAGE_BYTES};
use futures_util::{SinkExt, StreamExt};
use tokio::{net::TcpStream, sync::Notify, time::timeout};
use tokio_tungstenite::{tungstenite::Message, MaybeTlsStream, WebSocketStream};
use uuid::Uuid;
use yrs::{
    sync::{Message as SyncProtocol, SyncMessage},
    updates::{decoder::Decode, encoder::Encode},
    Doc, ReadTxn, StateVector, Text, Transact,
};

const DOCUMENT: Uuid = Uuid::from_u128(1);

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Vec<Vec<u8>>>>);

impl Memory {
    fn updates(&self) -> Vec<Vec<u8>> {
        self.0.lock().expect("log").clone()
    }
}

impl UpdateLog for Memory {
    type Error = Infallible;

    async fn load(&self, _id: Uuid) -> Result<Vec<Vec<u8>>, Infallible> {
        Ok(self.updates())
    }

    async fn append(&self, _id: Uuid, update: &[u8]) -> Result<(), Infallible> {
        self.0.lock().expect("log").push(update.to_vec());
        Ok(())
    }

    async fn compact(&self, _id: Uuid) -> Result<(), Infallible> {
        Ok(())
    }
}

#[derive(Clone, Default)]
struct App {
    log: Memory,
    hub: Hub<Frame>,
    revoke: Arc<Notify>,
}

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn start(app: App) -> String {
    let router = Router::new()
        .route(
            "/",
            get(|State(app): State<App>, ws: WebSocketUpgrade| async move {
                ws.max_message_size(MAX_MESSAGE_BYTES)
                    .on_upgrade(move |socket| async move {
                        let revoked = app.revoke.notified();
                        ed_collab::serve(socket, &app.log, &app.hub, DOCUMENT, revoked).await;
                    })
            }),
        )
        .with_state(app);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("ws://{address}/")
}

/// Connects and reads the server's first message, its request for changes.
async fn connect(url: &str) -> Client {
    let (mut client, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("connect");
    assert!(matches!(
        next_sync(&mut client).await,
        SyncProtocol::Sync(SyncMessage::SyncStep1(_))
    ));
    client
}

async fn next(client: &mut Client) -> Message {
    timeout(Duration::from_secs(5), client.next())
        .await
        .expect("a message in time")
        .expect("an open socket")
        .expect("a readable message")
}

async fn next_sync(client: &mut Client) -> SyncProtocol {
    match next(client).await {
        Message::Binary(bytes) => SyncProtocol::decode_v1(&bytes).expect("sync message"),
        other => panic!("unexpected {other:?}"),
    }
}

async fn close_code(client: &mut Client) -> u16 {
    loop {
        if let Message::Close(frame) = next(client).await {
            return frame.expect("close frame").code.into();
        }
    }
}

fn typed(content: &str) -> Vec<u8> {
    let doc = Doc::with_client_id(10);
    let text = doc.get_or_insert_text("t");
    text.insert(&mut doc.transact_mut(), 0, content);
    let txn = doc.transact();
    txn.encode_state_as_update_v1(&StateVector::default())
}

async fn send(client: &mut Client, message: SyncProtocol) {
    client
        .send(Message::Binary(message.encode_v1()))
        .await
        .expect("send");
}

#[tokio::test]
async fn update_is_stored_and_passed_to_the_others() {
    let app = App::default();
    let url = start(app.clone()).await;
    let mut first = connect(&url).await;
    let mut second = connect(&url).await;
    // The second member's arrival makes the others report who is here.
    assert_eq!(next_sync(&mut first).await, SyncProtocol::AwarenessQuery);
    let update = typed("hello");

    send(
        &mut first,
        SyncProtocol::Sync(SyncMessage::Update(update.clone())),
    )
    .await;

    assert_eq!(
        next_sync(&mut second).await,
        SyncProtocol::Sync(SyncMessage::Update(update.clone()))
    );
    // The sender is told once the change is stored.
    assert_eq!(
        next_sync(&mut first).await,
        SyncProtocol::Custom(100, Vec::new())
    );
    assert_eq!(app.log.updates(), vec![update]);
}

#[tokio::test]
async fn too_large_a_change_is_refused_and_not_stored() {
    let app = App::default();
    let url = start(app.clone()).await;
    let mut client = connect(&url).await;

    let update = typed(&"x".repeat(5 * 1024 * 1024));
    send(&mut client, SyncProtocol::Sync(SyncMessage::Update(update))).await;

    assert_eq!(close_code(&mut client).await, 4413);
    assert!(app.log.updates().is_empty());
}

#[tokio::test]
async fn losing_access_closes_the_socket() {
    let app = App::default();
    let url = start(app.clone()).await;
    let mut client = connect(&url).await;

    app.revoke.notify_waiters();

    assert_eq!(close_code(&mut client).await, ACCESS_REMOVED);
}
