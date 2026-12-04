//! MOD の数と MOD インスペクタの中身、その場で反映する切り替え
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use es_core::{InstallReason, Item, ItemId, ItemKind, Manifest, Requirement};
use serde::Serialize;

use crate::client::Client;
use crate::db::Choice;
use crate::error::{Error, Result};
use crate::state::{self, State};
use crate::{prism, sync};

/// 切り替えをその場で反映したか
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Applied {
    /// `mods/` を組み立て直した
    Now,
    /// ダウンロードが要るので、次の起動の同期で反映する
    Reserved,
    /// 一度も同期していないので、選択を記録しただけ
    Recorded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Count {
    /// 必須: 手元にある数。任意: 有効にした数
    pub local: usize,
    /// 直接指定の数
    pub explicit: usize,
    /// 依存として入る数
    pub deps: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct ModCounts {
    /// None = 一度も同期していない
    pub required: Option<Count>,
    pub optional: Option<Count>,
    pub user_enabled: usize,
    pub user_total: usize,
    /// Gateway の最新の構成で必須 MOD が変わっている
    pub required_stale: bool,
    /// 最新の構成で任意 MOD が変わっている、またはインストールの予約が残っている
    pub optional_stale: bool,
}

fn mods_of(m: &Manifest, req: Requirement) -> impl Iterator<Item = &Item> {
    m.items
        .iter()
        .filter(move |i| i.kind == ItemKind::Mod && i.requirement == req)
}

fn fingerprint(m: &Manifest, req: Requirement) -> BTreeSet<(ItemId, String)> {
    mods_of(m, req)
        .map(|i| (i.item_id.clone(), i.hashes.sha512.clone()))
        .collect()
}

/// `managed/` に同じ版が置いてあるか（有効・無効のどちらでも）
fn present(st: &State, i: &Item) -> bool {
    st.managed
        .get(&i.item_id)
        .or(st.kept.get(&i.item_id))
        .is_some_and(|h| h.sha512 == i.hashes.sha512)
}

/// 一覧の 3 列の数。`saved` は前回同期したときのマニフェスト、`latest` は Gateway の最新のもの
pub fn counts(
    saved: Option<&Manifest>,
    latest: Option<&Manifest>,
    st: &State,
    choices: &BTreeMap<ItemId, Choice>,
) -> ModCounts {
    let count = |m: &Manifest, req: Requirement| {
        let mut c = Count::default();
        for i in mods_of(m, req) {
            match i.reason {
                InstallReason::Explicit => c.explicit += 1,
                InstallReason::Dependency => c.deps += 1,
            }
        }
        c
    };
    let required = saved.map(|m| Count {
        local: mods_of(m, Requirement::Required)
            .filter(|i| {
                st.managed
                    .get(&i.item_id)
                    .is_some_and(|h| h.sha512 == i.hashes.sha512)
            })
            .count(),
        ..count(m, Requirement::Required)
    });
    let optional = saved.map(|m| Count {
        local: mods_of(m, Requirement::Optional)
            .filter(|i| i.reason == InstallReason::Explicit)
            .filter(|i| choices.get(&i.item_id) == Some(&Choice::On))
            .count(),
        ..count(m, Requirement::Optional)
    });
    let changed = |req| match (saved, latest) {
        (Some(s), Some(l)) => fingerprint(s, req) != fingerprint(l, req),
        _ => false,
    };
    let reserved = saved.is_some_and(|m| {
        mods_of(m, Requirement::Optional)
            .filter(|i| i.reason == InstallReason::Explicit)
            .any(|i| {
                choices.get(&i.item_id) == Some(&Choice::On) && !st.managed.contains_key(&i.item_id)
            })
    });
    ModCounts {
        required,
        optional,
        user_enabled: st.user.values().filter(|u| u.enabled).count(),
        user_total: st.user.len(),
        required_stale: changed(Requirement::Required),
        optional_stale: changed(Requirement::Optional) || reserved,
    }
}

/// MOD の状態（インスペクタに出す）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum ModState {
    /// 必須: 手元にある
    Present,
    /// 次の起動の同期で入る
    Pending,
    /// 任意: 有効
    On,
    /// 任意: 無効（ファイルを残す）
    Kept,
    /// 任意: 入れていない
    Off,
    /// 任意: 無効・入れていないを選んだが、有効な MOD の依存先なので使われる（使っている MOD の名前）
    KeptBecauseUsed(Vec<String>),
    /// ユーザ MOD: 使う
    Enabled,
    /// ユーザ MOD: 自動で使わないことにした（理由）
    AutoDisabled(String),
    /// ユーザ MOD: 警告を承知で使う（理由）
    Forced(String),
    /// ユーザ MOD: 自分で無効にした
    UserDisabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModView {
    /// item_id。ユーザ MOD はファイル名
    pub id: String,
    pub title: String,
    pub version: Option<String>,
    pub mod_id: Option<String>,
    pub dependency: bool,
    pub state: ModState,
    pub tags: Vec<String>,
    pub comment: Option<String>,
    /// インストールで増える依存の数（任意だけ）
    pub extra: usize,
    /// 前回の同期のあとに Gateway の構成へ加わった任意 MOD（直接指定のもの）
    pub new: bool,
    pub depends_on: Vec<String>,
    pub used_by: Vec<String>,
}

/// 前回同期した構成にはなく、最新の構成に加わった任意 MOD（直接指定のもの）。まだ同期していなければ空
pub fn new_optional(saved: Option<&Manifest>, latest: &Manifest) -> BTreeSet<ItemId> {
    let Some(saved) = saved else {
        return BTreeSet::new();
    };
    let known: BTreeSet<&ItemId> = saved.items.iter().map(|i| &i.item_id).collect();
    latest
        .items
        .iter()
        .filter(|i| i.requirement == Requirement::Optional && i.reason == InstallReason::Explicit)
        .filter(|i| !known.contains(&i.item_id))
        .map(|i| i.item_id.clone())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inspector {
    /// Gateway から取った最新の構成か（false なら前回同期時のもの）
    pub live: bool,
    pub counts: ModCounts,
    /// 無効にした任意 MOD とその依存先が `managed/` で使っている容量
    pub kept_bytes: u64,
    pub required: Vec<ModView>,
    pub optional: Vec<ModView>,
    pub user: Vec<ModView>,
}

/// 構成に含まれる依存先
fn deps_in<'a>(i: &'a Item, known: &BTreeMap<&ItemId, &str>) -> Vec<&'a ItemId> {
    i.mod_info
        .iter()
        .flat_map(|mi| mi.depends_on.iter())
        .filter(|d| known.contains_key(d))
        .collect()
}

fn views(
    m: &Manifest,
    st: &State,
    choices: &BTreeMap<ItemId, Choice>,
    fresh: &BTreeSet<ItemId>,
) -> (Vec<ModView>, Vec<ModView>) {
    let title: BTreeMap<&ItemId, &str> = m
        .items
        .iter()
        .map(|i| (&i.item_id, i.title.as_str()))
        .collect();
    let name = |id: &ItemId| {
        title
            .get(id)
            .map(|s| s.to_string())
            .unwrap_or_else(|| id.to_string())
    };
    let mut used_by: BTreeMap<&ItemId, Vec<String>> = BTreeMap::new();
    for i in m.items.iter().filter(|i| i.kind == ItemKind::Mod) {
        for d in deps_in(i, &title) {
            used_by.entry(d).or_default().push(i.title.clone());
        }
    }
    let selected = sync::selected(m, choices);
    // 有効な直接指定の MOD（必須か、有効にした任意）のうち、id を依存先として使っているもの
    let users_in_use = |id: &ItemId| -> Vec<String> {
        m.items
            .iter()
            .filter(|i| i.item_id != *id && i.reason == InstallReason::Explicit)
            .filter(|i| {
                i.requirement == Requirement::Required
                    || choices.get(&i.item_id) == Some(&Choice::On)
            })
            .filter(|i| sync::closure(m, std::iter::once(&i.item_id)).contains(id))
            .map(|i| i.title.clone())
            .collect()
    };
    let view = |i: &Item, state: ModState, extra: usize| ModView {
        id: i.item_id.to_string(),
        title: i.title.clone(),
        version: i
            .mod_info
            .as_ref()
            .map(|mi| mi.version.version_number.clone()),
        mod_id: i.mod_info.as_ref().and_then(|mi| mi.mod_id.clone()),
        dependency: i.reason == InstallReason::Dependency,
        state,
        tags: i.tags.clone(),
        comment: i.comment.clone(),
        extra,
        new: fresh.contains(&i.item_id),
        depends_on: deps_in(i, &title).into_iter().map(name).collect(),
        used_by: used_by.get(&i.item_id).cloned().unwrap_or_default(),
    };
    let required = mods_of(m, Requirement::Required)
        .map(|i| {
            let s = if st
                .managed
                .get(&i.item_id)
                .is_some_and(|h| h.sha512 == i.hashes.sha512)
            {
                ModState::Present
            } else {
                ModState::Pending
            };
            view(i, s, 0)
        })
        .collect();
    let kept = sync::kept(m, choices);
    let optional = mods_of(m, Requirement::Optional)
        .map(|i| {
            // 依存として入る MOD は、使う側の選択に従う
            if i.reason == InstallReason::Dependency {
                let state = if selected.contains(&i.item_id) {
                    if present(st, i) {
                        ModState::On
                    } else {
                        ModState::Pending
                    }
                } else if kept.contains(&i.item_id) {
                    ModState::Kept
                } else {
                    ModState::Off
                };
                return view(i, state, 0);
            }
            let choice = choices.get(&i.item_id).copied().unwrap_or(Choice::Off);
            let state = match choice {
                Choice::On if present(st, i) => ModState::On,
                Choice::On => ModState::Pending,
                _ if selected.contains(&i.item_id) => {
                    ModState::KeptBecauseUsed(users_in_use(&i.item_id))
                }
                Choice::Kept => ModState::Kept,
                Choice::Off => ModState::Off,
            };
            let mut with = choices.clone();
            with.insert(i.item_id.clone(), Choice::On);
            let extra = if selected.contains(&i.item_id) {
                0
            } else {
                sync::selected(m, &with)
                    .difference(&selected)
                    .filter(|x| **x != i.item_id)
                    .count()
            };
            view(i, state, extra)
        })
        .collect();
    (required, optional)
}

fn user_views(st: &State, user_dir: &Path) -> Vec<ModView> {
    st.user
        .iter()
        .map(|(file, u)| {
            let meta = std::fs::read(user_dir.join(file))
                .ok()
                .and_then(|b| es_jar::parse_jar(&b).ok());
            let state = match (&u.disabled_reason, u.override_) {
                _ if u.disabled_by_user => ModState::UserDisabled,
                (None, _) => ModState::Enabled,
                (Some(r), true) => ModState::Forced(r.clone()),
                (Some(r), false) => ModState::AutoDisabled(r.clone()),
            };
            ModView {
                id: file.clone(),
                title: file.clone(),
                version: meta.as_ref().map(|j| j.version.clone()),
                mod_id: u
                    .mod_id
                    .clone()
                    .or_else(|| meta.as_ref().map(|j| j.mod_id.clone())),
                dependency: false,
                state,
                tags: vec![],
                comment: None,
                extra: 0,
                new: false,
                depends_on: meta.map(|j| j.depends).unwrap_or_default(),
                used_by: vec![],
            }
        })
        .collect()
}

impl Client {
    /// 任意 MOD の選択を変える。ダウンロードが要らなければその場で `mods/` を組み立て直す
    pub async fn set_optional(&self, key: &str, item: &ItemId, choice: Choice) -> Result<Applied> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let Some(m) = sync::load_manifest(&inst)? else {
            self.set_choice(&p.key, item, choice).await?;
            return Ok(Applied::Recorded);
        };
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        let st = State::load(&inst)?;
        let managed = state::managed_dir(&inst);
        let on_disk = |i: &Item| present(&st, i) && managed.join(i.file_name()).exists();
        // この MOD とその依存先のファイルが残っていなければ、次の同期まで待つ
        let missing = !m.items.iter().any(|i| &i.item_id == item)
            || sync::closure(&m, std::iter::once(item)).iter().any(|id| {
                m.items
                    .iter()
                    .any(|i| &i.item_id == id && i.kind == ItemKind::Mod && !on_disk(i))
            });
        // 一度も取っていない MOD を無効にしても残すファイルが無いので、入れていない状態にする
        let has_file = m.items.iter().any(|i| &i.item_id == item && on_disk(i));
        let choice = if choice == Choice::Kept && !has_file {
            Choice::Off
        } else {
            choice
        };
        self.set_choice(&p.key, item, choice).await?;
        if choice == Choice::On && missing {
            return Ok(Applied::Reserved);
        }
        let before: BTreeSet<String> = st
            .managed
            .values()
            .chain(st.kept.values())
            .map(|h| h.file_name.clone())
            .collect();
        self.recheck(&p.key).await?;
        // 使わなくなった（有効でも無効でもない）ファイルを消す
        let after = State::load(&inst)?;
        let keep: BTreeSet<&String> = after
            .managed
            .values()
            .chain(after.kept.values())
            .map(|h| &h.file_name)
            .collect();
        for f in before.iter().filter(|f| !keep.contains(f)) {
            let _ = std::fs::remove_file(managed.join(f));
        }
        Ok(Applied::Now)
    }

    /// ユーザ MOD を自分で無効にする・戻す（その場で `mods/` を組み立て直す）
    pub async fn set_user_mod_disabled(&self, key: &str, file: &str, disabled: bool) -> Result<()> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        let mut st = State::load(&inst)?;
        let u = st
            .user
            .get_mut(file)
            .ok_or_else(|| Error::Io(format!("{file} is not a user mod")))?;
        u.disabled_by_user = disabled;
        st.save(&inst)?;
        self.recheck(&p.key).await
    }

    /// 一覧の 3 列の数（前回同期したマニフェストから。`*` は付けない）
    pub async fn mod_counts(&self, key: &str) -> Result<ModCounts> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let saved = sync::load_manifest(&inst)?;
        let st = State::load(&inst)?;
        Ok(counts(
            saved.as_ref(),
            None,
            &st,
            &self.choices(&p.key).await?,
        ))
    }

    /// MOD インスペクタの中身。Gateway に接続できれば最新の構成を使う
    pub async fn inspector(&self, key: &str) -> Result<Inspector> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let saved = sync::load_manifest(&inst)?;
        let latest = match self.gateway(&p).await {
            Ok(gw) => gw.manifest().await.ok(),
            Err(_) => None,
        };
        let st = State::load(&inst)?;
        let choices = self.choices(&p.key).await?;
        let counts = counts(saved.as_ref(), latest.as_ref(), &st, &choices);
        let fresh = latest
            .as_ref()
            .map(|l| new_optional(saved.as_ref(), l))
            .unwrap_or_default();
        let (required, optional) = match latest.as_ref().or(saved.as_ref()) {
            Some(m) => views(m, &st, &choices, &fresh),
            None => (vec![], vec![]),
        };
        let managed = state::managed_dir(&inst);
        let kept_bytes = st
            .kept
            .values()
            .filter_map(|h| std::fs::metadata(managed.join(&h.file_name)).ok())
            .map(|m| m.len())
            .sum();
        Ok(Inspector {
            live: latest.is_some(),
            counts,
            kept_bytes,
            required,
            optional,
            user: user_views(&st, &state::user_dir(&inst)),
        })
    }
}
