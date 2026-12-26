//! Where the updates of rooms are kept. A room is one shared Yjs document that
//! holds both its LaTeX source and its drawing.

use bson::{oid::ObjectId, spec::BinarySubtype, Binary, Document};
use ed_collab::UpdateLog;
use ed_persistence_mongo::MongoDb;
use futures_util::TryStreamExt;
use mongodb::{Collection, IndexModel};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The name of the shared text with the LaTeX source.
pub const LATEX_TEXT: &str = "latex";

#[derive(Serialize, Deserialize)]
struct StoredUpdate {
    #[serde(rename = "_id")]
    id: ObjectId,
    room_id: String,
    data: Binary,
}

#[derive(Clone)]
pub struct RoomLog {
    updates: Collection<StoredUpdate>,
    rooms: Collection<Document>,
}

#[derive(Debug, thiserror::Error)]
pub enum LogError {
    #[error("mongo: {0}")]
    Mongo(#[from] mongodb::error::Error),
    #[error("stored updates are unreadable: {0}")]
    Unreadable(String),
}

impl RoomLog {
    pub fn new(database: &MongoDb) -> Self {
        Self {
            updates: database.database().collection("room_updates"),
            rooms: database.database().collection("rooms"),
        }
    }

    pub async fn create_indexes(&self) -> Result<(), LogError> {
        self.updates
            .create_index(
                IndexModel::builder()
                    .keys(bson::doc! { "room_id": 1 })
                    .build(),
            )
            .await?;
        Ok(())
    }

    async fn stored(&self, room: Uuid) -> Result<Vec<StoredUpdate>, LogError> {
        Ok(self
            .updates
            .find(bson::doc! { "room_id": room.to_string() })
            .sort(bson::doc! { "_id": 1 })
            .await?
            .try_collect()
            .await?)
    }

    async fn insert(&self, room: Uuid, data: Vec<u8>) -> Result<(), LogError> {
        let update = StoredUpdate {
            id: ObjectId::new(),
            room_id: room.to_string(),
            data: Binary {
                subtype: BinarySubtype::Generic,
                bytes: data,
            },
        };
        self.updates.insert_one(update).await?;
        Ok(())
    }

    /// The source committed before collaboration, as the first update. Two
    /// readers doing this at once store the same update, which changes nothing.
    async fn seed(&self, room: Uuid) -> Result<Option<Vec<u8>>, LogError> {
        let stored = self
            .rooms
            .find_one(bson::doc! { "_id": room.to_string() })
            .projection(bson::doc! { "latex_source": 1 })
            .await?;
        let Some(source) = stored
            .as_ref()
            .and_then(|room| room.get_str("latex_source").ok())
            .filter(|source| !source.is_empty())
        else {
            return Ok(None);
        };
        let update = ed_collab::seed_text(LATEX_TEXT, source);
        self.insert(room, update.clone()).await?;
        Ok(Some(update))
    }
}

impl UpdateLog for RoomLog {
    type Error = LogError;

    async fn load(&self, room: Uuid) -> Result<Vec<Vec<u8>>, LogError> {
        let stored = self.stored(room).await?;
        if stored.is_empty() {
            return Ok(self.seed(room).await?.into_iter().collect());
        }
        Ok(stored.into_iter().map(|update| update.data.bytes).collect())
    }

    async fn append(&self, room: Uuid, update: &[u8]) -> Result<(), LogError> {
        self.insert(room, update.to_vec()).await
    }

    async fn compact(&self, room: Uuid) -> Result<(), LogError> {
        let stored = self.stored(room).await?;
        if stored.len() < 2 {
            return Ok(());
        }
        let (ids, updates): (Vec<ObjectId>, Vec<Vec<u8>>) = stored
            .into_iter()
            .map(|update| (update.id, update.data.bytes))
            .unzip();
        let merged =
            ed_collab::merge(&updates).map_err(|error| LogError::Unreadable(error.to_string()))?;
        // Insert first: a failure in between leaves a harmless duplicate.
        self.insert(room, merged).await?;
        self.updates
            .delete_many(bson::doc! { "_id": { "$in": ids } })
            .await?;
        Ok(())
    }
}
