use rusqlite::{Connection, params};

use super::DbResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenRow {
    pub id: i64,
    pub hash: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

pub fn insert(
    c: &Connection,
    gateway_id: &str,
    label: &str,
    hash: &str,
    now: i64,
) -> DbResult<i64> {
    c.execute(
        "INSERT INTO tokens (gateway_id, label, hash, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![gateway_id, label, hash, now],
    )?;
    Ok(c.last_insert_rowid())
}

pub fn active_for(c: &Connection, gateway_id: &str) -> DbResult<Vec<TokenRow>> {
    let mut st = c.prepare(
        "SELECT id, hash, created_at, last_used_at FROM tokens WHERE gateway_id = ?1 AND revoked_at IS NULL ORDER BY id",
    )?;
    let rows = st.query_map([gateway_id], |r| {
        Ok(TokenRow {
            id: r.get(0)?,
            hash: r.get(1)?,
            created_at: r.get(2)?,
            last_used_at: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn touch(c: &Connection, id: i64, now: i64) -> DbResult<()> {
    c.execute(
        "UPDATE tokens SET last_used_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(())
}

pub fn revoke_all(c: &Connection, gateway_id: &str, now: i64) -> DbResult<()> {
    c.execute(
        "UPDATE tokens SET revoked_at = ?2 WHERE gateway_id = ?1 AND revoked_at IS NULL",
        params![gateway_id, now],
    )?;
    Ok(())
}
