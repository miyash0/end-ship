//! launch の流れ（mod-source-and-launch 5.7）
use std::collections::{BTreeMap, BTreeSet};

use es_api::public::GatewayProfile;
use es_core::{ItemId, Manifest};

use crate::client::Client;
use crate::db::{self, ProfileRow};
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

pub struct Status {
    pub profile: ProfileRow,
    pub remote: std::result::Result<(GatewayProfile, Changes), GatewayError>,
    /// 0 は未同期
    pub local_revision: u64,
}

pub struct Prepared {
    pub profile: ProfileRow,
    pub gateway: GatewayClient,
    pub remote: GatewayProfile,
    pub manifest: Manifest,
    pub selected: BTreeSet<ItemId>,
    pub plan: SyncPlan,
    pub state: State,
}

#[derive(Debug, Default)]
pub struct LaunchOutcome {
    /// Gateway に接続できず、前回同期した状態で起動した
    pub offline_fallback: bool,
    pub synced: bool,
}

impl Client {
    pub async fn choices(&self, key: &str) -> Result<BTreeMap<ItemId, bool>> {
        let k = key.to_string();
        Ok(self.db.call(move |c| db::choices::list(c, &k)).await?)
    }

    pub async fn set_choice(&self, key: &str, item: &ItemId, enabled: bool) -> Result<()> {
        let (k, i) = (key.to_string(), item.clone());
        Ok(self
            .db
            .call(move |c| db::choices::set(c, &k, &i, enabled))
            .await?)
    }

    pub async fn status(&self, key: &str) -> Result<Status> {
        let profile = self.find(Some(key)).await?;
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
                let sel = sync::selected(&m, &choices);
                Ok((p, sync::changes_since(&m, &sel, &state, &inst)?))
            }
            Err(e) => Err(e),
        };
        Ok(Status {
            profile,
            remote,
            local_revision: state.revision,
        })
    }

    /// Gateway が最後に返した「無効」「token が無効」を覚えておき、`--offline` でも起動させない（data-model 8.1）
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

    /// マニフェストを取り、同期の計画を立てる（何も書かない）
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
        let choices = self.choices(&profile.key).await?;
        let selected = sync::selected(&manifest, &choices);
        let state = State::load(&inst)?;
        let plan = sync::plan(&manifest, &selected, &state, &inst)?;
        Ok(Prepared {
            profile: profile.clone(),
            gateway,
            remote,
            manifest,
            selected,
            plan,
            state,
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
            &p.gateway,
            &inst,
            &lookup,
            progress,
        )
        .await?;
        let mut profile = p.profile.clone();
        profile.target = p.manifest.target.clone();
        profile.server_address = p.remote.server_address.clone();
        self.save_profile(&profile).await?;
        prism::write_instance(&inst, &profile.display_name, &profile.target)?;
        Ok(st)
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
        prism::write_instance(&inst, &profile.display_name, &profile.target)?;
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
            // 接続できないときだけ前回の状態で起動する。無効・token 無効では起動しない（data-model 8.1）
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
        if hashes.is_empty() {
            return Default::default();
        }
        let q = self.modrinth.versions_by_sha512(&hashes);
        match tokio::time::timeout(std::time::Duration::from_secs(10), q).await {
            Ok(Ok(m)) => m.into_iter().collect(),
            _ => Default::default(),
        }
    }

    /// ユーザ MOD の確認と mods/ の組み立てだけをやり直す（最後に同期したマニフェストを使う）
    pub async fn recheck(&self, key: &str) -> Result<()> {
        let p = self.find(Some(key)).await?;
        let inst = self.data().instance(&p.instance_id);
        if prism::is_game_running(&inst) {
            return Err(Error::GameRunning);
        }
        let Some(m) = sync::load_manifest(&inst)? else {
            // まだ同期していない: 一覧に出せるよう記録だけ合わせる（確認は同期のときに行う）
            let mut st = State::load(&inst)?;
            sync::refresh_user(&mut st, &crate::state::user_dir(&inst))?;
            st.save(&inst)?;
            return Ok(());
        };
        let selected = sync::selected(&m, &self.choices(&p.key).await?);
        let lookup = self.lookup_user_mods(&inst).await;
        sync::assemble(&inst, &m, &selected, &lookup)?;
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

/// 構成の変更の 1 件（GUI の「構成の変更」に出す）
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
