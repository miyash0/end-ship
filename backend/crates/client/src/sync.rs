//! MOD の同期
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use es_core::{ItemId, ItemKind, Manifest, Requirement, Version, validate_item_path};

use crate::db::Choice;
use crate::error::{Error, Result};
use crate::gateway::GatewayClient;
use crate::state::{self, ManagedEntry, State, UserEntry};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

#[derive(Debug, Clone)]
pub struct SyncPlan {
    /// 取得する項目（item_id の順）
    pub download: Vec<es_core::Item>,
    /// 消す managed のファイル名
    pub delete: Vec<String>,
    pub download_bytes: u64,
    /// 同期後の Gateway 管理の MOD の合計サイズ
    pub total_bytes: u64,
    pub changes: Changes,
    /// 配布ファイルの扱い
    pub files: Vec<(es_core::Item, FileAction)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    /// 置く（新しく、またはサーバだけが変えた）
    Place,
    /// 常に揃える: 自分の版を退避して上書きする
    Overwrite,
    /// 既に同じ中身がある: 記録だけ取る
    Record,
    /// 初回だけ配る: ユーザが削除した
    MarkDeleted,
    /// 自分もサーバも変えた
    Conflict,
    /// 何もしない
    Keep,
}

impl FileAction {
    fn needs_download(self) -> bool {
        matches!(
            self,
            FileAction::Place | FileAction::Overwrite | FileAction::Conflict
        )
    }
}

/// 配布ファイルの扱いを決める
fn decide(i: &es_core::Item, st: &State, instance: &Path) -> FileAction {
    let abs = state::game_dir(instance).join(&i.path);
    // フォルダなどファイルでないものがあれば触らない
    if abs.exists() && !abs.is_file() {
        return FileAction::Keep;
    }
    let current = if abs.is_file() {
        sha512_of(&abs).ok()
    } else {
        None
    };
    let new = &i.hashes.sha512;
    let always = i
        .file
        .as_ref()
        .is_some_and(|f| f.policy == es_core::SyncPolicy::Always);
    // 登録し直されて item_id が変わっても、同じパスの記録を引き継ぐ
    let rec = st
        .files
        .get(&i.item_id)
        .or_else(|| st.files.values().find(|f| f.path == i.path));
    if always {
        return if current.as_ref() == Some(new) {
            if rec.is_some() {
                FileAction::Keep
            } else {
                FileAction::Record
            }
        } else if current.is_some() {
            FileAction::Overwrite
        } else {
            FileAction::Place
        };
    }
    match (rec, current) {
        (None, None) => FileAction::Place,
        (None, Some(c)) if &c == new => FileAction::Record,
        (None, Some(_)) => FileAction::Conflict,
        (Some(r), _) if r.deleted_by_user => FileAction::Keep,
        (Some(_), None) => FileAction::MarkDeleted,
        (Some(r), Some(c)) => {
            let user_changed = c != r.placed_sha512;
            let server_changed = new != &r.placed_sha512;
            match (user_changed, server_changed) {
                (_, false) => FileAction::Keep,
                (false, true) => FileAction::Place,
                (true, true) if &c == new => FileAction::Record,
                (true, true) => FileAction::Conflict,
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Progress {
    /// `done` は取れたバイト数（取っているファイルの途中を含む）、`total` は取る量の合計。
    /// `files_done` は取り終えたファイルの数、`files_total` は取るファイルの数
    Download {
        file: String,
        done: u64,
        total: u64,
        files_done: usize,
        files_total: usize,
    },
    Assemble,
}

/// `roots` とその depends_on の閉包
pub(crate) fn closure<'a>(
    m: &'a Manifest,
    roots: impl Iterator<Item = &'a ItemId>,
) -> BTreeSet<ItemId> {
    let by_id: BTreeMap<&ItemId, &es_core::Item> =
        m.items.iter().map(|i| (&i.item_id, i)).collect();
    let mut out = BTreeSet::new();
    let mut stack: Vec<&ItemId> = roots.filter(|id| by_id.contains_key(id)).collect();
    while let Some(id) = stack.pop() {
        if out.insert(id.clone())
            && let Some(item) = by_id.get(id)
            && let Some(mi) = &item.mod_info
        {
            stack.extend(mi.depends_on.iter().filter(|d| by_id.contains_key(d)));
        }
    }
    out
}

/// 必須 ＋ 有効にした任意 ＋ それらの depends_on の閉包
pub fn selected(m: &Manifest, choices: &BTreeMap<ItemId, Choice>) -> BTreeSet<ItemId> {
    closure(
        m,
        m.items
            .iter()
            .filter(|i| {
                i.requirement == Requirement::Required
                    || choices.get(&i.item_id) == Some(&Choice::On)
            })
            .map(|i| &i.item_id),
    )
}

/// 無効にした任意 MOD とその依存先のうち、`selected` に入らない MOD（ファイルを残すもの）
pub fn kept(m: &Manifest, choices: &BTreeMap<ItemId, Choice>) -> BTreeSet<ItemId> {
    let sel = selected(m, choices);
    let kinds: BTreeMap<&ItemId, ItemKind> = m.items.iter().map(|i| (&i.item_id, i.kind)).collect();
    closure(
        m,
        m.items
            .iter()
            .filter(|i| choices.get(&i.item_id) == Some(&Choice::Kept))
            .map(|i| &i.item_id),
    )
    .into_iter()
    .filter(|id| !sel.contains(id) && kinds.get(id) == Some(&ItemKind::Mod))
    .collect()
}

/// 何を取って何を消すかを計算する（何も書かない）
pub fn plan(
    m: &Manifest,
    selected: &BTreeSet<ItemId>,
    kept: &BTreeSet<ItemId>,
    st: &State,
    instance: &Path,
) -> Result<SyncPlan> {
    for i in &m.items {
        validate_item_path(i.kind, &i.path).map_err(|e| Error::InvalidManifest(e.to_string()))?;
        if i.hashes.sha512.len() != 128 || !i.hashes.sha512.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidManifest(format!(
                "{} has an invalid sha512",
                i.item_id
            )));
        }
    }
    let managed = state::managed_dir(instance);
    let mut p = SyncPlan {
        download: vec![],
        delete: vec![],
        download_bytes: 0,
        total_bytes: 0,
        changes: Changes::default(),
        files: vec![],
    };
    let mut wanted_files = BTreeSet::new();
    for i in m.items.iter().filter(|i| selected.contains(&i.item_id)) {
        if i.kind == ItemKind::File {
            let action = decide(i, st, instance);
            match st.files.get(&i.item_id) {
                None => p.changes.added += 1,
                Some(r) if r.placed_sha512 != i.hashes.sha512 => p.changes.updated += 1,
                _ => {}
            }
            if action.needs_download() {
                p.download_bytes += i.size;
            }
            p.files.push((i.clone(), action));
            continue;
        }
        p.total_bytes += i.size;
        wanted_files.insert(i.file_name().to_string());
        let have = st.managed.get(&i.item_id);
        // 無効にして残していたファイルも、同じ版なら取り直さない
        let present = have.or(st.kept.get(&i.item_id)).is_some_and(|h| {
            h.sha512 == i.hashes.sha512
                && managed.join(&h.file_name).exists()
                && h.file_name == i.file_name()
        });
        match have {
            None => p.changes.added += 1,
            Some(h) if h.sha512 != i.hashes.sha512 => p.changes.updated += 1,
            _ => {}
        }
        if !present {
            p.download_bytes += i.size;
            p.download.push(i.clone());
        }
    }
    // 無効にした MOD は、同じ版のファイルが残っていれば残す（取り直さない）
    for i in m.items.iter().filter(|i| kept.contains(&i.item_id)) {
        let have = st.managed.get(&i.item_id).or(st.kept.get(&i.item_id));
        if have.is_some_and(|h| {
            h.sha512 == i.hashes.sha512
                && h.file_name == i.file_name()
                && managed.join(&h.file_name).exists()
        }) {
            wanted_files.insert(i.file_name().to_string());
        }
    }
    for (id, h) in &st.managed {
        let still = m
            .items
            .iter()
            .any(|i| &i.item_id == id && selected.contains(id) && i.kind == ItemKind::Mod);
        if !still {
            p.changes.removed += 1;
        }
        if !wanted_files.contains(&h.file_name) {
            p.delete.push(h.file_name.clone());
        }
    }
    for h in st.kept.values() {
        if !wanted_files.contains(&h.file_name) && !p.delete.contains(&h.file_name) {
            p.delete.push(h.file_name.clone());
        }
    }
    Ok(p)
}

pub(crate) fn unique_name(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("some free name")
}

fn link_or_copy(src: &Path, dst: &Path) -> std::io::Result<()> {
    if std::fs::hard_link(src, dst).is_err() {
        std::fs::copy(src, dst)?;
    }
    Ok(())
}

fn sha512_of(path: &Path) -> std::io::Result<String> {
    Ok(es_core::Hashes::of(&std::fs::read(path)?).sha512)
}

/// 取得 → user/ への移動 → 不要分の削除 → mods/ の組み立て → state.json の保存
#[allow(clippy::too_many_arguments)]
pub async fn apply(
    plan: &SyncPlan,
    m: &Manifest,
    selected: &BTreeSet<ItemId>,
    kept: &BTreeSet<ItemId>,
    gw: &GatewayClient,
    instance: &Path,
    lookup: &HashMap<String, Version>,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<State> {
    let meta = state::meta_dir(instance);
    let managed = state::managed_dir(instance);
    let user = state::user_dir(instance);
    let mods = state::mods_dir(instance);
    let staging = meta.join("staging");
    for d in [&managed, &user, &mods] {
        std::fs::create_dir_all(d)?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;

    // 1. すべて staging に取る。1 つでも失敗したら何も変えない
    let mut done = 0;
    let files_total = plan.download.len()
        + plan
            .files
            .iter()
            .filter(|(_, a)| a.needs_download())
            .count();
    let mut files_done = 0;
    let report = |file: &str, done: u64, files_done: usize| {
        progress(Progress::Download {
            file: file.to_string(),
            done,
            total: plan.download_bytes,
            files_done,
            files_total,
        })
    };
    for i in &plan.download {
        report(i.file_name(), done, files_done);
        let url = match &i.download {
            es_core::Download::Url(u) => u.clone(),
            es_core::Download::GatewayFile(_) => {
                return Err(Error::InvalidManifest(format!("{} has no URL", i.item_id)));
            }
        };
        let base = done;
        if let Err(e) = gw
            .download_with(&url, &i.hashes, &staging.join(i.file_name()), &|n| {
                report(i.file_name(), base + n, files_done)
            })
            .await
        {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e.into());
        }
        done += i.size;
        files_done += 1;
    }
    let file_staging = meta.join("staging-files");
    let _ = std::fs::remove_dir_all(&file_staging);
    std::fs::create_dir_all(&file_staging)?;
    for (i, action) in plan.files.iter().filter(|(_, a)| a.needs_download()) {
        let _ = action;
        report(&i.path, done, files_done);
        let es_core::Download::Url(url) = &i.download else {
            return Err(Error::InvalidManifest(format!("{} has no URL", i.item_id)));
        };
        let base = done;
        if let Err(e) = gw
            .download_with(url, &i.hashes, &file_staging.join(&i.hashes.sha512), &|n| {
                report(&i.path, base + n, files_done)
            })
            .await
        {
            let _ = std::fs::remove_dir_all(&staging);
            let _ = std::fs::remove_dir_all(&file_staging);
            return Err(e.into());
        }
        done += i.size;
        files_done += 1;
    }
    progress(Progress::Assemble);
    // 3. 取ったものを managed/ に移し、不要なものを消す
    for i in &plan.download {
        std::fs::rename(staging.join(i.file_name()), managed.join(i.file_name()))?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    for name in &plan.delete {
        let _ = std::fs::remove_file(managed.join(name));
    }
    assemble(instance, m, selected, kept, lookup)?;
    let st = apply_files(instance, m, selected, plan, &file_staging);
    let _ = std::fs::remove_dir_all(&file_staging);
    st
}

fn write_atomic(dest: &Path, src: &Path) -> std::io::Result<()> {
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = dest.with_file_name(format!(
        ".{}.end-ship-tmp",
        dest.file_name().unwrap_or_default().to_string_lossy()
    ));
    std::fs::copy(src, &tmp)?;
    std::fs::rename(tmp, dest)
}

/// 配布ファイルを置き、state.json の files と conflicts を更新する
fn apply_files(
    instance: &Path,
    m: &Manifest,
    selected: &BTreeSet<ItemId>,
    plan: &SyncPlan,
    staged: &Path,
) -> Result<State> {
    let mut st = State::load(instance)?;
    let game = state::game_dir(instance);
    let base = state::base_dir(instance);
    for (i, action) in &plan.files {
        let abs = game.join(&i.path);
        let incoming = staged.join(&i.hashes.sha512);
        let policy = i
            .file
            .as_ref()
            .map(|f| f.policy)
            .unwrap_or(es_core::SyncPolicy::Once);
        let entry = |deleted: bool| crate::state::FileEntry {
            path: i.path.clone(),
            policy,
            placed_sha512: i.hashes.sha512.clone(),
            base: format!(".end-ship/base/{}", i.path),
            deleted_by_user: deleted,
        };
        st.conflicts.retain(|c| c.item_id != i.item_id);
        // 同じパスの古い記録（別の item_id）を新しい item_id に付け替える
        if !st.files.contains_key(&i.item_id)
            && let Some(old) = st
                .files
                .iter()
                .find(|(_, f)| f.path == i.path)
                .map(|(k, _)| k.clone())
        {
            let rec = st.files.remove(&old).expect("found");
            st.files.insert(i.item_id.clone(), rec);
        }
        match action {
            FileAction::Place | FileAction::Overwrite => {
                if *action == FileAction::Overwrite && abs.exists() {
                    write_atomic(&state::overwritten_dir(instance).join(&i.path), &abs)?;
                }
                write_atomic(&abs, &incoming)?;
                write_atomic(&base.join(&i.path), &incoming)?;
                st.files.insert(i.item_id.clone(), entry(false));
            }
            FileAction::Record => {
                write_atomic(&base.join(&i.path), &abs)?;
                st.files.insert(i.item_id.clone(), entry(false));
            }
            FileAction::MarkDeleted => {
                let mut e = st
                    .files
                    .get(&i.item_id)
                    .cloned()
                    .unwrap_or_else(|| entry(true));
                e.deleted_by_user = true;
                st.files.insert(i.item_id.clone(), e);
            }
            FileAction::Conflict => {
                write_atomic(&state::incoming_dir(instance).join(&i.path), &incoming)?;
                st.conflicts.push(crate::state::ConflictEntry {
                    item_id: i.item_id.clone(),
                    path: i.path.clone(),
                    incoming_sha512: i.hashes.sha512.clone(),
                });
            }
            FileAction::Keep => {}
        }
    }
    // 配布されなくなったファイルはそのまま残し、記録も残す（また配られたときに判断を引き継ぐ）
    let still: BTreeSet<&ItemId> = m
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::File && selected.contains(&i.item_id))
        .map(|i| &i.item_id)
        .collect();
    st.conflicts.retain(|c| still.contains(&c.item_id));
    st.save(instance)?;
    Ok(st)
}

/// mods/ を組み立て直す（取得は済んでいる前提）。ユーザ MOD を追加・削除したあとにも使う
pub fn assemble(
    instance: &Path,
    m: &Manifest,
    selected: &BTreeSet<ItemId>,
    kept: &BTreeSet<ItemId>,
    lookup: &HashMap<String, Version>,
) -> Result<State> {
    let managed = state::managed_dir(instance);
    let user = state::user_dir(instance);
    let mods = state::mods_dir(instance);
    for d in [&managed, &user, &mods] {
        std::fs::create_dir_all(d)?;
    }
    let mut st = State::load(instance)?;
    // 2. 記録に無い mods/ のファイルは、ユーザが置いたものとして user/ に移す
    let ours: BTreeSet<&String> = st.mods_dir.iter().collect();
    let managed_sha: BTreeMap<&str, &str> = st
        .managed
        .values()
        .map(|m| (m.file_name.as_str(), m.sha512.as_str()))
        .collect();
    for e in std::fs::read_dir(&mods)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !e.path().is_file() || ours.contains(&name) {
            continue;
        }
        // 記録する前に落ちた場合など、Gateway 管理の MOD と同じ中身なら自分のものとして扱う
        if managed_sha
            .get(name.as_str())
            .is_some_and(|sha| sha512_of(&e.path()).is_ok_and(|h| h == *sha))
        {
            std::fs::remove_file(e.path())?;
            continue;
        }
        let dest = unique_name(&user, &name);
        std::fs::rename(e.path(), &dest)?;
    }
    // 無効にした MOD のうち、同じ版のファイルが managed/ に残っているものを記録する（リンクはしない）
    let had: BTreeMap<&ItemId, &ManagedEntry> = st.managed.iter().chain(st.kept.iter()).collect();
    let new_kept: BTreeMap<ItemId, ManagedEntry> = m
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Mod && kept.contains(&i.item_id))
        .filter(|i| {
            had.get(&i.item_id).is_some_and(|h| {
                h.sha512 == i.hashes.sha512
                    && h.file_name == i.file_name()
                    && managed.join(&h.file_name).exists()
            })
        })
        .map(|i| {
            (
                i.item_id.clone(),
                ManagedEntry {
                    file_name: i.file_name().to_string(),
                    sha512: i.hashes.sha512.clone(),
                },
            )
        })
        .collect();
    st.kept = new_kept;
    // まだ取っていない任意 MOD（インストールの予約）はリンクしない。次の同期で取る。
    // 必須 MOD のファイルが無いときは、黙って外さずにリンクで失敗させる
    st.managed = m
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Mod && selected.contains(&i.item_id))
        .filter(|i| i.requirement == Requirement::Required || managed.join(i.file_name()).exists())
        .map(|i| {
            (
                i.item_id.clone(),
                ManagedEntry {
                    file_name: i.file_name().to_string(),
                    sha512: i.hashes.sha512.clone(),
                },
            )
        })
        .collect();

    refresh_user(&mut st, &user)?;
    crate::usermods::check(&mut st, m, selected, lookup, &user);

    // 5. mods/ を組み立て直す。途中で落ちても次回に自分のものと分かるよう、先に記録する
    let mut planned: BTreeSet<String> = st.mods_dir.iter().cloned().collect();
    planned.extend(st.managed.values().map(|e| e.file_name.clone()));
    planned.extend(
        st.user
            .iter()
            .filter(|(_, u)| u.enabled)
            .map(|(n, _)| n.clone()),
    );
    let previous = std::mem::replace(&mut st.mods_dir, planned.into_iter().collect());
    st.save(instance)?;
    for name in &previous {
        match std::fs::remove_file(mods.join(name)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let mut built = Vec::new();
    for e in st.managed.values() {
        link_or_copy(&managed.join(&e.file_name), &mods.join(&e.file_name))?;
        built.push(e.file_name.clone());
    }
    for (name, u) in &st.user {
        if u.enabled && !built.contains(name) {
            link_or_copy(&user.join(name), &mods.join(name))?;
            built.push(name.clone());
        }
    }
    built.sort();
    st.mods_dir = built;
    st.revision = m.revision;
    st.save(instance)?;
    save_manifest(instance, m)?;
    Ok(st)
}

/// 前回同期したリビジョンからの変更の数。何も取らずに数える。
pub fn changes_since(
    m: &Manifest,
    selected: &BTreeSet<ItemId>,
    st: &State,
    instance: &Path,
) -> Result<Changes> {
    Ok(plan(m, selected, &BTreeSet::new(), st, instance)?.changes)
}

/// 最後に同期したマニフェスト（ユーザ MOD の確認をやり直すときに使う）
pub fn save_manifest(instance: &Path, m: &Manifest) -> Result<()> {
    let p = state::meta_dir(instance).join("manifest.json");
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(m).expect("json"))?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

pub fn load_manifest(instance: &Path) -> Result<Option<Manifest>> {
    match std::fs::read(state::meta_dir(instance).join("manifest.json")) {
        Ok(b) => Ok(Some(
            serde_json::from_slice(&b).map_err(|e| Error::InvalidManifest(e.to_string()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// user/ の記録を実際のファイルに合わせる（検査はしない）
pub fn refresh_user(st: &mut State, user: &Path) -> Result<()> {
    std::fs::create_dir_all(user)?;
    let mut users = BTreeMap::new();
    for e in std::fs::read_dir(user)?.flatten() {
        if !e.path().is_file() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let sha = sha512_of(&e.path())?;
        let prev = st.user.get(&name).filter(|u| u.sha512 == sha).cloned();
        let entry = prev.unwrap_or_else(|| UserEntry {
            mod_id: std::fs::read(e.path())
                .ok()
                .and_then(|b| es_jar::parse_jar(&b).ok())
                .map(|j| j.mod_id),
            sha512: sha,
            enabled: true,
            disabled_reason: None,
            override_: false,
            disabled_by_user: false,
        });
        users.insert(name, entry);
    }
    st.user = users;
    Ok(())
}
