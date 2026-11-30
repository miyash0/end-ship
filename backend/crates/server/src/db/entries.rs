use es_core::{Env, Requirement};
use rusqlite::{Connection, params};

use super::DbResult;

/// サーバ管理者が明示的に追加したもの（依存として入ったものは記録しない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    pub id: String,
    /// "mod" / "file"
    pub kind: String,
    /// "modrinth" / "custom"
    pub source: String,
    pub project_id: Option<String>,
    pub pinned_version: Option<String>,
    pub current_sha512: Option<String>,
    pub folder_path: Option<String>,
    pub requirement: Requirement,
    pub env_override: Option<Env>,
    pub policy: Option<String>,
    pub tags: Vec<String>,
    pub comment: Option<String>,
}

impl EntryRow {
    pub fn modrinth(id: &str, project_id: &str, requirement: Requirement) -> EntryRow {
        EntryRow {
            id: id.into(),
            kind: "mod".into(),
            source: "modrinth".into(),
            project_id: Some(project_id.into()),
            pinned_version: None,
            current_sha512: None,
            folder_path: None,
            requirement,
            env_override: None,
            policy: None,
            tags: vec![],
            comment: None,
        }
    }
}

fn req_str(r: Requirement) -> &'static str {
    match r {
        Requirement::Required => "required",
        Requirement::Optional => "optional",
    }
}

pub fn list(c: &Connection, gateway_id: &str) -> DbResult<Vec<EntryRow>> {
    let mut st = c.prepare(
        "SELECT id, kind, source, project_id, pinned_version, current_sha512, folder_path, requirement,
                env_override_json, policy, tags_json, comment
         FROM entries WHERE gateway_id = ?1 ORDER BY created_at, id",
    )?;
    let rows = st.query_map([gateway_id], |r| {
        Ok((
            EntryRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                source: r.get(2)?,
                project_id: r.get(3)?,
                pinned_version: r.get(4)?,
                current_sha512: r.get(5)?,
                folder_path: r.get(6)?,
                requirement: if r.get::<_, String>(7)? == "optional" {
                    Requirement::Optional
                } else {
                    Requirement::Required
                },
                env_override: None,
                policy: r.get(9)?,
                tags: vec![],
                comment: r.get(11)?,
            },
            r.get::<_, Option<String>>(8)?,
            r.get::<_, String>(10)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (mut e, env, tags) = row?;
        e.env_override = env.map(|s| serde_json::from_str(&s)).transpose()?;
        e.tags = serde_json::from_str(&tags)?;
        out.push(e);
    }
    Ok(out)
}

/// entries を丸ごと置き換える（順番は created_at で保つ）。
pub fn replace_all(c: &Connection, gateway_id: &str, entries: &[EntryRow]) -> DbResult<()> {
    let now = super::now_ms();
    c.execute("DELETE FROM entries WHERE gateway_id = ?1", [gateway_id])?;
    let mut st = c.prepare(
        "INSERT INTO entries (id, gateway_id, kind, source, project_id, pinned_version, current_sha512, folder_path,
                              requirement, env_override_json, policy, tags_json, comment, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
    )?;
    for (i, e) in entries.iter().enumerate() {
        st.execute(params![
            e.id,
            gateway_id,
            e.kind,
            e.source,
            e.project_id,
            e.pinned_version,
            e.current_sha512,
            e.folder_path,
            req_str(e.requirement),
            e.env_override
                .map(|v| serde_json::to_string(&v))
                .transpose()?,
            e.policy,
            serde_json::to_string(&e.tags)?,
            e.comment,
            now + i as i64,
        ])?;
    }
    Ok(())
}
