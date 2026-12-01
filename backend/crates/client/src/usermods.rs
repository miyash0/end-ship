//! ユーザ MOD の干渉・依存チェック（mod-source-and-launch 5.6）
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use es_core::{DependencyType, EnvSupport, ItemId, ItemKind, Manifest, Version};
use serde::Serialize;

use crate::state::State;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "reason", rename_all = "snake_case")]
pub enum UserModState {
    Enabled,
    /// 自動で使わないことにした（理由: duplicate_mod_id / incompatible / server_only / missing_dependency）
    Disabled(String),
    /// 警告を承知で使っている
    Forced(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserMod {
    pub file_name: String,
    pub mod_id: Option<String>,
    pub state: UserModState,
}

/// 各ユーザ MOD の enabled と disabled_reason を決める
pub fn check(
    st: &mut State,
    m: &Manifest,
    selected: &BTreeSet<ItemId>,
    lookup: &HashMap<String, Version>,
    user_dir: &Path,
) {
    let items: Vec<_> = m
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Mod && selected.contains(&i.item_id))
        .collect();
    let managed_ids: BTreeSet<String> = items
        .iter()
        .filter_map(|i| i.mod_info.as_ref()?.mod_id.clone())
        .collect();
    let managed_projects: BTreeSet<&str> = items
        .iter()
        .filter_map(|i| i.item_id.modrinth_project())
        .collect();
    let incompatible: BTreeSet<&ItemId> = items
        .iter()
        .filter_map(|i| i.mod_info.as_ref())
        .flat_map(|mi| mi.incompatible_with.iter())
        .collect();

    let mut metas = HashMap::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for (name, u) in st.user.iter_mut() {
        let meta = std::fs::read(user_dir.join(name))
            .ok()
            .and_then(|b| es_jar::parse_jar(&b).ok());
        let version = lookup.get(&u.sha512);
        let project = version.map(|v| v.project_id.as_str());
        // Gateway の MOD と同じもの、または先に並ぶ自分の MOD と同じ mod_id のもの
        let dup = meta
            .as_ref()
            .is_some_and(|j| managed_ids.contains(&j.mod_id) || seen_ids.contains(&j.mod_id))
            || project.is_some_and(|p| managed_projects.contains(p));
        if let Some(j) = &meta
            && !dup
        {
            seen_ids.insert(j.mod_id.clone());
        }
        let incompat = project.is_some_and(|p| incompatible.contains(&ItemId::modrinth(p)))
            || meta
                .as_ref()
                .is_some_and(|j| j.incompatible.iter().any(|x| managed_ids.contains(x)))
            || version.is_some_and(|v| {
                v.dependencies.iter().any(|d| {
                    d.dependency_type == DependencyType::Incompatible
                        && d.project_id
                            .as_deref()
                            .is_some_and(|p| managed_projects.contains(p))
                })
            });
        let server_only = meta
            .as_ref()
            .is_some_and(|j| j.env.client == EnvSupport::Unsupported);
        u.disabled_reason = if dup {
            Some("duplicate_mod_id".into())
        } else if incompat {
            Some("incompatible".into())
        } else if server_only {
            Some("server_only".into())
        } else {
            None
        };
        metas.insert(name.clone(), meta);
    }
    // 依存の不足: 使えなくなった MOD が他の MOD の依存を崩すことがあるので、変わらなくなるまで繰り返す
    loop {
        let mut available = managed_ids.clone();
        for (name, u) in &st.user {
            if (u.disabled_reason.is_none() || u.override_)
                && let Some(Some(j)) = metas.get(name)
            {
                available.insert(j.mod_id.clone());
            }
        }
        let mut changed = false;
        for (name, u) in st.user.iter_mut() {
            if u.disabled_reason.is_some() {
                continue;
            }
            if let Some(Some(j)) = metas.get(name)
                && j.depends.iter().any(|d| !available.contains(d))
            {
                u.disabled_reason = Some("missing_dependency".into());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for u in st.user.values_mut() {
        u.enabled = !u.disabled_by_user && (u.disabled_reason.is_none() || u.override_);
    }
}

pub fn list(st: &State) -> Vec<UserMod> {
    st.user
        .iter()
        .map(|(name, u)| UserMod {
            file_name: name.clone(),
            mod_id: u.mod_id.clone(),
            state: match (&u.disabled_reason, u.override_) {
                (None, _) => UserModState::Enabled,
                (Some(r), true) => UserModState::Forced(r.clone()),
                (Some(r), false) => UserModState::Disabled(r.clone()),
            },
        })
        .collect()
}
