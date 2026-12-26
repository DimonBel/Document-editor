//! Where the updates of documents are kept: an append-only table that is merged
//! into one row now and then.

use ed_collab::UpdateLog;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct DocumentLog {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum LogError {
    #[error("postgres: {0}")]
    Postgres(#[from] sqlx::Error),
    #[error("stored updates are unreadable: {0}")]
    Unreadable(String),
    #[error("the document no longer exists")]
    Gone,
}

impl DocumentLog {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl UpdateLog for DocumentLog {
    type Error = LogError;

    async fn load(&self, id: Uuid) -> Result<Vec<Vec<u8>>, LogError> {
        Ok(sqlx::query_scalar(
            "SELECT data FROM document_updates WHERE document_id = $1 ORDER BY seq",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn append(&self, id: Uuid, update: &[u8]) -> Result<(), LogError> {
        let saved = sqlx::query(
            "INSERT INTO document_updates (document_id, data)
             SELECT id, $2 FROM documents WHERE id = $1 AND is_deleted = false",
        )
        .bind(id)
        .bind(update)
        .execute(&self.pool)
        .await?;
        if saved.rows_affected() != 1 {
            return Err(LogError::Gone);
        }
        Ok(())
    }

    async fn compact(&self, id: Uuid) -> Result<(), LogError> {
        let mut transaction = self.pool.begin().await?;
        let rows: Vec<(i64, Vec<u8>)> = sqlx::query_as(
            "SELECT seq, data FROM document_updates
             WHERE document_id = $1 ORDER BY seq FOR UPDATE",
        )
        .bind(id)
        .fetch_all(&mut *transaction)
        .await?;
        if rows.len() < 2 {
            return Ok(());
        }
        let (merged_rows, updates): (Vec<i64>, Vec<Vec<u8>>) = rows.into_iter().unzip();
        let merged =
            ed_collab::merge(&updates).map_err(|error| LogError::Unreadable(error.to_string()))?;
        // Only the rows that went into the merge: others may have appeared.
        sqlx::query("DELETE FROM document_updates WHERE seq = ANY($1)")
            .bind(merged_rows)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("INSERT INTO document_updates (document_id, data) VALUES ($1, $2)")
            .bind(id)
            .bind(merged)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }
}
