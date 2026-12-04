//! launch の流れ
use std::collections::{BTreeMap, BTreeSet};

use es_api::public::GatewayProfile;
use es_core::{ItemId, Manifest};

use crate::client::Client;
use crate::db::{self, Choice, ProfileRow};
use crate::error::{Error, Result};
use crate::gateway::{GatewayClient, GatewayError};
use crate::prism::{self, LaunchBackend};
use crate::state::State;
use crate::sync::{self, Changes, Progress, SyncPlan};

#[derive(Debug, Clone, Copy, Default)]
pub struct LaunchOptions {
    /// Gateway に接続せず、前回同期した状態で起動する
    pub offline: bool,
    /// 同期を確認せずに起動する（不具合調査用）
    pub no_sync: bool,
}

/// ユーザ MOD の照合結果の 1 件（`.end-ship/modrinth-lookup.json`）
#[derive(serde::Serialize, serde::Deserialize)]
struct LookupEntry {
    /// 照合した時刻（UNIX 秒）
    checked_at: u64,
    /// Modrinth の版。見つからなければ None
    version: Option<es_core::Version>,
}

/// 同期で取得した Java の引数の推奨が、前回から変わったこと（空は「推奨なし」）
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct JvmArgsChange {
    pub from: String,
    pub to: String,
}

/// 推奨・上書き・実際に書く値と、推奨との差分
#[derive(Debug, Clone, serde::Serialize)]
pub struct JvmArgsView {
    pub recommended: String,
    pub override_value: Option<String>,
    pub effective: String,
    pub diff: Vec<es_core::jvm_args::Edit>,
}

impl From<&ProfileRow> for JvmArgsView {
    fn from(p: &ProfileRow) -> Self {
        let recommended = p.jvm_args_recommended.clone().unwrap_or_default();
        let effective = p.effective_jvm_args().to_string();
        JvmArgsView {
            diff: es_core::jvm_args::diff(&recommended, &effective),
            recommended,
            override_value: p.jvm_args_override.clone(),
            effective,
        }
    }
}

pub struct RemoteStatus {
    pub profile: GatewayProfile,
    pub changes: Changes,
    /// 最新のマニフェスト（一覧の数の `*` に使う）
    pub manifest: Manifest,
}

pub struct Status {
    pub profile: ProfileRow,
    pub remote: std::result::Result<RemoteStatus, GatewayError>,
    /// 0 は未同期
    pub local_revision: u64,
}

pub struct Prepared {
    pub profile: ProfileRow,
    pub gateway: GatewayClient,
    pub remote: GatewayProfile,
    pub manifest: Manifest,
    pub selected: BTreeSet<ItemId>,
    /// 無効にした任意 MOD とその依存先（ファイルを残す）
    pub kept: BTreeSet<ItemId>,
    pub plan: SyncPlan,
    pub state: State,
    pub jvm_args_change: Option<JvmArgsChange>,
}

#[derive(Debug, Default)]
pub struct LaunchOutcome {
    /// Gateway に接続できず、前回同期した状態で起動した
    pub offline_fallback: bool,
    pub synced: bool,
}

impl Client {
    pub async fn choices(&self, key: &str) -> Result<BTreeMap<ItemId, Choice>> {
        let k = key.to_string();
        Ok(self.db.call(move |c| db::choices::list(c, &k)).await?)
    }

    pub async fn set_choice(&self, key: &str, item: &ItemId, choice: Choice) -> Result<()> {
        let (k, i) = (key.to_string(), item.clone());
        Ok(self
            .db
            .call(move |c| db::choices::set(c, &k, &i, choice))
            .await?)
    }

    pub async fn status(&self, key: &str) -> Result<Status> {
        let mut profile = self.find(Some(key)).await?;
        let inst = self.data().instance(&profile.instance_id);
        let state = State::load(&inst)?;
        let gw = self.gateway(&profile).await?;
        let remote = async {
            let p = gw.profile().await?;
            let m = gw.manifest().await?;
            Ok::<_, GatewayError>((p, m))
        }
        .await;
        let choices = self.choices(&profile.key).await?;
        let remote = match remote {
            Ok((p, m)) => {
                self.refresh_remote(&mut profile, &p, false).await?;
                let sel = sync::selected(&m, &choices);
                let changes = sync::changes_since(&m, &sel, &state, &inst)?;
                Ok(RemoteStatus {
                    profile: p,
                    changes,
                    manifest: m,
                })
            }
            Err(e) => Err(e),
        };
        Ok(Status {
            profile,
            remote,
            local_revision: state.revision,
        })
    }

    /// Gateway の表示名と MC サーバのアドレスを記録し直す
    async fn refresh_remote(
        &self,
        profile: &mut ProfileRow,
        remote: &GatewayProfile,
        record_jvm_args: bool,
    ) -> Result<Option<JvmArgsChange>> {
        let mut change = None;
        if record_jvm_args {
            let to = remote.jvm_args.clone().filter(|a| !a.is_empty());
            if to != profile.jvm_args_recommended {
                change = Some(JvmArgsChange {
                    from: profile.jvm_args_recommended.clone().unwrap_or_default(),
                    to: to.clone().unwrap_or_default(),
                });
                profile.jvm_args_recommended = to.clone();
                let k = profile.key.clone();
                self.db
                    .call(move |c| db::profiles::set_jvm_args_recommended(c, &k, to.as_deref()))
                    .await?;
            }
        }
        if remote.display_name == profile.server_name
            && remote.server_address == profile.server_address
        {
            return Ok(change);
        }
        profile.server_name = remote.display_name.clone();
        profile.server_address = remote.server_address.clone();
        let (k, name, addr) = (
            profile.key.clone(),
            profile.server_name.clone(),
            profile.server_address.clone(),
        );
        self.db
            .call(move |c| db::profiles::update_name_and_address(c, &k, &name, addr.as_deref()))
            .await?;
        Ok(change)
    }

    /// Java の引数の上書きを保存する（`None` で外す）。インスタンスへの書き込みは `sync_instance_config`
    pub async fn set_jvm_args_override(&self, key: &str, value: Option<&str>) -> Result<()> {
        let (k, v) = (key.to_string(), value.map(str::to_string));
        Ok(self
            .db
            .call(move |c| db::profiles::set_jvm_args_override(c, &k, v.as_deref()))
            .await?)
    }

    /// Gateway が最後に返した「無効」「token が無効」を覚えておき、`--offline` でも起動させない
    async fn remember(&self, key: &str, r: &std::result::Result<(), GatewayError>) -> Result<()> {
        let v = match r {
            Ok(()) => "ok".to_string(),
            Err(GatewayError::Disabled(m)) => format!("disabled:{m}"),
            Err(GatewayError::Unauthorized) => "unauthorized".to_string(),
            Err(_) => return Ok(()),
        };
        self.set_setting(&format!("last_status:{key}"), &v).await
    }

    async fn refused_offline(&self, key: &str) -> Result<()> {
        match self
            .setting(&format!("last_status:{key}"))
            .await?
            .as_deref()
        {
            Some("unauthorized") => Err(GatewayError::Unauthorized.into()),
            Some(s) if s.starts_with("disabled:") => {
                Err(GatewayError::Disabled(s["disabled:".len()..].to_string()).into())
            }
            _ => Ok(()),
        }
    }

    /// マニフェストを取り、同期の計画を立てる
    pub async fn prepare(
        &self,
        profile: &ProfileRow,
        backend: &dyn LaunchBackend,
    ) -> Result<Prepared> {
        let inst = self.data().instance(&profile.instance_id);
        if backend.is_running(&inst) {
            return Err(Error::GameRunning);
        }
        let gateway = self.gateway(profile).await?;
        let fetched =
            async { Ok::<_, GatewayError>((gateway.profile().await?, gateway.manifest().await?)) }
                .await;
        self.remember(
            &profile.key,
            &fetched.as_ref().map(|_| ()).map_err(Clone::clone),
        )
        .await?;
        let (remote, manifest) = fetched?;
        let mut profile = profile.clone();
        let jvm_args_change = self.refresh_remote(&mut profile, &remote, true).await?;
        let choices = self.choices(&profile.key).await?;
        let selected = sync::selected(&manifest, &choices);
        let kept = sync::kept(&manifest, &choices);
        let state = State::load(&inst)?;
        let plan = sync::plan(&manifest, &selected, &kept, &state, &inst)?;
        Ok(Prepared {
            profile,
            gateway,
            remote,
            manifest,
            selected,
            kept,
            plan,
            state,
            jvm_args_change,
        })
    }

    /// 計画どおりに同期し、プロファイルとインスタンスの設定を更新する
    pub async fn apply(&self, p: &Prepared, progress: &(dyn Fn(Progress) + Sync)) -> Result<State> {
        let inst = self.data().instance(&p.profile.instance_id);
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        let lookup = self.lookup_user_mods(&inst).await;
        let st = sync::apply(
            &p.plan,
            &p.manifest,
            &p.selected,
            &p.kept,
            &p.gateway,
            &inst,
            &lookup,
            progress,
        )
        .await?;
        let (k, target) = (p.profile.key.clone(), p.manifest.target.clone());
        self.db
            .call(move |c| db::profiles::update_target(c, &k, &target))
            .await?;
        // 同期の間に利用者が名前を変えていることがあるので、読み直してから書く
        let profile = self.find(Some(&p.profile.key)).await?;
        prism::write_instance(&inst, profile.name(), &profile.target)?;
        prism::write_jvm_args(&inst, profile.effective_jvm_args())?;
        Ok(st)
    }

    /// 保存した Java の引数を `instance.cfg` に書き直す。未同期のインスタンスには何も書かない
    pub async fn sync_instance_config(&self, key: &str) -> Result<()> {
        let profile = self.find(Some(key)).await?;
        let inst = self.data().instance(&profile.instance_id);
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        if State::load(&inst)?.revision == 0 {
            return Ok(());
        }
        prism::write_jvm_args(&inst, profile.effective_jvm_args())
    }

    /// 前回同期した状態のまま起動する
    pub async fn start(&self, profile: &ProfileRow, backend: &dyn LaunchBackend) -> Result<()> {
        let inst = self.data().instance(&profile.instance_id);
        if backend.is_running(&inst) {
            return Err(Error::GameRunning);
        }
        self.refused_offline(&profile.key).await?;
        if State::load(&inst)?.revision == 0 {
            return Err(Error::NeverSynced);
        }
        prism::write_instance(&inst, profile.name(), &profile.target)?;
        backend.launch(&profile.instance_id, profile.server_address.as_deref())
    }

    /// 同期してから起動する。確認を挟まない（GUI と CLI は prepare → apply → start を使う）
    pub async fn launch(
        &self,
        key: &str,
        opts: LaunchOptions,
        backend: &dyn LaunchBackend,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<LaunchOutcome> {
        let profile = self.find(Some(key)).await?;
        if opts.offline || opts.no_sync {
            self.start(&profile, backend).await?;
            return Ok(LaunchOutcome::default());
        }
        match self.prepare(&profile, backend).await {
            Ok(p) => {
                self.apply(&p, progress).await?;
                let profile = self.find(Some(key)).await?;
                self.start(&profile, backend).await?;
                Ok(LaunchOutcome {
                    offline_fallback: false,
                    synced: true,
                })
            }
            // 接続できないときだけ前回の状態で起動する。無効・token 無効では起動しない
            Err(Error::Gateway(GatewayError::Unreachable(_))) => {
                self.start(&profile, backend).await?;
                Ok(LaunchOutcome {
                    offline_fallback: true,
                    synced: false,
                })
            }
            Err(e) => Err(e),
        }
    }
}

impl Client {
    /// ユーザ MOD を Modrinth のハッシュ検索で照合する。失敗しても jar のメタデータだけで続ける
    pub(crate) async fn lookup_user_mods(
        &self,
        inst: &std::path::Path,
    ) -> std::collections::HashMap<String, es_core::Version> {
        use es_core::ModSource;
        let dir = crate::state::user_dir(inst);
        let hashes: Vec<String> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_file())
            .filter_map(|e| {
                std::fs::read(e.path())
                    .ok()
                    .map(|b| es_core::Hashes::of(&b).sha512)
            })
            .collect();
        // 前に照合した結果を使い、覚えていない jar と古くなった結果だけを問い合わせる。
        // 見つからなかったことも覚える（Modrinth に後から載ることもあるので、古くなったら問い合わせ直す）
        const RECHECK_AFTER_SECS: u64 = 7 * 24 * 60 * 60;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = crate::state::lookup_cache(inst);
        let mut cache: std::collections::BTreeMap<String, LookupEntry> = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let before = cache.len();
        cache.retain(|h, _| hashes.contains(h));
        let mut changed = cache.len() != before;
        let missing: Vec<String> = hashes
            .iter()
            .filter(|h| {
                cache
                    .get(*h)
                    .is_none_or(|e| now.saturating_sub(e.checked_at) > RECHECK_AFTER_SECS)
            })
            .cloned()
            .collect();
        // 直前に失敗していたら、しばらくは問い合わせずに覚えている結果だけで判定する
        const RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(60);
        let backing_off = self
            .lookup_failed_at
            .lock()
            .unwrap()
            .is_some_and(|t| t.elapsed() < RETRY_AFTER);
        if !missing.is_empty() && !backing_off {
            let q = self.modrinth.versions_by_sha512(&missing);
            // 失敗したら覚えている結果（古くなったものも）だけで判定する。
            // 途中までの結果も、失敗したことも、ファイルには残さない
            let r = tokio::time::timeout(std::time::Duration::from_secs(10), q).await;
            *self.lookup_failed_at.lock().unwrap() = match &r {
                Ok(Ok(_)) => None,
                _ => Some(std::time::Instant::now()),
            };
            if let Ok(Ok(found)) = r {
                let found: std::collections::HashMap<String, es_core::Version> =
                    found.into_iter().collect();
                for h in missing {
                    let version = found.get(&h).cloned();
                    cache.insert(
                        h,
                        LookupEntry {
                            checked_at: now,
                            version,
                        },
                    );
                }
                changed = true;
            }
        }
        if changed {
            // GUI と CLI が同時に書いても混ざらないよう、重ならない名前の一時ファイルから置き換える
            let saved = path
                .parent()
                .ok_or_else(|| std::io::Error::other("no parent"))
                .and_then(tempfile::NamedTempFile::new_in)
                .and_then(|mut f| {
                    use std::io::Write;
                    f.write_all(&serde_json::to_vec(&cache).expect("json"))?;
                    f.persist(&path).map_err(|e| e.error)?;
                    Ok(())
                });
            if let Err(e) = saved {
                tracing::warn!("could not save {}: {e}", path.display());
            }
        }
        cache
            .into_iter()
            .filter_map(|(h, e)| e.version.map(|v| (h, v)))
            .collect()
    }

    /// ユーザ MOD の確認と mods/ の組み立てだけをやり直す（最後に同期したマニフェストを使う）
    pub async fn recheck(&self, key: &str) -> Result<()> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        let Some(m) = sync::load_manifest(&inst)? else {
            // まだ同期していない: 一覧に出せるよう記録だけ合わせる
            let mut st = State::load(&inst)?;
            sync::refresh_user(&mut st, &crate::state::user_dir(&inst))?;
            // 自分で無効にした印だけは、一覧の数にすぐ反映する
            for u in st.user.values_mut() {
                u.enabled = !u.disabled_by_user;
            }
            st.save(&inst)?;
            return Ok(());
        };
        let choices = self.choices(&p.key).await?;
        let selected = sync::selected(&m, &choices);
        let kept = sync::kept(&m, &choices);
        let lookup = self.lookup_user_mods(&inst).await;
        sync::assemble(&inst, &m, &selected, &kept, &lookup)?;
        Ok(())
    }

    pub async fn user_mods(&self, key: &str) -> Result<Vec<crate::UserMod>> {
        let p = self.find(Some(key)).await?;
        Ok(crate::usermods::list(&State::load(
            &self.data().instance(&p.instance_id),
        )?))
    }

    /// 自分の MOD を追加する（user/ にコピーし、確認をやり直す）
    pub async fn add_user_mod(&self, key: &str, path: &std::path::Path) -> Result<String> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        let dir = crate::state::user_dir(&inst);
        std::fs::create_dir_all(&dir)?;
        let name = path
            .file_name()
            .ok_or_else(|| Error::Io("not a file".into()))?
            .to_string_lossy()
            .into_owned();
        let dest = sync::unique_name(&dir, &name);
        std::fs::copy(path, &dest)?;
        self.recheck(&p.key).await?;
        Ok(dest
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    }

    pub async fn remove_user_mod(&self, key: &str, file: &str) -> Result<()> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        if !State::load(&inst)?.user.contains_key(file) {
            return Err(Error::Io(format!("{file} is not a user mod")));
        }
        std::fs::remove_file(crate::state::user_dir(&inst).join(file))?;
        self.recheck(&p.key).await
    }

    /// 「それでも使う」
    pub async fn force_user_mod(&self, key: &str, file: &str, on: bool) -> Result<()> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let mut st = State::load(&inst)?;
        let u = st
            .user
            .get_mut(file)
            .ok_or_else(|| Error::Io(format!("{file} is not a user mod")))?;
        u.override_ = on;
        st.save(&inst)?;
        self.recheck(&p.key).await
    }
}

/// 構成の変更の 1 件
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ChangeEntry {
    /// added / updated / removed
    pub kind: &'static str,
    pub title: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl Client {
    /// 前回同期した状態から、いまの Gateway の構成までの変更
    pub async fn change_list(&self, key: &str) -> Result<Vec<ChangeEntry>> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let m = self.gateway(&p).await?.manifest().await?;
        let old = sync::load_manifest(&inst)?;
        let st = State::load(&inst)?;
        let sel = sync::selected(&m, &self.choices(&p.key).await?);
        let ver = |i: &es_core::Item| {
            i.mod_info
                .as_ref()
                .map(|mi| mi.version.version_number.clone())
        };
        let mut out = Vec::new();
        for i in m
            .items
            .iter()
            .filter(|i| sel.contains(&i.item_id) && i.kind == es_core::ItemKind::Mod)
        {
            match st.managed.get(&i.item_id) {
                None => out.push(ChangeEntry {
                    kind: "added",
                    title: i.title.clone(),
                    from: None,
                    to: ver(i),
                }),
                Some(h) if h.sha512 != i.hashes.sha512 => {
                    let from = old
                        .as_ref()
                        .and_then(|o| o.items.iter().find(|x| x.item_id == i.item_id))
                        .and_then(ver);
                    out.push(ChangeEntry {
                        kind: "updated",
                        title: i.title.clone(),
                        from,
                        to: ver(i),
                    })
                }
                _ => {}
            }
        }
        for id in st.managed.keys() {
            if !m.items.iter().any(|i| &i.item_id == id && sel.contains(id)) {
                let title = old
                    .as_ref()
                    .and_then(|o| o.items.iter().find(|x| &x.item_id == id))
                    .map(|x| x.title.clone())
                    .unwrap_or_else(|| id.to_string());
                out.push(ChangeEntry {
                    kind: "removed",
                    title,
                    from: None,
                    to: None,
                });
            }
        }
        Ok(out)
    }
}

/// 衝突の解決の仕方
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "kind", content = "choices", rename_all = "snake_case")]
pub enum Resolution {
    /// 変更箇所ごとに選ぶ（テキストのみ）
    Hunks(Vec<crate::diff::Side>),
    /// 全体をどちらかにする
    All(crate::diff::Side),
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ConflictView {
    pub item_id: es_core::ItemId,
    pub path: String,
    pub binary: bool,
    pub hunks: Vec<crate::diff::Hunk>,
    pub mine_size: u64,
    pub theirs_size: u64,
}

impl Client {
    /// 自分もサーバも変えたため、どちらを使うか決めていないファイル
    pub async fn conflicts(&self, key: &str) -> Result<Vec<ConflictView>> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let st = State::load(&inst)?;
        let mut out = Vec::new();
        for c in &st.conflicts {
            let mine =
                std::fs::read(crate::state::game_dir(&inst).join(&c.path)).unwrap_or_default();
            // 新しい版が無くなっていれば、その衝突は飛ばす（次の同期で作り直される）
            let Ok(theirs) = std::fs::read(crate::state::incoming_dir(&inst).join(&c.path)) else {
                continue;
            };
            let base = std::fs::read(crate::state::base_dir(&inst).join(&c.path)).ok();
            let text =
                crate::diff::is_text(&c.path, &mine) && crate::diff::is_text(&c.path, &theirs);
            let hunks = if text {
                let base = base.as_deref().and_then(|b| std::str::from_utf8(b).ok());
                crate::diff::hunks(
                    base,
                    std::str::from_utf8(&mine).unwrap_or(""),
                    std::str::from_utf8(&theirs).unwrap_or(""),
                )
            } else {
                vec![]
            };
            out.push(ConflictView {
                item_id: c.item_id.clone(),
                path: c.path.clone(),
                binary: !text,
                hunks,
                mine_size: mine.len() as u64,
                theirs_size: theirs.len() as u64,
            });
        }
        Ok(out)
    }

    /// 選んだ内容で書き、base を Gateway の新しい版にする
    pub async fn resolve(&self, key: &str, item_id: &es_core::ItemId, r: Resolution) -> Result<()> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        let mut st = State::load(&inst)?;
        let c = st
            .conflicts
            .iter()
            .find(|c| &c.item_id == item_id)
            .cloned()
            .ok_or_else(|| Error::Io(format!("{item_id} has no conflict")))?;
        let target = crate::state::game_dir(&inst).join(&c.path);
        let incoming = crate::state::incoming_dir(&inst).join(&c.path);
        let theirs = std::fs::read(&incoming)?;
        let content: Option<Vec<u8>> = match r {
            Resolution::All(crate::diff::Side::Mine) => None,
            Resolution::All(crate::diff::Side::Theirs) => Some(theirs.clone()),
            Resolution::Hunks(choices) => {
                let mine = std::fs::read_to_string(&target)
                    .map_err(|e| Error::Io(format!("{}: {e}", c.path)))?;
                let t = String::from_utf8(theirs.clone())
                    .map_err(|_| Error::Io("not a text file".into()))?;
                Some(crate::diff::merge(&mine, &t, &choices).into_bytes())
            }
        };
        if let Some(bytes) = content {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = target.with_extension("end-ship-tmp");
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &target)?;
        }
        let base = crate::state::base_dir(&inst).join(&c.path);
        if let Some(dir) = base.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&base, &theirs)?;
        let _ = std::fs::remove_file(&incoming);
        if let Some(e) = st.files.get_mut(item_id) {
            e.placed_sha512 = c.incoming_sha512.clone();
            e.deleted_by_user = false;
        } else {
            st.files.insert(
                item_id.clone(),
                crate::state::FileEntry {
                    path: c.path.clone(),
                    policy: es_core::SyncPolicy::Once,
                    placed_sha512: c.incoming_sha512.clone(),
                    base: format!(".end-ship/base/{}", c.path),
                    deleted_by_user: false,
                },
            );
        }
        st.conflicts.retain(|x| &x.item_id != item_id);
        st.save(&inst)?;
        Ok(())
    }
}
