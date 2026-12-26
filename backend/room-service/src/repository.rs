//! The MongoDB queries of the room service. Rules live in the service layer.

use chrono::Utc;
use ed_persistence_mongo::{MongoDb, MongoRepo};
use futures_util::TryStreamExt;
use mongodb::{error::Result, Collection, IndexModel};
use uuid::Uuid;

use crate::room::{visible_to, LatexCommit, Member, RoomDoc};

#[derive(Clone)]
pub struct RoomRepository {
    rooms: MongoRepo<RoomDoc>,
}

impl RoomRepository {
    pub fn new(database: MongoDb) -> Self {
        Self {
            rooms: MongoRepo::new(database),
        }
    }

    fn collection(&self) -> Collection<RoomDoc> {
        self.rooms.collection()
    }

    pub async fn create_indexes(&self) -> Result<()> {
        self.collection()
            .create_index(
                IndexModel::builder()
                    .keys(bson::doc! { "members.user_id": 1 })
                    .build(),
            )
            .await?;
        Ok(())
    }

    pub async fn ping(&self) -> Result<()> {
        self.rooms
            .db
            .database()
            .run_command(bson::doc! { "ping": 1 })
            .await?;
        Ok(())
    }

    /// The room, if it exists and `user` belongs to it.
    pub async fn find_visible(&self, room: Uuid, user: Uuid) -> Result<Option<RoomDoc>> {
        self.collection().find_one(visible_to(room, user)).await
    }

    /// The user's newest rooms, without their content and history.
    pub async fn list_for(&self, user: Uuid, limit: i64) -> Result<Vec<RoomDoc>> {
        self.collection()
            .find(bson::doc! {
                "members.user_id": user.to_string(),
                "audit.is_deleted": { "$ne": true },
            })
            .projection(bson::doc! { "commits": 0, "latex_source": 0 })
            .sort(bson::doc! { "audit.created_at": -1 })
            .limit(limit)
            .await?
            .try_collect()
            .await
    }

    pub async fn count_owned(&self, user: Uuid) -> Result<u64> {
        self.collection()
            .count_documents(bson::doc! {
                "members": { "$elemMatch": { "user_id": user.to_string(), "role": "owner" } },
                "audit.is_deleted": { "$ne": true },
            })
            .await
    }

    pub async fn insert(&self, room: &RoomDoc) -> Result<()> {
        self.collection().insert_one(room).await?;
        Ok(())
    }

    /// Appends `commit`, keeping the newest `keep`. A repeated id changes nothing.
    pub async fn push_commit(
        &self,
        room: Uuid,
        user: Uuid,
        commit: &LatexCommit,
        keep: i32,
    ) -> Result<()> {
        let mut filter = visible_to(room, user);
        filter.insert("commits.id", bson::doc! { "$ne": &commit.id });
        self.collection()
            .update_one(
                filter,
                bson::doc! {
                    "$set": { "latex_source": &commit.latex_content },
                    "$push": { "commits": { "$each": [bson::to_bson(commit)?], "$slice": -keep } },
                    "$inc": { "snapshot_seq": 1_i64 },
                },
            )
            .await?;
        Ok(())
    }

    pub async fn rename(&self, room: Uuid, user: Uuid, name: &str) -> Result<()> {
        let now = bson::to_bson(&Utc::now())?;
        self.collection()
            .update_one(
                visible_to(room, user),
                bson::doc! { "$set": { "name": name, "audit.updated_at": now } },
            )
            .await?;
        Ok(())
    }

    pub async fn soft_delete(&self, room: Uuid, user: Uuid) -> Result<()> {
        let now = bson::to_bson(&Utc::now())?;
        self.collection()
            .update_one(
                visible_to(room, user),
                bson::doc! { "$set": {
                    "audit.is_deleted": true,
                    "audit.deleted_at": now.clone(),
                    "audit.updated_at": now,
                } },
            )
            .await?;
        Ok(())
    }

    /// Adds `member` unless that account is already in the room.
    pub async fn add_member(&self, room: Uuid, owner: Uuid, member: &Member) -> Result<()> {
        let mut filter = visible_to(room, owner);
        filter.insert(
            "$nor",
            vec![bson::doc! { "members.user_id": &member.user_id }],
        );
        self.collection()
            .update_one(
                filter,
                bson::doc! { "$push": { "members": bson::to_bson(member)? } },
            )
            .await?;
        Ok(())
    }

    /// Removes an invited member; the owner cannot be removed.
    pub async fn remove_member(&self, room: Uuid, user: Uuid, member: Uuid) -> Result<bool> {
        let removed = self
            .collection()
            .update_one(
                visible_to(room, user),
                bson::doc! { "$pull": { "members": { "user_id": member.to_string(), "role": "member" } } },
            )
            .await?;
        Ok(removed.modified_count == 1)
    }
}
