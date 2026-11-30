use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Item, ItemId};

/// 依存解決の結果の問題（data-model 4.2）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Conflict {
    SamePath { path: String, items: Vec<ItemId> },
    SameModId { mod_id: String, items: Vec<ItemId> },
    Incompatible { item: ItemId, with: ItemId },
}

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let join = |v: &[ItemId]| v.iter().map(|i| i.as_str()).collect::<Vec<_>>().join(", ");
        match self {
            Conflict::SamePath { path, items } => write!(f, "same path {path}: {}", join(items)),
            Conflict::SameModId { mod_id, items } => {
                write!(f, "same mod id {mod_id}: {}", join(items))
            }
            Conflict::Incompatible { item, with } => {
                write!(f, "{item} is incompatible with {with}")
            }
        }
    }
}

pub fn check_items(items: &[Item]) -> Result<(), Vec<Conflict>> {
    let mut errs = Vec::new();
    let mut by_path: BTreeMap<&str, Vec<ItemId>> = BTreeMap::new();
    let mut by_mod: BTreeMap<&str, Vec<ItemId>> = BTreeMap::new();
    for i in items {
        by_path.entry(&i.path).or_default().push(i.item_id.clone());
        if let Some(m) = i.mod_info.as_ref().and_then(|m| m.mod_id.as_deref()) {
            by_mod.entry(m).or_default().push(i.item_id.clone());
        }
    }
    for (path, ids) in by_path {
        if ids.len() > 1 {
            errs.push(Conflict::SamePath {
                path: path.into(),
                items: ids,
            });
        }
    }
    for (mod_id, ids) in by_mod {
        if ids.len() > 1 {
            errs.push(Conflict::SameModId {
                mod_id: mod_id.into(),
                items: ids,
            });
        }
    }
    for i in items {
        if let Some(m) = &i.mod_info {
            for w in &m.incompatible_with {
                if items.iter().any(|o| &o.item_id == w) {
                    errs.push(Conflict::Incompatible {
                        item: i.item_id.clone(),
                        with: w.clone(),
                    });
                }
            }
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}
