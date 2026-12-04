//! 構成の変更: 操作 → entries → 解決 → プレビュー → 書き込みとリビジョン。
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use es_api::admin::*;
use es_core::*;
use es_resolver::{Entry, ResolveRequest, resolve};

use crate::app::App;
use crate::db::{self, EntryRow};
use crate::error::{Error, Result};
use crate::{install, store};

/// Modrinth の URL / slug / ID から、問い合わせに使う文字列を取り出す。
pub fn parse_project_ref(s: &str) -> String {
    let s = s.trim();
    if let Some(pos) = s.find("modrinth.com/") {
        let rest = &s[pos + "modrinth.com/".len()..];
        let mut parts = rest.split(['/', '?', '#']).filter(|p| !p.is_empty());
        let _kind = parts.next();
        if let Some(slug) = parts.next() {
            return slug.to_string();
        }
    }
    s.to_string()
}

fn entry_item_id(e: &EntryRow) -> ItemId {
    match (&e.source[..], &e.project_id) {
        ("modrinth", Some(p)) => ItemId::modrinth(p),
        _ => ItemId::custom(&e.id),
    }
}

fn new_entry_id() -> String {
    format!("e_{}", ulid::Ulid::new())
}

fn brief(i: &Item) -> ItemBrief {
    ItemBrief {
        item_id: i.item_id.clone(),
        title: i.title.clone(),
        version: version_of(i),
        reason: i.reason,
        requirement: i.requirement,
        server: i.kind == ItemKind::Mod && i.env().server != EnvSupport::Unsupported,
        client: i.env().client != EnvSupport::Unsupported,
    }
}

fn version_of(i: &Item) -> String {
    i.mod_info
        .as_ref()
        .map(|m| m.version.version_number.clone())
        .unwrap_or_else(|| i.hashes.sha512[..8.min(i.hashes.sha512.len())].to_string())
}

pub fn preview(prev: Option<&Lockfile>, next: &Lockfile) -> Preview {
    let empty = Vec::new();
    let prev_items = prev.map(|l| &l.items).unwrap_or(&empty);
    let old: BTreeMap<&ItemId, &Item> = prev_items.iter().map(|i| (&i.item_id, i)).collect();
    let new: BTreeMap<&ItemId, &Item> = next.items.iter().map(|i| (&i.item_id, i)).collect();
    let mut p = Preview {
        from_revision: prev.map(|l| l.revision),
        target_changed: prev.is_some_and(|l| l.target != next.target),
        ..Default::default()
    };
    for (id, n) in &new {
        match old.get(id) {
            None => p.added.push(brief(n)),
            Some(o) if o.hashes.sha512 != n.hashes.sha512 => p.updated.push(ItemChange {
                item_id: (*id).clone(),
                title: n.title.clone(),
                from: version_of(o),
                to: version_of(n),
            }),
            Some(o)
                if o.requirement != n.requirement
                    || o.tags != n.tags
                    || o.comment != n.comment
                    || o.env() != n.env() =>
            {
                p.modified.push(brief(n))
            }
            _ => {}
        }
    }
    for (id, o) in &old {
        if !new.contains_key(id) {
            p.removed.push(brief(o));
        }
    }
    p
}

impl<S: ModSource + 'static> App<S> {
    pub async fn change(&self, id: &str, req: ChangeRequest) -> Result<ChangeResponse> {
        let _g = self.change_lock.lock().await;
        let server = self.server(id).await?;
        let id2 = id.to_string();
        let (mut entries, latest) = self
            .db
            .call(move |c| Ok((db::entries::list(c, &id2)?, db::revisions::latest(c, &id2)?)))
            .await?;
        let prev = latest.map(|r| r.lock);
        let mut target = prev
            .as_ref()
            .map(|l| l.target.clone())
            .unwrap_or(server.target.clone());
        let mut rollback: Option<Lockfile> = None;
        if req.ops.len() > 1
            && req
                .ops
                .iter()
                .any(|o| matches!(o, ChangeOp::Rollback { .. }))
        {
            return Err(Error::bad_request(
                "invalid_ops",
                "rollback cannot be combined with other operations",
            ));
        }

        // 取り込んだ管理外のファイル（mods/ からの相対パスとハッシュ）
        let mut adopted: Vec<(String, String)> = Vec::new();
        // 固定を外して解決し直す Modrinth のプロジェクト（None は更新しない）
        let mut unlock: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for op in req.ops.clone() {
            match op {
                ChangeOp::Update { item_ids } => {
                    let all: Vec<ItemId> = prev
                        .iter()
                        .flat_map(|l| l.items.iter())
                        .map(|i| i.item_id.clone())
                        .collect();
                    for id in item_ids.unwrap_or(all) {
                        let Some(p) = id.modrinth_project() else {
                            continue;
                        };
                        unlock.insert(p.to_string());
                        if let Some(e) = entries
                            .iter_mut()
                            .find(|e| e.project_id.as_deref() == Some(p))
                        {
                            e.pinned_version = None;
                        }
                    }
                }
                ChangeOp::Import { file, r#as } => {
                    let name = crate::custom::sanitize_name(&file)
                        .filter(|n| n == &file)
                        .ok_or_else(|| {
                            Error::bad_request(
                                "invalid_file",
                                format!("{file:?} is not a file in mods/"),
                            )
                        })?;
                    let abs = PathBuf::from(&server.dir).join("mods").join(&name);
                    let bytes = std::fs::read(&abs).map_err(|_| {
                        Error::not_found("file_not_found", format!("mods/{name} not found"))
                    })?;
                    let sha = Hashes::of(&bytes).sha512;
                    match r#as {
                        es_api::admin::ImportAs::Modrinth => {
                            let found = self
                                .source
                                .versions_by_sha512(std::slice::from_ref(&sha))
                                .await
                                .map_err(|e| {
                                    Error::new(502, "source_unavailable", e.to_string())
                                })?;
                            let v = found.get(&sha).ok_or_else(|| {
                                Error::not_found(
                                    "not_on_modrinth",
                                    format!("{name} was not found on Modrinth"),
                                )
                            })?;
                            if entries
                                .iter()
                                .any(|e| e.project_id.as_deref() == Some(&v.project_id))
                            {
                                return Err(Error::conflict(
                                    "already_added",
                                    format!("{name} is already added"),
                                ));
                            }
                            // 置かれている jar の版に固定する
                            let mut e = EntryRow::modrinth(
                                &new_entry_id(),
                                &v.project_id,
                                Requirement::Required,
                            );
                            e.pinned_version = Some(v.id.clone());
                            entries.push(e);
                        }
                        kind => {
                            let up = self.upload(&name, bytes).await?;
                            if entries
                                .iter()
                                .any(|e| e.current_sha512.as_deref() == Some(&up.sha512))
                            {
                                return Err(Error::conflict(
                                    "already_added",
                                    format!("{name} is already added"),
                                ));
                            }
                            let mut e =
                                EntryRow::modrinth(&new_entry_id(), "", Requirement::Required);
                            e.source = "custom".into();
                            e.project_id = None;
                            e.current_sha512 = Some(up.sha512);
                            if kind == es_api::admin::ImportAs::ServerOnly {
                                e.env_override = Some(Env {
                                    client: EnvSupport::Unsupported,
                                    server: EnvSupport::Required,
                                });
                            }
                            entries.push(e);
                        }
                    }
                    adopted.push((format!("mods/{name}"), sha));
                }
                ChangeOp::AddModrinth {
                    project,
                    requirement,
                    tags,
                    comment,
                } => {
                    let r = parse_project_ref(&project);
                    let p = match self.source.project(&r).await {
                        Ok(p) => p,
                        Err(SourceError::NotFound(_)) => {
                            return Err(Error::not_found(
                                "project_not_found",
                                format!("Modrinth project {r} not found"),
                            ));
                        }
                        Err(e) => return Err(Error::new(502, "source_unavailable", e.to_string())),
                    };
                    if entries
                        .iter()
                        .any(|e| e.project_id.as_deref() == Some(&p.id))
                    {
                        return Err(Error::conflict(
                            "already_added",
                            format!("{} is already added", p.title),
                        ));
                    }
                    let mut e = EntryRow::modrinth(&new_entry_id(), &p.id, requirement);
                    e.tags = tags;
                    e.comment = comment.filter(|c| !c.trim().is_empty());
                    entries.push(e);
                }
                ChangeOp::AddCustom {
                    sha512,
                    requirement,
                    tags,
                    comment,
                    env,
                } => {
                    let sha = sha512.clone();
                    if self
                        .db
                        .call(move |c| db::custom::get(c, &sha))
                        .await?
                        .is_none()
                    {
                        return Err(Error::not_found("file_not_found", "upload the file first"));
                    }
                    if entries
                        .iter()
                        .any(|e| e.current_sha512.as_deref() == Some(&sha512))
                    {
                        return Err(Error::conflict(
                            "already_added",
                            "this file is already added",
                        ));
                    }
                    let mut e = EntryRow::modrinth(&new_entry_id(), "", requirement);
                    e.source = "custom".into();
                    e.project_id = None;
                    e.current_sha512 = Some(sha512);
                    e.env_override = env;
                    e.tags = tags;
                    e.comment = comment.filter(|c| !c.trim().is_empty());
                    entries.push(e);
                }
                ChangeOp::AddFile {
                    sha512,
                    path,
                    policy,
                    requirement,
                } => {
                    validate_item_path(ItemKind::File, &path)
                        .map_err(|e| Error::bad_request("invalid_path", e.to_string()))?;
                    let sha = sha512.clone();
                    if self
                        .db
                        .call(move |c| db::custom::get(c, &sha))
                        .await?
                        .is_none()
                    {
                        return Err(Error::not_found("file_not_found", "upload the file first"));
                    }
                    let policy_s = if policy == SyncPolicy::Always {
                        "always"
                    } else {
                        "once"
                    };
                    // 同じパスはその登録の中身を差し替える（item_id を変えず、End Ship の記録を引き継ぐ）
                    if let Some(e) = entries.iter_mut().find(|e| {
                        e.kind == "file" && e.folder_path.as_deref() == Some(path.as_str())
                    }) {
                        e.current_sha512 = Some(sha512);
                        e.policy = Some(policy_s.into());
                        e.requirement = requirement;
                        continue;
                    }
                    // ファイルとフォルダが重なるパスは受け付けない
                    let overlaps = entries
                        .iter()
                        .filter(|e| e.kind == "file")
                        .filter_map(|e| e.folder_path.as_deref())
                        .any(|other| {
                            path.starts_with(&format!("{other}/"))
                                || other.starts_with(&format!("{path}/"))
                        });
                    if overlaps {
                        return Err(Error::bad_request(
                            "invalid_path",
                            format!("{path} overlaps another distributed file"),
                        ));
                    }
                    let mut e = EntryRow::modrinth(&new_entry_id(), "", requirement);
                    e.kind = "file".into();
                    e.source = "custom".into();
                    e.project_id = None;
                    e.current_sha512 = Some(sha512);
                    e.folder_path = Some(path);
                    e.policy = Some(
                        if policy == SyncPolicy::Always {
                            "always"
                        } else {
                            "once"
                        }
                        .into(),
                    );
                    entries.push(e);
                }
                ChangeOp::Remove { item_id } => {
                    let pos = self.find_entry(&entries, prev.as_ref(), &item_id)?;
                    entries.remove(pos);
                }
                ChangeOp::Set {
                    item_id,
                    requirement,
                    tags,
                    comment,
                } => {
                    let pos = self.find_entry(&entries, prev.as_ref(), &item_id)?;
                    let e = &mut entries[pos];
                    if let Some(r) = requirement {
                        e.requirement = r;
                    }
                    if let Some(t) = tags {
                        e.tags = t;
                    }
                    if let Some(c) = comment {
                        e.comment = c.filter(|c| !c.trim().is_empty());
                    }
                }
                ChangeOp::Retarget {
                    mc_version,
                    loader_version,
                } => {
                    target.mc_version = mc_version;
                    target.loader_version = loader_version;
                }
                ChangeOp::Rollback { revision } => {
                    let id2 = id.to_string();
                    let old = self
                        .db
                        .call(move |c| db::revisions::get(c, &id2, revision))
                        .await?
                        .ok_or_else(|| {
                            Error::not_found(
                                "revision_not_found",
                                format!("revision {revision} not found"),
                            )
                        })?;
                    entries = entries_from_lock(&old.lock, &entries);
                    target = old.lock.target.clone();
                    rollback = Some(old.lock);
                }
            }
        }

        let mut next = match rollback {
            Some(l) => Lockfile {
                target: target.clone(),
                ..l
            },
            None => {
                let locked: BTreeMap<String, String> = prev
                    .iter()
                    .flat_map(|l| l.items.iter())
                    .filter_map(|i| {
                        let p = i.item_id.modrinth_project()?;
                        let v = i.mod_info.as_ref()?.version.modrinth_version_id.clone()?;
                        Some((p.to_string(), v))
                    })
                    .filter(|(p, _)| !unlock.contains(p))
                    .collect();
                let rentries = entries
                    .iter()
                    .filter(|e| e.source == "modrinth")
                    .map(|e| Entry::Modrinth {
                        project: e.project_id.clone().unwrap_or_default(),
                        pinned_version: e.pinned_version.clone(),
                        requirement: e.requirement,
                        tags: e.tags.clone(),
                        comment: e.comment.clone(),
                        env_override: e.env_override,
                    })
                    .collect::<Vec<_>>();
                let mut rentries = rentries;
                for e in entries.iter().filter(|e| e.source == "custom") {
                    let sha = e.current_sha512.clone().unwrap_or_default();
                    let f = self
                        .db
                        .call(move |c| db::custom::get(c, &sha))
                        .await?
                        .ok_or_else(|| {
                            Error::internal(format!("custom file of {} is missing", e.id))
                        })?;
                    rentries.push(Entry::Item(Box::new(crate::custom::custom_item(e, &f))));
                }
                let items = resolve(
                    &self.source,
                    &ResolveRequest {
                        target: target.clone(),
                        entries: rentries,
                        locked,
                    },
                )
                .await?;
                Lockfile {
                    format_version: FORMAT_VERSION,
                    revision: 0,
                    target: target.clone(),
                    items,
                }
            }
        };

        // jar を取得して mod_id を埋める
        let mut sources: BTreeMap<String, PathBuf> = BTreeMap::new();
        for item in next.items.iter_mut().filter(|i| i.kind == ItemKind::Mod) {
            let path = match &item.download {
                Download::Url(u) => {
                    store::fetch_jar(&self.http, &self.data, u, &item.hashes).await?
                }
                Download::GatewayFile(sha) => self.data.stored_file(sha),
            };
            if let Some(m) = item.mod_info.as_mut()
                && m.mod_id.is_none()
                && let Ok(bytes) = std::fs::read(&path)
                && let Ok(meta) = es_jar::parse_jar(&bytes)
            {
                m.mod_id = Some(meta.mod_id);
            }
            sources.insert(item.hashes.sha512.clone(), path);
        }
        check_items(&next.items).map_err(es_resolver::ResolveError::Conflicts)?;

        let pv = preview(prev.as_ref(), &next);
        if req.dry_run {
            return Ok(ChangeResponse {
                preview: pv,
                revision: None,
                published: false,
            });
        }

        let dir = PathBuf::from(&server.dir);
        let id2 = id.to_string();
        let installed: Vec<_> = self
            .db
            .call(move |c| db::installed::list(c, &id2))
            .await?
            .into_iter()
            // 取り込んだファイルは、Gateway が置いたものとして扱い直す
            .filter(|r| !adopted.iter().any(|(p, _)| p == &r.path))
            .collect();
        let desired: Vec<(&Item, PathBuf)> = install::server_items(&next.items)
            .into_iter()
            .map(|i| (i, sources[&i.hashes.sha512].clone()))
            .collect();
        let mut plan = install::plan(&dir, &installed, &desired)?;
        plan.adopt(&adopted, &desired);

        // ファイルを書いてから、DB を 1 つのトランザクションで更新する
        let applied = install::apply(&dir, plan)?;
        let mut rows = applied.rows();

        let note = note_for(&req.ops);
        let (lock, publish, ents, t, id2) = (
            next.clone(),
            req.publish,
            entries.clone(),
            target.clone(),
            id.to_string(),
        );
        let rev = self
            .db
            .call(move |c| {
                let tx = c.transaction()?;
                db::revisions::delete_written(&tx, &id2)?;
                let n = db::revisions::insert(
                    &tx,
                    &id2,
                    &lock,
                    if publish { "published" } else { "written" },
                    Some(&note),
                )?;
                db::entries::replace_all(&tx, &id2, &ents)?;
                for r in &mut rows {
                    r.revision = n;
                }
                db::installed::replace_all(&tx, &id2, &rows)?;
                let mut s = db::servers::get(&tx, &id2)?.expect("exists");
                s.target = t;
                db::servers::update(&tx, &s)?;
                tx.commit()?;
                Ok(n)
            })
            .await;
        let rev = match rev {
            Ok(n) => {
                applied.finish();
                n
            }
            Err(e) => {
                applied.undo();
                return Err(e.into());
            }
        };
        let _ = self.gc_custom_files().await;
        Ok(ChangeResponse {
            preview: pv,
            revision: Some(rev),
            published: req.publish,
        })
    }

    fn find_entry(
        &self,
        entries: &[EntryRow],
        prev: Option<&Lockfile>,
        item_id: &ItemId,
    ) -> Result<usize> {
        if let Some(pos) = entries.iter().position(|e| &entry_item_id(e) == item_id) {
            return Ok(pos);
        }
        if prev.is_some_and(|l| l.items.iter().any(|i| &i.item_id == item_id)) {
            return Err(Error::conflict(
                "not_explicit",
                format!("{item_id} was installed as a dependency; remove the mod that needs it"),
            ));
        }
        Err(Error::not_found(
            "item_not_found",
            format!("{item_id} is not in this gateway"),
        ))
    }

    /// 公開済みのリビジョンから、書き込み済みのリビジョンまでの変更。書き込み済みが無ければ空
    pub async fn pending(&self, id: &str) -> Result<Preview> {
        self.server(id).await?;
        let id2 = id.to_string();
        let (latest, published) = self
            .db
            .call(move |c| {
                Ok((
                    db::revisions::latest(c, &id2)?,
                    db::revisions::latest_published(c, &id2)?,
                ))
            })
            .await?;
        Ok(match latest.filter(|r| r.state == "written") {
            Some(w) => preview(published.as_ref().map(|p| &p.lock), &w.lock),
            None => Preview::default(),
        })
    }

    pub async fn publish(&self, id: &str) -> Result<u64> {
        let _g = self.change_lock.lock().await;
        self.server(id).await?;
        let id2 = id.to_string();
        let latest = self
            .db
            .call(move |c| db::revisions::latest(c, &id2))
            .await?;
        let rev = latest
            .filter(|r| r.state == "written")
            .ok_or_else(|| {
                Error::conflict(
                    "nothing_to_publish",
                    "there is no written revision to publish",
                )
            })?
            .revision;
        let id2 = id.to_string();
        self.db
            .call(move |c| db::revisions::set_state(c, &id2, rev, "published"))
            .await?;
        Ok(rev)
    }

    /// 未公開のリビジョンを捨て、サーバの `mods/` を公開済みの構成に戻す。
    pub async fn discard(&self, id: &str) -> Result<u64> {
        let _g = self.change_lock.lock().await;
        let server = self.server(id).await?;
        let id2 = id.to_string();
        let latest = self
            .db
            .call(move |c| db::revisions::latest(c, &id2))
            .await?;
        if latest.is_none_or(|r| r.state != "written") {
            return Err(Error::conflict(
                "nothing_to_discard",
                "there is no written revision to discard",
            ));
        }
        let published = self.published(id).await?;
        let mut paths = BTreeMap::new();
        for i in install::server_items(&published.lock.items) {
            let p = match &i.download {
                Download::Url(u) => store::fetch_jar(&self.http, &self.data, u, &i.hashes).await?,
                Download::GatewayFile(sha) => self.data.stored_file(sha),
            };
            paths.insert(i.hashes.sha512.clone(), p);
        }
        let dir = PathBuf::from(&server.dir);
        let id2 = id.to_string();
        let installed = self.db.call(move |c| db::installed::list(c, &id2)).await?;
        let desired: Vec<(&Item, PathBuf)> = install::server_items(&published.lock.items)
            .into_iter()
            .map(|i| (i, paths[&i.hashes.sha512].clone()))
            .collect();
        let plan = install::plan(&dir, &installed, &desired)?;
        let applied = install::apply(Path::new(&dir), plan)?;
        let mut rows = applied.rows();
        for r in &mut rows {
            r.revision = published.revision;
        }
        let id3 = id.to_string();
        let current = self.db.call(move |c| db::entries::list(c, &id3)).await?;
        let ents = entries_from_lock(&published.lock, &current);
        let id2 = id.to_string();
        let t = published.lock.target.clone();
        let r = self
            .db
            .call(move |c| {
                let tx = c.transaction()?;
                db::revisions::delete_written(&tx, &id2)?;
                db::installed::replace_all(&tx, &id2, &rows)?;
                db::entries::replace_all(&tx, &id2, &ents)?;
                let mut s = db::servers::get(&tx, &id2)?.expect("exists");
                s.target = t;
                db::servers::update(&tx, &s)?;
                tx.commit()?;
                Ok(())
            })
            .await;
        match r {
            Ok(()) => applied.finish(),
            Err(e) => {
                applied.undo();
                return Err(e.into());
            }
        }
        Ok(published.revision)
    }
}

/// ロックファイルの明示的な項目から entries を作り直す。既存の entry があればその ID と固定を引き継ぐ。
fn entries_from_lock(lock: &Lockfile, current: &[EntryRow]) -> Vec<EntryRow> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for i in lock
        .items
        .iter()
        .filter(|i| i.reason == InstallReason::Explicit)
    {
        if !seen.insert(i.item_id.clone()) {
            continue;
        }
        let existing = current.iter().find(|e| entry_item_id(e) == i.item_id);
        let mut e = match (i.item_id.modrinth_project(), existing) {
            (_, Some(e)) => e.clone(),
            (Some(p), None) => EntryRow::modrinth(&new_entry_id(), p, i.requirement),
            (None, None) => {
                let id = i
                    .item_id
                    .as_str()
                    .strip_prefix("custom:")
                    .unwrap_or(i.item_id.as_str())
                    .to_string();
                EntryRow {
                    id,
                    kind: if i.kind == ItemKind::Mod {
                        "mod".into()
                    } else {
                        "file".into()
                    },
                    source: "custom".into(),
                    project_id: None,
                    pinned_version: None,
                    current_sha512: Some(i.hashes.sha512.clone()),
                    folder_path: (i.kind == ItemKind::File).then(|| i.path.clone()),
                    requirement: i.requirement,
                    env_override: Some(i.env()),
                    policy: i.file.as_ref().map(|f| {
                        if f.policy == SyncPolicy::Always {
                            "always".into()
                        } else {
                            "once".into()
                        }
                    }),
                    tags: vec![],
                    comment: None,
                }
            }
        };
        e.requirement = i.requirement;
        e.tags = i.tags.clone();
        e.comment = i.comment.clone();
        out.push(e);
    }
    out
}

fn note_for(ops: &[ChangeOp]) -> String {
    ops.iter()
        .map(|o| match o {
            ChangeOp::AddModrinth { project, .. } => format!("add {project}"),
            ChangeOp::Remove { item_id } => format!("remove {item_id}"),
            ChangeOp::Set { item_id, .. } => format!("set {item_id}"),
            ChangeOp::Retarget {
                mc_version,
                loader_version,
            } => format!("retarget {mc_version} / {loader_version}"),
            ChangeOp::Rollback { revision } => format!("rollback to {revision}"),
            ChangeOp::Import { file, .. } => format!("import {file}"),
            ChangeOp::AddFile { path, .. } => format!("add file {path}"),
            ChangeOp::Update { item_ids: None } => "update all".to_string(),
            ChangeOp::Update {
                item_ids: Some(ids),
            } => format!(
                "update {}",
                ids.iter().map(|i| i.as_str()).collect::<Vec<_>>().join(" ")
            ),
            ChangeOp::AddCustom { sha512, .. } => {
                format!("add custom {}", &sha512[..12.min(sha512.len())])
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
