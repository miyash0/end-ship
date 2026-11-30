//! 管理外のファイルの検出（server-mod-apply 3.2）
use std::collections::BTreeMap;
use std::path::PathBuf;

use es_api::admin::{ModrinthMatch, UntrackedFile, UntrackedResponse};
use es_core::ModSource;
use rusqlite::params;

use crate::App;
use crate::db;
use crate::error::Result;
use crate::store::sha512_of_file;

impl<S: ModSource + 'static> App<S> {
    pub async fn untracked(&self, id: &str) -> Result<UntrackedResponse> {
        let server = self.server(id).await?;
        let id2 = id.to_string();
        let (installed, ignored) = self
            .db
            .call(move |c| {
                let mut st = c.prepare("SELECT sha512 FROM ignored_files WHERE gateway_id = ?1")?;
                let ignored: Vec<String> = st
                    .query_map(params![id2], |r| r.get(0))?
                    .collect::<std::result::Result<_, _>>()?;
                Ok((db::installed::list(c, &id2)?, ignored))
            })
            .await?;
        let recorded: BTreeMap<String, &db::InstalledRow> =
            installed.iter().map(|r| (r.path.clone(), r)).collect();
        let mods = PathBuf::from(&server.dir).join("mods");
        let mut files = Vec::new();
        for e in std::fs::read_dir(&mods).into_iter().flatten().flatten() {
            let path = e.path();
            if !path.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            // 読み込まれない名前（.jar.disabled など）は対象外
            if name.starts_with('.') || !name.to_ascii_lowercase().ends_with(".jar") {
                continue;
            }
            let sha = sha512_of_file(&path)?;
            let reason = match recorded.get(&format!("mods/{name}")) {
                Some(r) if r.sha512 == sha => continue,
                Some(_) if ignored.contains(&sha) => continue,
                Some(_) => "modified",
                None if ignored.contains(&sha) => continue,
                None => "unmanaged",
            };
            let size = std::fs::metadata(&path)?.len();
            let meta = std::fs::read(&path)
                .ok()
                .and_then(|b| es_jar::parse_jar(&b).ok())
                .map(|m| crate::custom::meta_view(&m));
            files.push(UntrackedFile {
                file: name,
                sha512: sha,
                size,
                modrinth: None,
                meta,
                reason: reason.into(),
            });
        }
        for r in &installed {
            let abs = PathBuf::from(&server.dir).join(&r.path);
            if !abs.exists() {
                let file = r.path.trim_start_matches("mods/").to_string();
                files.push(UntrackedFile {
                    file,
                    sha512: r.sha512.clone(),
                    size: 0,
                    modrinth: None,
                    meta: None,
                    reason: "missing".into(),
                });
            }
        }
        // Modrinth のハッシュ検索で照合する（失敗しても一覧は返す）
        let hashes: Vec<String> = files
            .iter()
            .filter(|f| f.reason != "missing")
            .map(|f| f.sha512.clone())
            .collect();
        if let Ok(found) = self.source.versions_by_sha512(&hashes).await {
            for f in files.iter_mut() {
                if let Some(v) = found.get(&f.sha512) {
                    let title = self
                        .source
                        .project(&v.project_id)
                        .await
                        .map(|p| p.title)
                        .unwrap_or_else(|_| v.project_id.clone());
                    f.modrinth = Some(ModrinthMatch {
                        project_id: v.project_id.clone(),
                        title,
                        version_id: v.id.clone(),
                        version_number: v.version_number.clone(),
                    });
                }
            }
        }
        files.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(UntrackedResponse { files })
    }

    /// Gateway が置いたのに手で変えられたファイルを、Gateway の版に戻す
    pub async fn restore(&self, id: &str, file: &str) -> Result<()> {
        let _g = self.change_lock.lock().await;
        let server = self.server(id).await?;
        let path = format!("mods/{file}");
        let (id2, p2) = (id.to_string(), path.clone());
        let row = self
            .db
            .call(move |c| {
                Ok(db::installed::list(c, &id2)?
                    .into_iter()
                    .find(|r| r.path == p2))
            })
            .await?
            .ok_or_else(|| {
                crate::error::Error::new(
                    409,
                    "not_managed",
                    format!("{path} was not placed by the Gateway"),
                )
            })?;
        let id2 = id.to_string();
        let lock = self
            .db
            .call(move |c| db::revisions::latest(c, &id2))
            .await?
            .map(|r| r.lock)
            .ok_or_else(|| crate::error::Error::internal("no revision"))?;
        let item = lock
            .items
            .iter()
            .find(|i| i.path == path && i.hashes.sha512 == row.sha512)
            .ok_or_else(|| {
                crate::error::Error::new(
                    409,
                    "not_managed",
                    format!("{path} is not in the latest revision"),
                )
            })?;
        let src = match &item.download {
            es_core::Download::Url(u) => {
                crate::store::fetch_jar(&self.http, &self.data, u, &item.hashes).await?
            }
            es_core::Download::GatewayFile(sha) => self.data.stored_file(sha),
        };
        let abs = PathBuf::from(&server.dir).join(&path);
        let tmp = abs.with_file_name(format!(".{file}.end-ship-tmp"));
        std::fs::copy(&src, &tmp)?;
        if sha512_of_file(&tmp)? != row.sha512 {
            let _ = std::fs::remove_file(&tmp);
            return Err(crate::error::Error::internal("stored copy is corrupted"));
        }
        std::fs::rename(&tmp, &abs)?;
        Ok(())
    }

    /// 「取り込まない」を選んだファイル。次から一覧に出さない（ファイルは消さない）
    pub async fn ignore(&self, id: &str, sha512: &str) -> Result<()> {
        self.server(id).await?;
        let (id2, sha) = (id.to_string(), sha512.to_string());
        self.db
            .call(move |c| {
                c.execute(
                    "INSERT OR IGNORE INTO ignored_files (gateway_id, sha512) VALUES (?1, ?2)",
                    params![id2, sha],
                )?;
                Ok(())
            })
            .await?;
        Ok(())
    }
}
