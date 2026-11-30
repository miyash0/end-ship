//! サーバの `mods/` への書き込み（server-mod-apply 3.1）。
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use es_core::{EnvSupport, Item, ItemKind};

use crate::db::InstalledRow;
use crate::error::{Error, Result};
use crate::store::sha512_of_file;

/// サーバに置くもの: kind = mod で、サーバ側が unsupported でない項目。
pub fn server_items(items: &[Item]) -> Vec<&Item> {
    items
        .iter()
        .filter(|i| i.kind == ItemKind::Mod && i.env().server != EnvSupport::Unsupported)
        .collect()
}

pub struct Plan {
    /// 置くもの（相対パス → (項目、取得元)）
    put: Vec<(String, String, String, PathBuf)>,
    /// 既に同じものがあるので記録だけ取るもの
    keep: Vec<(String, String, String)>,
    /// 消すもの（Gateway が置き、内容が変わっていないもの）
    remove: Vec<String>,
}

/// 書く前にすべてを検査する。管理外のファイルを上書きする必要があれば何もせずに Err。
pub fn plan(dir: &Path, installed: &[InstalledRow], desired: &[(&Item, PathBuf)]) -> Result<Plan> {
    let recorded: BTreeMap<&str, &InstalledRow> =
        installed.iter().map(|r| (r.path.as_str(), r)).collect();
    let mut p = Plan {
        put: vec![],
        keep: vec![],
        remove: vec![],
    };
    for (item, src) in desired {
        let abs = dir.join(&item.path);
        let on_disk = if abs.exists() {
            Some(sha512_of_file(&abs)?)
        } else {
            None
        };
        match (on_disk, recorded.get(item.path.as_str())) {
            (Some(h), _) if h == item.hashes.sha512 => {
                p.keep
                    .push((item.path.clone(), item.item_id.to_string(), h));
            }
            (None, _) => p.put.push((
                item.path.clone(),
                item.item_id.to_string(),
                item.hashes.sha512.clone(),
                src.clone(),
            )),
            (Some(h), Some(rec)) if rec.sha512 == h => p.put.push((
                item.path.clone(),
                item.item_id.to_string(),
                item.hashes.sha512.clone(),
                src.clone(),
            )),
            (Some(_), Some(_)) => {
                return Err(Error::conflict(
                    "modified_file",
                    format!(
                        "{} was changed outside the Gateway; resolve it before applying",
                        item.path
                    ),
                ));
            }
            (Some(_), None) => {
                return Err(Error::conflict(
                    "unmanaged_file",
                    format!("{} exists and was not placed by the Gateway", item.path),
                ));
            }
        }
    }
    for r in installed {
        if desired.iter().any(|(i, _)| i.path == r.path) {
            continue;
        }
        let abs = dir.join(&r.path);
        // 手で置き換えられたファイルは消さない（記録からだけ外す）
        if abs.exists() && sha512_of_file(&abs)? == r.sha512 {
            p.remove.push(r.path.clone());
        }
    }
    Ok(p)
}

/// 書き込む。戻り値は新しい installed_files。
pub fn apply(dir: &Path, plan: Plan, revision: u64) -> Result<Vec<InstalledRow>> {
    let mut rows = Vec::new();
    for (path, item_id, sha512, src) in plan.put {
        let abs = dir.join(&path);
        if let Some(parent) = abs.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = abs.with_file_name(format!(
            ".{}.end-ship-tmp",
            abs.file_name().unwrap_or_default().to_string_lossy()
        ));
        std::fs::copy(&src, &tmp)?;
        if sha512_of_file(&tmp)? != sha512 {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::internal(format!(
                "cached file for {path} is corrupted"
            )));
        }
        std::fs::rename(&tmp, &abs)?;
        rows.push(InstalledRow {
            path,
            item_id,
            sha512,
            revision,
        });
    }
    for (path, item_id, sha512) in plan.keep {
        rows.push(InstalledRow {
            path,
            item_id,
            sha512,
            revision,
        });
    }
    for path in plan.remove {
        let _ = std::fs::remove_file(dir.join(path));
    }
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(rows)
}

/// 記録にあり、内容が変わっていないファイルを消す（登録の削除で「Gateway が置いたファイルも消す」とき）。
pub fn purge(dir: &Path, installed: &[InstalledRow]) -> Result<()> {
    for r in installed {
        let abs = dir.join(&r.path);
        if abs.exists() && sha512_of_file(&abs)? == r.sha512 {
            std::fs::remove_file(abs)?;
        }
    }
    Ok(())
}
