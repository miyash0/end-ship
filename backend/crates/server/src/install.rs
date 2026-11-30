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

impl Plan {
    /// 取り込んだ管理外のファイルのうち、同じ中身を別の名前で置き直すものは、置いたあとで消す
    pub fn adopt(&mut self, adopted: &[(String, String)], desired: &[(&Item, PathBuf)]) {
        for (path, sha) in adopted {
            let replaced = !desired.iter().any(|(i, _)| &i.path == path)
                && desired.iter().any(|(i, _)| &i.hashes.sha512 == sha);
            if replaced {
                self.remove.push(path.clone());
            }
        }
    }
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

/// 書き込んだ結果。DB に記録できたら `finish`、できなければ `undo` する。
pub struct Applied {
    dir: PathBuf,
    rows: Vec<InstalledRow>,
    /// 新しく置いたファイルと、置き換える前のファイルの退避先
    placed: Vec<(PathBuf, Option<PathBuf>)>,
    remove: Vec<String>,
}

impl Applied {
    /// 新しい installed_files（revision は呼び出し側で入れる）
    pub fn rows(&self) -> Vec<InstalledRow> {
        self.rows.clone()
    }

    /// 退避したファイルを消し、要らなくなったファイルを消す。
    pub fn finish(self) {
        for (_, backup) in &self.placed {
            if let Some(b) = backup {
                let _ = std::fs::remove_file(b);
            }
        }
        for path in &self.remove {
            if let Err(e) = std::fs::remove_file(self.dir.join(path)) {
                tracing::warn!("could not remove {path}: {e}");
            }
        }
    }

    /// 置いたファイルを消し、置き換えたファイルを元に戻す。
    pub fn undo(self) {
        for (abs, backup) in self.placed.into_iter().rev() {
            let _ = std::fs::remove_file(&abs);
            if let Some(b) = backup {
                let _ = std::fs::rename(&b, &abs);
            }
        }
    }
}

fn sibling(abs: &Path, suffix: &str) -> PathBuf {
    abs.with_file_name(format!(
        ".{}.{suffix}",
        abs.file_name().unwrap_or_default().to_string_lossy()
    ))
}

/// 書き込む。途中で失敗したら、それまでに置いたものを元に戻して Err。
/// 消すべきファイルは `finish` まで消さない。
pub fn apply(dir: &Path, plan: Plan) -> Result<Applied> {
    let mut applied = Applied {
        dir: dir.to_path_buf(),
        rows: Vec::new(),
        placed: Vec::new(),
        remove: plan.remove,
    };
    for (path, item_id, sha512, src) in plan.put {
        match put_one(dir, &path, &sha512, &src) {
            Ok(placed) => {
                applied.placed.push(placed);
                applied.rows.push(InstalledRow {
                    path,
                    item_id,
                    sha512,
                    revision: 0,
                });
            }
            Err(e) => {
                applied.undo();
                return Err(e);
            }
        }
    }
    for (path, item_id, sha512) in plan.keep {
        applied.rows.push(InstalledRow {
            path,
            item_id,
            sha512,
            revision: 0,
        });
    }
    applied.rows.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(applied)
}

fn put_one(dir: &Path, path: &str, sha512: &str, src: &Path) -> Result<(PathBuf, Option<PathBuf>)> {
    let abs = dir.join(path);
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = sibling(&abs, "end-ship-tmp");
    std::fs::copy(src, &tmp)?;
    if sha512_of_file(&tmp)? != sha512 {
        let _ = std::fs::remove_file(&tmp);
        // 壊れたキャッシュは次回に取り直せるよう消す
        if src.components().any(|c| c.as_os_str() == "cache") {
            let _ = std::fs::remove_file(src);
        }
        return Err(Error::internal(format!(
            "cached file for {path} is corrupted"
        )));
    }
    let backup = if abs.exists() {
        let b = sibling(&abs, "end-ship-bak");
        std::fs::rename(&abs, &b)?;
        Some(b)
    } else {
        None
    };
    if let Err(e) = std::fs::rename(&tmp, &abs) {
        if let Some(b) = &backup {
            let _ = std::fs::rename(b, &abs);
        }
        return Err(e.into());
    }
    Ok((abs, backup))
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
