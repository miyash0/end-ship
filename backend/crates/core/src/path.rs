use crate::ItemKind;

/// 配布できるファイルのフォルダ（data-model 4.1）。
pub const FILE_DIRS: [&str; 4] = ["config", "resourcepacks", "shaderpacks", "defaultconfigs"];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid item path {path:?}: {reason}")]
pub struct PathError {
    pub path: String,
    pub reason: &'static str,
}

/// 項目のパスを検証する（Gateway とクライアントの両方で使う）。
pub fn validate_item_path(kind: ItemKind, path: &str) -> Result<(), PathError> {
    let err = |reason| {
        Err(PathError {
            path: path.to_string(),
            reason,
        })
    };
    if path.is_empty() {
        return err("empty");
    }
    if path.contains('\\') {
        return err("backslash");
    }
    if path.starts_with('/') {
        return err("absolute");
    }
    if path.contains(':') {
        return err("drive letter or colon");
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || *p == "." || *p == "..")
    {
        return err("empty, '.' or '..' component");
    }
    match kind {
        ItemKind::Mod => {
            if parts.len() != 2 || parts[0] != "mods" {
                return err("mods must be directly under mods/");
            }
        }
        ItemKind::File => {
            if parts.len() < 2 || !FILE_DIRS.contains(&parts[0]) {
                return err("files must be under an allowed folder");
            }
        }
    }
    Ok(())
}
