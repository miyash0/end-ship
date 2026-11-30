//! Gateway の DB（data-model 7 章）。読み書きの関数は同期で、`Db::call` の中で呼ぶ。

pub mod custom;
pub mod entries;
pub mod installed;
pub mod revisions;
mod schema;
pub mod servers;
pub mod tokens;

use std::path::Path;
use std::sync::{Arc, Mutex};

pub use entries::EntryRow;
pub use installed::InstalledRow;
pub use revisions::RevisionRow;
pub use rusqlite::Connection;
pub use servers::ServerRow;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("database task failed: {0}")]
    Join(String),
    #[error("database schema version {0} is newer than this Gateway")]
    TooNew(i64),
}

pub type DbResult<T> = Result<T, DbError>;

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: &Path) -> DbResult<Db> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(c)
    }

    pub fn open_memory() -> DbResult<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut c: Connection) -> DbResult<Db> {
        c.pragma_update(None, "foreign_keys", "ON")?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        schema::migrate(&mut c)?;
        Ok(Db {
            conn: Arc::new(Mutex::new(c)),
        })
    }

    /// 接続を借りて同期の処理を行う（ブロッキング用のスレッドで動かす）。
    pub async fn call<T, F>(&self, f: F) -> DbResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> DbResult<T> + Send + 'static,
    {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let mut c = conn.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut c)
        })
        .await
        .map_err(|e| DbError::Join(e.to_string()))?
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn ms_to_rfc3339(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
