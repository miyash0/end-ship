//! プロファイルの DB（data-model 9.1）
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use es_core::{ItemId, Target};
pub use rusqlite::Connection;
use rusqlite::{OptionalExtension, params};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("database task failed: {0}")]
    Join(String),
    #[error("database schema version {0} is newer than this End Ship")]
    TooNew(i64),
}

pub type DbResult<T> = Result<T, DbError>;

const V1: &str = r#"
CREATE TABLE profiles (
  key TEXT PRIMARY KEY,
  base_url TEXT NOT NULL,
  gateway_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  target_json TEXT NOT NULL,
  server_address TEXT,
  instance_id TEXT NOT NULL UNIQUE,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE optional_choices (
  profile_key TEXT NOT NULL REFERENCES profiles(key) ON DELETE CASCADE,
  item_id TEXT NOT NULL,
  enabled INTEGER NOT NULL,
  PRIMARY KEY (profile_key, item_id)
);
CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
"#;

const MIGRATIONS: &[&str] = &[V1];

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
        let current: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if current > MIGRATIONS.len() as i64 {
            return Err(DbError::TooNew(current));
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let tx = c.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(Db {
            conn: Arc::new(Mutex::new(c)),
        })
    }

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRow {
    /// ランダムな UUID
    pub key: String,
    pub base_url: String,
    pub gateway_id: String,
    pub display_name: String,
    pub target: Target,
    pub server_address: Option<String>,
    pub instance_id: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub mod profiles {
    use super::*;

    const COLS: &str = "key, base_url, gateway_id, display_name, target_json, server_address, instance_id, created_at, updated_at";

    fn read(r: &rusqlite::Row) -> rusqlite::Result<(ProfileRow, String)> {
        let target_json: String = r.get(4)?;
        let placeholder = Target {
            mc_version: String::new(),
            loader: es_core::Loader::Fabric,
            loader_version: String::new(),
        };
        Ok((
            ProfileRow {
                key: r.get(0)?,
                base_url: r.get(1)?,
                gateway_id: r.get(2)?,
                display_name: r.get(3)?,
                target: placeholder,
                server_address: r.get(5)?,
                instance_id: r.get(6)?,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            },
            target_json,
        ))
    }

    fn finish(t: (ProfileRow, String)) -> DbResult<ProfileRow> {
        let (mut p, j) = t;
        p.target = serde_json::from_str(&j)?;
        Ok(p)
    }

    pub fn insert(c: &Connection, p: &ProfileRow) -> DbResult<()> {
        c.execute(
            &format!("INSERT INTO profiles ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
            params![
                p.key,
                p.base_url,
                p.gateway_id,
                p.display_name,
                serde_json::to_string(&p.target)?,
                p.server_address,
                p.instance_id,
                p.created_at,
                p.updated_at
            ],
        )?;
        Ok(())
    }

    pub fn get(c: &Connection, key: &str) -> DbResult<Option<ProfileRow>> {
        c.query_row(
            &format!("SELECT {COLS} FROM profiles WHERE key = ?1"),
            [key],
            read,
        )
        .optional()?
        .map(finish)
        .transpose()
    }

    pub fn list(c: &Connection) -> DbResult<Vec<ProfileRow>> {
        let mut st = c.prepare(&format!(
            "SELECT {COLS} FROM profiles ORDER BY created_at, key"
        ))?;
        let rows: Vec<_> = st.query_map([], read)?.collect::<Result<_, _>>()?;
        rows.into_iter().map(finish).collect()
    }

    pub fn update(c: &Connection, p: &ProfileRow) -> DbResult<()> {
        c.execute(
            "UPDATE profiles SET base_url = ?2, display_name = ?3, target_json = ?4, server_address = ?5, updated_at = ?6 WHERE key = ?1",
            params![p.key, p.base_url, p.display_name, serde_json::to_string(&p.target)?, p.server_address, now_ms()],
        )?;
        Ok(())
    }

    pub fn delete(c: &Connection, key: &str) -> DbResult<()> {
        c.execute("DELETE FROM profiles WHERE key = ?1", [key])?;
        Ok(())
    }
}

pub mod choices {
    use super::*;

    pub fn list(c: &Connection, key: &str) -> DbResult<BTreeMap<ItemId, bool>> {
        let mut st =
            c.prepare("SELECT item_id, enabled FROM optional_choices WHERE profile_key = ?1")?;
        let rows = st.query_map([key], |r| Ok((ItemId(r.get(0)?), r.get::<_, bool>(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set(c: &Connection, key: &str, item: &ItemId, enabled: bool) -> DbResult<()> {
        c.execute(
            "INSERT INTO optional_choices (profile_key, item_id, enabled) VALUES (?1, ?2, ?3)
             ON CONFLICT (profile_key, item_id) DO UPDATE SET enabled = excluded.enabled",
            params![key, item.as_str(), enabled],
        )?;
        Ok(())
    }
}

pub mod settings {
    use super::*;

    pub fn get(c: &Connection, key: &str) -> DbResult<Option<String>> {
        Ok(
            c.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?,
        )
    }

    pub fn set(c: &Connection, key: &str, value: &str) -> DbResult<()> {
        c.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
