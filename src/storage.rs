use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid content type: {0}")]
    InvalidContentType(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContentType {
    Text,
    ImagePng,
    ImageJpeg,
}

impl ContentType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentType::Text => "text",
            ContentType::ImagePng => "image/png",
            ContentType::ImageJpeg => "image/jpeg",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, StorageError> {
        match s {
            "text" => Ok(ContentType::Text),
            "image/png" => Ok(ContentType::ImagePng),
            "image/jpeg" => Ok(ContentType::ImageJpeg),
            _ => Err(StorageError::InvalidContentType(s.to_string())),
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            ContentType::Text => "[TXT]",
            ContentType::ImagePng | ContentType::ImageJpeg => "[IMG]",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipItem {
    pub id: i64,
    pub content_type: ContentType,
    pub text_content: Option<String>,
    pub blob_data: Option<Vec<u8>>,
    pub hash: String,
    pub is_pinned: bool,
    pub created_at: i64,
}

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let storage = Self { conn };
        storage.init_schema()?;
        Ok(storage)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        let storage = Self { conn };
        storage.init_schema()?;
        Ok(storage)
    }

    fn init_schema(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS clips (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                content_type TEXT NOT NULL,
                text_content TEXT,
                blob_data BLOB,
                hash TEXT NOT NULL,
                is_pinned INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_clips_created_at ON clips(created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_clips_pinned ON clips(is_pinned DESC, created_at DESC);",
        )?;
        Ok(())
    }

    fn now_ts() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    pub fn insert_item(
        &self,
        content_type: ContentType,
        text_content: Option<&str>,
        blob_data: Option<&[u8]>,
        max_items: usize,
    ) -> Result<i64, StorageError> {
        let mut hasher = blake3::Hasher::new();
        hasher.update(content_type.as_str().as_bytes());
        if let Some(t) = text_content {
            hasher.update(t.as_bytes());
        }
        if let Some(b) = blob_data {
            hasher.update(b);
        }
        let hash = hasher.finalize().to_hex().to_string();
        let now = Self::now_ts();

        // Deduplication: if the most recent item has the same hash, update its timestamp
        let latest: Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT id, hash FROM clips ORDER BY created_at DESC, id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        if let Some((latest_id, latest_hash)) = latest {
            if latest_hash == hash {
                self.conn.execute(
                    "UPDATE clips SET created_at = ?1 WHERE id = ?2",
                    params![now, latest_id],
                )?;
                return Ok(latest_id);
            }
        }

        self.conn.execute(
            "INSERT INTO clips (content_type, text_content, blob_data, hash, is_pinned, created_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![
                content_type.as_str(),
                text_content,
                blob_data,
                hash,
                now
            ],
        )?;
        let id = self.conn.last_insert_rowid();

        self.prune_unpinned(max_items)?;
        Ok(id)
    }

    fn prune_unpinned(&self, max_items: usize) -> Result<(), StorageError> {
        self.conn.execute(
            "DELETE FROM clips WHERE is_pinned = 0 AND id NOT IN (
                SELECT id FROM clips WHERE is_pinned = 0 ORDER BY created_at DESC, id DESC LIMIT ?1
            )",
            params![max_items as i64],
        )?;
        Ok(())
    }

    pub fn list_items(&self, limit: usize) -> Result<Vec<ClipItem>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, content_type, text_content, blob_data, hash, is_pinned, created_at
             FROM clips
             ORDER BY is_pinned DESC, created_at DESC, id DESC
             LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            let ct_str: String = row.get(1)?;
            let is_pinned_int: i64 = row.get(5)?;
            Ok((
                row.get::<_, i64>(0)?,
                ct_str,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<Vec<u8>>>(3)?,
                row.get::<_, String>(4)?,
                is_pinned_int != 0,
                row.get::<_, i64>(6)?,
            ))
        })?;

        let mut items = Vec::new();
        for row in rows {
            let (id, ct_str, text_content, blob_data, hash, is_pinned, created_at) = row?;
            let content_type = ContentType::from_str(&ct_str)?;
            items.push(ClipItem {
                id,
                content_type,
                text_content,
                blob_data,
                hash,
                is_pinned,
                created_at,
            });
        }
        Ok(items)
    }

    pub fn get_item(&self, id: i64) -> Result<Option<ClipItem>, StorageError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, content_type, text_content, blob_data, hash, is_pinned, created_at
                 FROM clips WHERE id = ?1",
                params![id],
                |row| {
                    let ct_str: String = row.get(1)?;
                    let is_pinned_int: i64 = row.get(5)?;
                    Ok((
                        row.get::<_, i64>(0)?,
                        ct_str,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<Vec<u8>>>(3)?,
                        row.get::<_, String>(4)?,
                        is_pinned_int != 0,
                        row.get::<_, i64>(6)?,
                    ))
                },
            )
            .optional()?;

        match row {
            Some((id, ct_str, text_content, blob_data, hash, is_pinned, created_at)) => {
                Ok(Some(ClipItem {
                    id,
                    content_type: ContentType::from_str(&ct_str)?,
                    text_content,
                    blob_data,
                    hash,
                    is_pinned,
                    created_at,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool, StorageError> {
        self.conn.execute(
            "UPDATE clips SET is_pinned = CASE WHEN is_pinned = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            params![id],
        )?;
        let pinned: Option<i64> = self
            .conn
            .query_row(
                "SELECT is_pinned FROM clips WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(pinned.unwrap_or(0) != 0)
    }

    pub fn delete_item(&self, id: i64) -> Result<(), StorageError> {
        self.conn
            .execute("DELETE FROM clips WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_unpinned(&self) -> Result<(), StorageError> {
        self.conn
            .execute("DELETE FROM clips WHERE is_pinned = 0", [])?;
        Ok(())
    }

    pub fn update_text(&self, id: i64, new_text: &str) -> Result<(), StorageError> {
        let mut hasher = blake3::Hasher::new();
        hasher.update(ContentType::Text.as_str().as_bytes());
        hasher.update(new_text.as_bytes());
        let hash = hasher.finalize().to_hex().to_string();
        let now = Self::now_ts();

        self.conn.execute(
            "UPDATE clips SET text_content = ?1, hash = ?2, created_at = ?3 WHERE id = ?4",
            params![new_text, hash, now, id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_dedup() {
        let storage = Storage::open_in_memory().unwrap();
        let id1 = storage
            .insert_item(ContentType::Text, Some("hello"), None, 500)
            .unwrap();
        let id2 = storage
            .insert_item(ContentType::Text, Some("hello"), None, 500)
            .unwrap();
        assert_eq!(id1, id2);

        let items = storage.list_items(10).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text_content.as_deref(), Some("hello"));
    }

    #[test]
    fn test_pin_and_prune() {
        let storage = Storage::open_in_memory().unwrap();
        let id1 = storage
            .insert_item(ContentType::Text, Some("pinned"), None, 2)
            .unwrap();
        assert!(storage.toggle_pin(id1).unwrap());

        storage
            .insert_item(ContentType::Text, Some("one"), None, 2)
            .unwrap();
        storage
            .insert_item(ContentType::Text, Some("two"), None, 2)
            .unwrap();
        storage
            .insert_item(ContentType::Text, Some("three"), None, 2)
            .unwrap();

        let items = storage.list_items(10).unwrap();
        // 1 pinned + 2 unpinned = 3 items
        assert_eq!(items.len(), 3);
        assert!(items[0].is_pinned);
        assert_eq!(items[0].text_content.as_deref(), Some("pinned"));
    }

    #[test]
    fn test_delete() {
        let storage = Storage::open_in_memory().unwrap();
        let id = storage
            .insert_item(ContentType::Text, Some("to_delete"), None, 500)
            .unwrap();
        storage.delete_item(id).unwrap();
        assert!(storage.list_items(10).unwrap().is_empty());
    }
}
