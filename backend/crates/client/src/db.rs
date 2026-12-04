//! プロファイルの DB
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

/// 表示名を 2 層にする（利用者が付けた名前と、Gateway が付けた名前）
const V2: &str = r#"
ALTER TABLE profiles RENAME COLUMN display_name TO server_name;
ALTER TABLE profiles ADD COLUMN custom_name TEXT;
"#;

/// 任意 MOD の選択に「無効（ファイルを残す）」を足す
const V3: &str = r#"
ALTER TABLE optional_choices ADD COLUMN keep INTEGER NOT NULL DEFAULT 0;
"#;

/// Java の引数（Gateway の推奨と、利用者の上書き）
const V4: &str = r#"
ALTER TABLE profiles ADD COLUMN jvm_args_recommended TEXT;
ALTER TABLE profiles ADD COLUMN jvm_args_override TEXT;
"#;

const MIGRATIONS: &[&str] = &[V1, V2, V3, V4];

/// 任意 MOD の選択
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// 有効（`managed/` に置いて `mods/` にリンクする）
    On,
    /// 無効（ファイルは `managed/` に残し、リンクしない）
    Kept,
    /// 入れていない
    Off,
}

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
    /// 利用者が付けた名前（無ければ `server_name` を表示する）
    pub custom_name: Option<String>,
    /// Gateway が付けた名前。状態の確認と同期のたびに更新する
    pub server_name: String,
    pub target: Target,
    pub server_address: Option<String>,
    pub instance_id: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// 直近に取得した Gateway の推奨（無ければ `None`）
    pub jvm_args_recommended: Option<String>,
    /// 利用者が書いた全体の文字列。`None` は未設定、`Some("")` は引数を何も渡さない
    pub jvm_args_override: Option<String>,
}

impl ProfileRow {
    /// インスタンスに書く Java の引数
    pub fn effective_jvm_args(&self) -> &str {
        self.jvm_args_override
            .as_deref()
            .or(self.jvm_args_recommended.as_deref())
            .unwrap_or("")
    }

    /// 表示する名前（利用者が付けた名前を優先する）
    pub fn name(&self) -> &str {
        self.custom_name.as_deref().unwrap_or(&self.server_name)
    }
}

pub mod profiles {
    use super::*;

    const COLS: &str = "key, base_url, gateway_id, server_name, target_json, server_address, instance_id, created_at, updated_at, custom_name, jvm_args_recommended, jvm_args_override";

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
                custom_name: r.get(9)?,
                server_name: r.get(3)?,
                target: placeholder,
                server_address: r.get(5)?,
                instance_id: r.get(6)?,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
                jvm_args_recommended: r.get(10)?,
                jvm_args_override: r.get(11)?,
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
            &format!(
                "INSERT INTO profiles ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
            ),
            params![
                p.key,
                p.base_url,
                p.gateway_id,
                p.server_name,
                serde_json::to_string(&p.target)?,
                p.server_address,
                p.instance_id,
                p.created_at,
                p.updated_at,
                p.custom_name,
                p.jvm_args_recommended,
                p.jvm_args_override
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
            "UPDATE profiles SET base_url = ?2, server_name = ?3, target_json = ?4, server_address = ?5, updated_at = ?6, custom_name = ?7 WHERE key = ?1",
            params![p.key, p.base_url, p.server_name, serde_json::to_string(&p.target)?, p.server_address, now_ms(), p.custom_name],
        )?;
        Ok(())
    }

    pub fn update_target(c: &Connection, key: &str, target: &Target) -> DbResult<()> {
        c.execute(
            "UPDATE profiles SET target_json = ?2, updated_at = ?3 WHERE key = ?1",
            params![key, serde_json::to_string(target)?, now_ms()],
        )?;
        Ok(())
    }

    pub fn update_name_and_address(
        c: &Connection,
        key: &str,
        server_name: &str,
        server_address: Option<&str>,
    ) -> DbResult<()> {
        c.execute(
            "UPDATE profiles SET server_name = ?2, server_address = ?3, updated_at = ?4 WHERE key = ?1",
            params![key, server_name, server_address, now_ms()],
        )?;
        Ok(())
    }

    pub fn set_jvm_args_recommended(
        c: &Connection,
        key: &str,
        value: Option<&str>,
    ) -> DbResult<()> {
        c.execute(
            "UPDATE profiles SET jvm_args_recommended = ?2 WHERE key = ?1",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn set_jvm_args_override(c: &Connection, key: &str, value: Option<&str>) -> DbResult<()> {
        c.execute(
            "UPDATE profiles SET jvm_args_override = ?2 WHERE key = ?1",
            params![key, value],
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

    pub fn list(c: &Connection, key: &str) -> DbResult<BTreeMap<ItemId, Choice>> {
        let mut st = c.prepare(
            "SELECT item_id, enabled, keep FROM optional_choices WHERE profile_key = ?1",
        )?;
        let rows = st.query_map([key], |r| {
            let choice = match (r.get::<_, bool>(1)?, r.get::<_, bool>(2)?) {
                (true, _) => Choice::On,
                (false, true) => Choice::Kept,
                (false, false) => Choice::Off,
            };
            Ok((ItemId(r.get(0)?), choice))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set(c: &Connection, key: &str, item: &ItemId, choice: Choice) -> DbResult<()> {
        let (enabled, keep) = match choice {
            Choice::On => (true, false),
            Choice::Kept => (false, true),
            Choice::Off => (false, false),
        };
        c.execute(
            "INSERT INTO optional_choices (profile_key, item_id, enabled, keep) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (profile_key, item_id) DO UPDATE SET enabled = excluded.enabled, keep = excluded.keep",
            params![key, item.as_str(), enabled, keep],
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

    /// DB を開かずに 1 つの設定を読む。
    /// DB が無い・読めないときは None
    pub fn read(path: &Path, key: &str) -> Option<String> {
        if !path.exists() {
            return None;
        }
        let c =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        get(&c, key).ok().flatten()
    }

    pub fn set(c: &Connection, key: &str, value: &str) -> DbResult<()> {
        c.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
