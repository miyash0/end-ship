use rusqlite::{Connection, OptionalExtension, params};

use super::DbResult;

/// アップロードされた jar やファイルの実体（data-model 7 章）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomFileRow {
    pub sha512: String,
    pub sha1: String,
    pub size: u64,
    pub original_name: String,
    pub jar_meta_json: Option<String>,
    pub stored_path: String,
    pub created_at: i64,
}

pub fn insert(c: &Connection, r: &CustomFileRow) -> DbResult<()> {
    c.execute(
        "INSERT INTO custom_files (sha512, sha1, size, original_name, jar_meta_json, stored_path, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (sha512) DO UPDATE SET created_at = excluded.created_at",
        params![r.sha512, r.sha1, r.size, r.original_name, r.jar_meta_json, r.stored_path, r.created_at],
    )?;
    Ok(())
}

pub fn get(c: &Connection, sha512: &str) -> DbResult<Option<CustomFileRow>> {
    Ok(c.query_row(
        "SELECT sha512, sha1, size, original_name, jar_meta_json, stored_path, created_at FROM custom_files WHERE sha512 = ?1",
        [sha512],
        |r| {
            Ok(CustomFileRow {
                sha512: r.get(0)?,
                sha1: r.get(1)?,
                size: r.get(2)?,
                original_name: r.get(3)?,
                jar_meta_json: r.get(4)?,
                stored_path: r.get(5)?,
                created_at: r.get(6)?,
            })
        },
    )
    .optional()?)
}

/// どこからも参照されず、`older_than`（ミリ秒）より前に作られた実体の一覧を消し、そのパスを返す
pub fn gc(c: &Connection, older_than: i64) -> DbResult<Vec<String>> {
    let mut st = c.prepare(
        "SELECT sha512, stored_path FROM custom_files f
         WHERE created_at < ?1
           AND NOT EXISTS (SELECT 1 FROM entries e WHERE e.current_sha512 = f.sha512)
           AND NOT EXISTS (SELECT 1 FROM revision_files r WHERE r.sha512 = f.sha512)",
    )?;
    let rows: Vec<(String, String)> = st
        .query_map([older_than], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (sha, _) in &rows {
        c.execute("DELETE FROM custom_files WHERE sha512 = ?1", [sha])?;
    }
    Ok(rows.into_iter().map(|(_, p)| p).collect())
}
