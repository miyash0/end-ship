use rusqlite::{Connection, params};

use super::DbResult;

/// Gateway がサーバの `mods/` に置いたファイル。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledRow {
    /// サーバのディレクトリからの相対パス（`mods/x.jar`）
    pub path: String,
    pub item_id: String,
    pub sha512: String,
    pub revision: u64,
}

pub fn list(c: &Connection, gateway_id: &str) -> DbResult<Vec<InstalledRow>> {
    let mut st = c.prepare("SELECT path, item_id, sha512, revision FROM installed_files WHERE gateway_id = ?1 ORDER BY path")?;
    let rows = st.query_map([gateway_id], |r| {
        Ok(InstalledRow {
            path: r.get(0)?,
            item_id: r.get(1)?,
            sha512: r.get(2)?,
            revision: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn replace_all(c: &Connection, gateway_id: &str, rows: &[InstalledRow]) -> DbResult<()> {
    c.execute(
        "DELETE FROM installed_files WHERE gateway_id = ?1",
        [gateway_id],
    )?;
    let mut st =
        c.prepare("INSERT INTO installed_files (gateway_id, path, item_id, sha512, revision) VALUES (?1, ?2, ?3, ?4, ?5)")?;
    for r in rows {
        st.execute(params![gateway_id, r.path, r.item_id, r.sha512, r.revision])?;
    }
    Ok(())
}
