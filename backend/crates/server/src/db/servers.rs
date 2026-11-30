use es_core::{Loader, Target};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::DbResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerRow {
    pub gateway_id: String,
    pub display_name: String,
    pub dir: String,
    pub target: Target,
    pub server_address: Option<String>,
    pub enabled: bool,
    pub disabled_message: Option<String>,
    pub created_at: i64,
}

const COLS: &str = "gateway_id, display_name, dir, mc_version, loader, loader_version, server_address, enabled, disabled_message, created_at";

fn from_row(r: &Row) -> rusqlite::Result<ServerRow> {
    let loader: String = r.get(4)?;
    Ok(ServerRow {
        gateway_id: r.get(0)?,
        display_name: r.get(1)?,
        dir: r.get(2)?,
        target: Target {
            mc_version: r.get(3)?,
            loader: Loader::parse(&loader).unwrap_or(Loader::Fabric),
            loader_version: r.get(5)?,
        },
        server_address: r.get(6)?,
        enabled: r.get(7)?,
        disabled_message: r.get(8)?,
        created_at: r.get(9)?,
    })
}

pub fn insert(c: &Connection, s: &ServerRow) -> DbResult<()> {
    c.execute(
        &format!("INSERT INTO servers ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
        params![
            s.gateway_id,
            s.display_name,
            s.dir,
            s.target.mc_version,
            s.target.loader.as_str(),
            s.target.loader_version,
            s.server_address,
            s.enabled,
            s.disabled_message,
            s.created_at
        ],
    )?;
    Ok(())
}

pub fn get(c: &Connection, id: &str) -> DbResult<Option<ServerRow>> {
    Ok(c.query_row(
        &format!("SELECT {COLS} FROM servers WHERE gateway_id = ?1"),
        [id],
        from_row,
    )
    .optional()?)
}

pub fn list(c: &Connection) -> DbResult<Vec<ServerRow>> {
    let mut st = c.prepare(&format!("SELECT {COLS} FROM servers ORDER BY gateway_id"))?;
    Ok(st.query_map([], from_row)?.collect::<Result<_, _>>()?)
}

/// gateway_id と created_at 以外を書き換える。
pub fn update(c: &Connection, s: &ServerRow) -> DbResult<()> {
    c.execute(
        "UPDATE servers SET display_name = ?2, dir = ?3, mc_version = ?4, loader = ?5, loader_version = ?6,
           server_address = ?7, enabled = ?8, disabled_message = ?9,
           disabled_at = CASE WHEN ?8 THEN NULL ELSE coalesce(disabled_at, ?10) END
         WHERE gateway_id = ?1",
        params![
            s.gateway_id,
            s.display_name,
            s.dir,
            s.target.mc_version,
            s.target.loader.as_str(),
            s.target.loader_version,
            s.server_address,
            s.enabled,
            s.disabled_message,
            super::now_ms()
        ],
    )?;
    Ok(())
}

pub fn delete(c: &Connection, id: &str) -> DbResult<()> {
    c.execute("DELETE FROM servers WHERE gateway_id = ?1", [id])?;
    Ok(())
}
