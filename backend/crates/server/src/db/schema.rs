use rusqlite::Connection;

use super::{DbError, DbResult};

const V1: &str = r#"
CREATE TABLE servers (
  gateway_id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  dir TEXT NOT NULL UNIQUE,
  mc_version TEXT NOT NULL,
  loader TEXT NOT NULL,
  loader_version TEXT NOT NULL,
  server_address TEXT,
  enabled INTEGER NOT NULL DEFAULT 1,
  disabled_message TEXT,
  disabled_at INTEGER,
  next_revision INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL
);
CREATE TABLE tokens (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  gateway_id TEXT NOT NULL REFERENCES servers(gateway_id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  hash TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER,
  revoked_at INTEGER
);
CREATE TABLE custom_files (
  sha512 TEXT PRIMARY KEY,
  sha1 TEXT NOT NULL,
  size INTEGER NOT NULL,
  original_name TEXT NOT NULL,
  jar_meta_json TEXT,
  stored_path TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE entries (
  id TEXT PRIMARY KEY,
  gateway_id TEXT NOT NULL REFERENCES servers(gateway_id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  source TEXT NOT NULL,
  project_id TEXT,
  pinned_version TEXT,
  current_sha512 TEXT REFERENCES custom_files(sha512),
  folder_path TEXT,
  requirement TEXT NOT NULL,
  env_override_json TEXT,
  policy TEXT,
  tags_json TEXT NOT NULL DEFAULT '[]',
  comment TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE revisions (
  gateway_id TEXT NOT NULL REFERENCES servers(gateway_id) ON DELETE CASCADE,
  revision INTEGER NOT NULL,
  lock_json TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('written', 'published')),
  note TEXT,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (gateway_id, revision)
);
CREATE TABLE revision_files (
  gateway_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  sha512 TEXT NOT NULL REFERENCES custom_files(sha512),
  PRIMARY KEY (gateway_id, revision, sha512),
  FOREIGN KEY (gateway_id, revision) REFERENCES revisions(gateway_id, revision) ON DELETE CASCADE
);
CREATE TABLE installed_files (
  gateway_id TEXT NOT NULL REFERENCES servers(gateway_id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  item_id TEXT NOT NULL,
  sha512 TEXT NOT NULL,
  revision INTEGER NOT NULL,
  PRIMARY KEY (gateway_id, path)
);
CREATE TABLE ignored_files (
  gateway_id TEXT NOT NULL REFERENCES servers(gateway_id) ON DELETE CASCADE,
  sha512 TEXT NOT NULL,
  PRIMARY KEY (gateway_id, sha512)
);
"#;

const MIGRATIONS: &[&str] = &[V1];

pub fn migrate(c: &mut Connection) -> DbResult<()> {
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
    Ok(())
}
