use es_core::Lockfile;
use rusqlite::{Connection, OptionalExtension, params};

use super::DbResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionRow {
    pub revision: u64,
    pub lock: Lockfile,
    /// "written" / "published"
    pub state: String,
    pub note: Option<String>,
    pub created_at: i64,
}

const COLS: &str = "revision, lock_json, state, note, created_at";

fn read(r: &rusqlite::Row) -> rusqlite::Result<(u64, String, String, Option<String>, i64)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
}

fn to_row(t: (u64, String, String, Option<String>, i64)) -> DbResult<RevisionRow> {
    Ok(RevisionRow {
        revision: t.0,
        lock: serde_json::from_str(&t.1)?,
        state: t.2,
        note: t.3,
        created_at: t.4,
    })
}

/// 次の番号でリビジョンを保存する。`lock.revision` はその番号に書き換えて保存する。番号は再利用しない。
pub fn insert(
    c: &Connection,
    gateway_id: &str,
    lock: &Lockfile,
    state: &str,
    note: Option<&str>,
) -> DbResult<u64> {
    let n: u64 = c.query_row(
        "SELECT next_revision FROM servers WHERE gateway_id = ?1",
        [gateway_id],
        |r| r.get(0),
    )?;
    c.execute(
        "UPDATE servers SET next_revision = ?2 WHERE gateway_id = ?1",
        params![gateway_id, n + 1],
    )?;
    let mut lock = lock.clone();
    lock.revision = n;
    c.execute(
        "INSERT INTO revisions (gateway_id, revision, lock_json, state, note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![gateway_id, n, serde_json::to_string(&lock)?, state, note, super::now_ms()],
    )?;
    // このリビジョンが参照するカスタムファイル（配布の可否と実体の削除の判断に使う）
    for i in &lock.items {
        if let es_core::Download::GatewayFile(sha) = &i.download {
            c.execute(
                "INSERT OR IGNORE INTO revision_files (gateway_id, revision, sha512) VALUES (?1, ?2, ?3)",
                params![gateway_id, n, sha],
            )?;
        }
    }
    Ok(n)
}

fn one(c: &Connection, sql: &str, gateway_id: &str) -> DbResult<Option<RevisionRow>> {
    c.query_row(sql, [gateway_id], read)
        .optional()?
        .map(to_row)
        .transpose()
}

/// 未公開を含む最新
pub fn latest(c: &Connection, gateway_id: &str) -> DbResult<Option<RevisionRow>> {
    one(
        c,
        &format!(
            "SELECT {COLS} FROM revisions WHERE gateway_id = ?1 ORDER BY revision DESC LIMIT 1"
        ),
        gateway_id,
    )
}

pub fn latest_published(c: &Connection, gateway_id: &str) -> DbResult<Option<RevisionRow>> {
    one(
        c,
        &format!(
            "SELECT {COLS} FROM revisions WHERE gateway_id = ?1 AND state = 'published' ORDER BY revision DESC LIMIT 1"
        ),
        gateway_id,
    )
}

pub fn get(c: &Connection, gateway_id: &str, revision: u64) -> DbResult<Option<RevisionRow>> {
    c.query_row(
        &format!("SELECT {COLS} FROM revisions WHERE gateway_id = ?1 AND revision = ?2"),
        params![gateway_id, revision],
        read,
    )
    .optional()?
    .map(to_row)
    .transpose()
}

pub fn list(c: &Connection, gateway_id: &str) -> DbResult<Vec<RevisionRow>> {
    let mut st = c.prepare(&format!(
        "SELECT {COLS} FROM revisions WHERE gateway_id = ?1 ORDER BY revision DESC"
    ))?;
    let rows: Vec<_> = st
        .query_map([gateway_id], read)?
        .collect::<Result<_, _>>()?;
    rows.into_iter().map(to_row).collect()
}

pub fn set_state(c: &Connection, gateway_id: &str, revision: u64, state: &str) -> DbResult<()> {
    c.execute(
        "UPDATE revisions SET state = ?3 WHERE gateway_id = ?1 AND revision = ?2",
        params![gateway_id, revision, state],
    )?;
    Ok(())
}

/// 書き込み済みで未公開のリビジョンを消す。
pub fn delete_written(c: &Connection, gateway_id: &str) -> DbResult<()> {
    c.execute(
        "DELETE FROM revisions WHERE gateway_id = ?1 AND state = 'written'",
        [gateway_id],
    )?;
    Ok(())
}
