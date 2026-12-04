//! GUI（Tauri）のコマンド。処理は es-client の Client に任せ、ここでは形を整えるだけ
use std::collections::HashMap;
use std::sync::Arc;

use es_client::db::{Choice, ProfileRow};
use es_client::gateway::GatewayError;
use es_client::launch::{ChangeEntry, ConflictView, JvmArgsChange, Prepared, Resolution};
use es_client::mods::{self, Applied, Inspector, ModCounts};
use es_client::paths::DataDir;
use es_client::prism::{self, PrismBackend, PrismPin};
use es_client::state::State;
use es_client::sync::{self, Progress};
use es_client::{Client, Error};
use es_core::{ConnectionCode, Language, Locale, Requirement, Target, jvm_args};
use serde::Serialize;
use tauri::{Emitter, Manager};
use tokio::sync::Mutex;

pub struct Gui {
    client: Client,
    /// 確認の画面を出している間の同期の計画（gateway key → 計画）
    prepared: Mutex<HashMap<String, Prepared>>,
    /// 同期・起動・自分の MOD の変更をしている Gateway（同じインスタンスへの操作を重ねない）
    busy: std::sync::Mutex<std::collections::HashSet<String>>,
}

/// 処理の間だけ Gateway を「使用中」にする
struct Busy<'a> {
    g: &'a Gui,
    key: String,
}

impl Gui {
    fn lock(&self, key: &str) -> Res<Busy<'_>> {
        let mut b = self.busy.lock().unwrap();
        if !b.insert(key.to_string()) {
            return Err("busy".into());
        }
        Ok(Busy {
            g: self,
            key: key.to_string(),
        })
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.g.busy.lock().unwrap().remove(&self.key);
    }
}

type Res<T> = Result<T, String>;

fn err(e: Error) -> String {
    match e {
        Error::Gateway(GatewayError::Disabled(m)) => format!("disabled:{m}"),
        Error::Gateway(GatewayError::Unauthorized) => "unauthorized".into(),
        Error::Gateway(GatewayError::Unreachable(_)) => "unreachable".into(),
        Error::Gateway(GatewayError::TooOld { min }) => format!("too_old:{min}"),
        Error::GameRunning => "game_running".into(),
        Error::NeverSynced => "never_synced".into(),
        Error::InvalidUrl(_) => "invalid_url".into(),
        Error::GatewayIdMismatch { got, .. } => format!("gateway_id_mismatch:{got}"),
        Error::AlreadyAdded => "already_added".into(),
        e => e.to_string(),
    }
}

#[derive(Serialize)]
pub struct GatewayRow {
    key: String,
    gateway_id: String,
    custom_name: Option<String>,
    server_name: String,
    base_url: String,
    target: Target,
    local_revision: u64,
    /// 一覧の 3 列の数（前回同期した構成から。`*` は状態の確認で決める）
    counts: ModCounts,
}

fn row(
    c: &Client,
    p: &ProfileRow,
    choices: &std::collections::BTreeMap<es_core::ItemId, Choice>,
) -> GatewayRow {
    let inst = c.data().instance(&p.instance_id);
    let st = State::load(&inst).unwrap_or_default();
    let m = sync::load_manifest(&inst).ok().flatten();
    GatewayRow {
        key: p.key.clone(),
        gateway_id: p.gateway_id.clone(),
        custom_name: p.custom_name.clone(),
        server_name: p.server_name.clone(),
        base_url: p.base_url.clone(),
        target: p.target.clone(),
        local_revision: st.revision,
        counts: mods::counts(m.as_ref(), None, &st, choices),
    }
}

/// DB に保存した表示の言語の設定（CLI と GUI で共有する）
pub const LOCALE_KEY: &str = "locale";

/// 引数を解釈する前に読む。DB が無い・読めない・値が正しくないときは Auto
pub fn saved_locale(data: &DataDir) -> Locale {
    es_client::db::settings::read(&data.db(), LOCALE_KEY)
        .and_then(|v| v.parse().ok())
        .unwrap_or_default()
}

#[derive(Serialize)]
pub struct LocaleOut {
    /// 設定（auto / ja / en）
    setting: Locale,
    /// auto のときに使う、実行環境の言語
    system: Language,
}

fn locale_out(setting: Locale) -> LocaleOut {
    LocaleOut {
        setting,
        system: Locale::Auto.resolve(es_cli::detect().as_deref()),
    }
}

#[tauri::command]
async fn get_locale(g: tauri::State<'_, Arc<Gui>>) -> Res<LocaleOut> {
    let v = g.client.setting(LOCALE_KEY).await.map_err(err)?;
    Ok(locale_out(
        v.and_then(|v| v.parse().ok()).unwrap_or_default(),
    ))
}

#[tauri::command]
async fn set_locale(g: tauri::State<'_, Arc<Gui>>, setting: Locale) -> Res<LocaleOut> {
    g.client
        .set_setting(LOCALE_KEY, setting.as_str())
        .await
        .map_err(err)?;
    es_cli::apply(setting);
    Ok(locale_out(setting))
}

#[derive(Serialize)]
pub struct UpdateOut {
    version: String,
    url: String,
}

/// 新しい版があれば知らせる
#[tauri::command]
async fn update_available() -> Res<Option<UpdateOut>> {
    Ok(crate::update::check()
        .await
        .map(|(version, url)| UpdateOut { version, url }))
}

#[tauri::command]
async fn list_gateways(g: tauri::State<'_, Arc<Gui>>) -> Res<Vec<GatewayRow>> {
    let mut out = Vec::new();
    for p in g.client.profiles().await.map_err(err)? {
        let ch = g.client.choices(&p.key).await.map_err(err)?;
        out.push(row(&g.client, &p, &ch));
    }
    Ok(out)
}

#[derive(Serialize)]
pub struct StatusOut {
    /// ready / changes / disabled / unauthorized / unreachable / never_synced / too_old
    kind: String,
    count: usize,
    message: Option<String>,
    /// 確認のときに Gateway から受け取り直した表示名
    server_name: String,
    /// Gateway の最新の構成で必須 MOD が変わっている（一覧の数に `*` を付ける）
    required_stale: bool,
    /// 最新の構成で任意 MOD が変わっている、またはインストールの予約が残っている
    optional_stale: bool,
}

#[tauri::command]
async fn gateway_status(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<StatusOut> {
    let s = g.client.status(&key).await.map_err(err)?;
    let name = s.profile.server_name.clone();
    let (required_stale, optional_stale) = {
        let inst = g.client.data().instance(&s.profile.instance_id);
        let saved = sync::load_manifest(&inst).ok().flatten();
        let st = State::load(&inst).unwrap_or_default();
        let choices = g.client.choices(&key).await.map_err(err)?;
        let latest = s.remote.as_ref().ok().map(|r| &r.manifest);
        let n = mods::counts(saved.as_ref(), latest, &st, &choices);
        (n.required_stale, n.optional_stale)
    };
    let out = match s.remote {
        Ok(r) if s.local_revision == 0 => StatusOut {
            kind: "never_synced".into(),
            count: r.changes.added,
            message: None,
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
        Ok(r) if r.changes.added + r.changes.updated + r.changes.removed > 0 => StatusOut {
            kind: "changes".into(),
            count: r.changes.added + r.changes.updated + r.changes.removed,
            message: None,
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
        Ok(_) => StatusOut {
            kind: "ready".into(),
            count: 0,
            message: None,
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
        Err(GatewayError::Disabled(m)) => StatusOut {
            kind: "disabled".into(),
            count: 0,
            message: Some(m),
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
        Err(GatewayError::Unauthorized) => StatusOut {
            kind: "unauthorized".into(),
            count: 0,
            message: None,
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
        Err(GatewayError::TooOld { min }) => StatusOut {
            kind: "too_old".into(),
            count: 0,
            message: Some(min),
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
        Err(e) => StatusOut {
            kind: "unreachable".into(),
            count: 0,
            message: Some(e.to_string()),
            server_name: name.clone(),
            required_stale,
            optional_stale,
        },
    };
    Ok(out)
}

#[derive(Serialize)]
pub struct AddOut {
    key: String,
    plain_http: bool,
    token_fallback: bool,
}

#[tauri::command]
async fn add_gateway(
    g: tauri::State<'_, Arc<Gui>>,
    code: Option<String>,
    url: Option<String>,
    id: Option<String>,
    token: Option<String>,
) -> Res<AddOut> {
    let code = match code.filter(|c| !c.trim().is_empty()) {
        Some(c) => ConnectionCode::parse(&c).map_err(|e| e.to_string())?,
        None => ConnectionCode {
            base_url: url.unwrap_or_default().trim().to_string(),
            gateway_id: id.unwrap_or_default().trim().to_string(),
            token: token.unwrap_or_default().trim().to_string(),
        },
    };
    let r = g.client.add_gateway(code, None).await.map_err(err)?;
    Ok(AddOut {
        key: r.profile.key,
        plain_http: r.plain_http_warning,
        token_fallback: r.token_fallback,
    })
}

#[derive(Serialize)]
pub struct RemoteDetails {
    enabled: bool,
    disabled_message: Option<String>,
    /// 配布が止められているときは取れない
    revision: Option<u64>,
    gateway_version: String,
    api_version: u32,
    min_client_version: String,
}

/// Gateway の設定画面とサーバインスペクタに出す情報
#[derive(Serialize)]
pub struct GatewayDetails {
    gateway_id: String,
    base_url: String,
    custom_name: Option<String>,
    server_name: String,
    /// Gateway から取れればその値、取れなければ前回同期したときの値
    target: Target,
    server_address: Option<String>,
    /// `target` / `server_address` が Gateway から取れた値か
    live: bool,
    local_revision: u64,
    /// 接続できなければ None
    remote: Option<RemoteDetails>,
    /// `err()` と同じ形の理由
    remote_error: Option<String>,
}

#[tauri::command]
async fn gateway_details(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<GatewayDetails> {
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    let local_revision = State::load(&g.client.data().instance(&p.instance_id))
        .map(|s| s.revision)
        .unwrap_or(0);
    let mut out = GatewayDetails {
        gateway_id: p.gateway_id.clone(),
        base_url: p.base_url.clone(),
        custom_name: p.custom_name.clone(),
        server_name: p.server_name.clone(),
        target: p.target.clone(),
        server_address: p.server_address.clone(),
        live: false,
        local_revision,
        remote: None,
        remote_error: None,
    };
    let gw = g.client.gateway(&p).await.map_err(err)?;
    let info = match gw.info().await {
        Ok(i) => i,
        Err(e) => {
            out.remote_error = Some(err(e.into()));
            return Ok(out);
        }
    };
    let mut remote = RemoteDetails {
        enabled: true,
        disabled_message: None,
        revision: None,
        gateway_version: info.gateway_version,
        api_version: info.api_version,
        min_client_version: info.min_client_version,
    };
    match gw.profile().await {
        Ok(rp) => {
            remote.revision = Some(rp.revision);
            out.target = rp.target;
            out.server_address = rp.server_address;
            out.live = true;
        }
        Err(GatewayError::Disabled(m)) => {
            remote.enabled = false;
            remote.disabled_message = Some(m);
        }
        Err(e) => {
            out.remote_error = Some(err(e.into()));
            return Ok(out);
        }
    }
    out.remote = Some(remote);
    Ok(out)
}

#[derive(Serialize)]
pub struct SaveOut {
    plain_http: bool,
}

/// エンドポイント URL・表示名・token を変える。`name` が空なら Gateway の表示名に戻す。
/// `token` が None か空なら変えない
#[tauri::command]
async fn update_gateway(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    url: String,
    name: String,
    token: Option<String>,
    verify: bool,
) -> Res<SaveOut> {
    // 同期の途中で接続先を変えたり削除したりしない
    let _busy = g.lock(&key)?;
    let u = es_client::ProfileUpdate {
        base_url: Some(url),
        name: Some(name),
        token,
    };
    let r = g
        .client
        .update_profile(&key, u, verify)
        .await
        .map_err(err)?;
    // 「平文 http の警告を表示しない」を選んでいれば出さない
    let hidden = g
        .client
        .setting("hide_plain_http_warning")
        .await
        .map_err(err)?
        .is_some();
    Ok(SaveOut {
        plain_http: r.plain_http_warning && !hidden,
    })
}

#[tauri::command]
async fn remove_gateway(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<()> {
    let _busy = g.lock(&key)?;
    g.client.remove(&key).await.map_err(err)
}

#[tauri::command]
async fn change_list(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<Vec<ChangeEntry>> {
    g.client.change_list(&key).await.map_err(err)
}

#[derive(Serialize)]
pub struct OptionalOut {
    item_id: String,
    title: String,
    tags: Vec<String>,
    comment: Option<String>,
    enabled: bool,
    /// これを選ぶと一緒に入る、まだ入らない MOD の数
    extra: usize,
    /// 前回の同期のあとに加わった
    new: bool,
}

#[tauri::command]
async fn optional_items(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<Vec<OptionalOut>> {
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    let m = g
        .client
        .gateway(&p)
        .await
        .map_err(err)?
        .manifest()
        .await
        .map_err(|e| err(e.into()))?;
    let choices = g.client.choices(&key).await.map_err(err)?;
    let base = sync::selected(&m, &choices);
    let inst = g.client.data().instance(&p.instance_id);
    let fresh = mods::new_optional(sync::load_manifest(&inst).ok().flatten().as_ref(), &m);
    Ok(m.items
        .iter()
        .filter(|i| {
            i.requirement == Requirement::Optional && i.reason == es_core::InstallReason::Explicit
        })
        .map(|i| {
            let mut with = choices.clone();
            with.insert(i.item_id.clone(), Choice::On);
            let extra = sync::selected(&m, &with)
                .difference(&base)
                .filter(|x| **x != i.item_id)
                .count();
            OptionalOut {
                item_id: i.item_id.to_string(),
                title: i.title.clone(),
                tags: i.tags.clone(),
                comment: i.comment.clone(),
                enabled: choices.get(&i.item_id) == Some(&Choice::On),
                extra: if base.contains(&i.item_id) { 0 } else { extra },
                new: fresh.contains(&i.item_id),
            }
        })
        .collect())
}

#[tauri::command]
async fn set_optional(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    item_id: String,
    enabled: bool,
) -> Res<()> {
    // 起動の流れの中の選択: 付けたら有効、外したら（有効だったものは）無効でファイルを残す
    let _busy = g.lock(&key)?;
    let item = es_core::ItemId(item_id);
    let now = g
        .client
        .choices(&key)
        .await
        .map_err(err)?
        .get(&item)
        .copied();
    let choice = match (enabled, now) {
        (true, _) => Choice::On,
        (false, Some(Choice::On)) => Choice::Kept,
        (false, _) => return Ok(()),
    };
    g.client
        .set_optional(&key, &item, choice)
        .await
        .map(|_| ())
        .map_err(err)
}

#[tauri::command]
async fn mod_inspector(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<Inspector> {
    g.client.inspector(&key).await.map_err(err)
}

/// 任意 MOD を有効・無効・入れていないにする（state: "on" / "kept" / "off"）
#[tauri::command]
async fn set_optional_state(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    item_id: String,
    state: Choice,
) -> Res<Applied> {
    let _busy = g.lock(&key)?;
    g.client
        .set_optional(&key, &es_core::ItemId(item_id), state)
        .await
        .map_err(err)
}

/// ユーザ MOD を自分で無効にする・戻す
#[tauri::command]
async fn set_user_mod_disabled(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    file: String,
    disabled: bool,
) -> Res<()> {
    let _busy = g.lock(&key)?;
    g.client
        .set_user_mod_disabled(&key, &file, disabled)
        .await
        .map_err(err)
}

#[derive(Serialize)]
pub struct PlanOut {
    download_count: usize,
    download_bytes: u64,
    delete_count: usize,
    total_bytes: u64,
    free_bytes: Option<u64>,
    first_launch: bool,
    /// 前回の同期のあとに加わった任意 MOD の数
    new_optional: usize,
    /// 配布ファイルを置く・上書きする・差分が出るものがある
    files_changed: bool,
}

fn free_space(path: &std::path::Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| path.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

fn backend(c: &Client) -> PrismBackend {
    PrismBackend::new(prism::PrismInstall {
        dir: c.data().prism(),
        exe: c.data().prism(),
        version: String::new(),
    })
}

#[tauri::command]
async fn prepare_launch(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<PlanOut> {
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    let prep = g
        .client
        .prepare(&p, &backend(&g.client))
        .await
        .map_err(err)?;
    let inst = g.client.data().instance(&p.instance_id);
    let new_optional = mods::new_optional(
        sync::load_manifest(&inst).ok().flatten().as_ref(),
        &prep.manifest,
    )
    .len();
    let files_changed = prep.plan.files.iter().any(|(_, a)| {
        matches!(
            a,
            sync::FileAction::Place | sync::FileAction::Overwrite | sync::FileAction::Conflict
        )
    });
    let out = PlanOut {
        download_count: prep.plan.download.len(),
        download_bytes: prep.plan.download_bytes,
        delete_count: prep.plan.delete.len(),
        total_bytes: prep.plan.total_bytes,
        free_bytes: free_space(g.client.data().root()),
        first_launch: prep.state.revision == 0,
        new_optional,
        files_changed,
    };
    g.prepared.lock().await.insert(key, prep);
    Ok(out)
}

#[derive(Clone, Serialize)]
struct ProgressEvent {
    key: String,
    /// prism / download / assemble / launching
    phase: &'static str,
    done: u64,
    total: u64,
    file: Option<String>,
    /// 取り終えたファイルの数と、取るファイルの数
    files_done: usize,
    files_total: usize,
}

/// 確認の画面を閉じたときに、立てた計画を捨てる
#[tauri::command]
async fn discard_plan(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<()> {
    g.prepared.lock().await.remove(&key);
    Ok(())
}

/// 確認した計画で同期する。進み具合は `sync-progress` で知らせる。Java の引数の推奨が更新されていれば返す
async fn apply_plan(app: &tauri::AppHandle, g: &Gui, key: &str) -> Res<Option<JvmArgsChange>> {
    let prep = g
        .prepared
        .lock()
        .await
        .remove(key)
        .ok_or_else(|| "no_plan".to_string())?;
    let (k, app2) = (key.to_string(), app.clone());
    g.client
        .apply(&prep, &move |pr| {
            let ev = match pr {
                Progress::Download {
                    file,
                    done,
                    total,
                    files_done,
                    files_total,
                } => ProgressEvent {
                    key: k.clone(),
                    phase: "download",
                    done,
                    total,
                    file: Some(file),
                    files_done,
                    files_total,
                },
                Progress::Assemble => ProgressEvent {
                    key: k.clone(),
                    phase: "assemble",
                    done: 0,
                    total: 0,
                    file: None,
                    files_done: 0,
                    files_total: 0,
                },
            };
            let _ = app2.emit("sync-progress", ev);
        })
        .await
        .map_err(err)?;
    Ok(prep.jvm_args_change)
}

#[derive(Serialize)]
pub struct SyncOut {
    /// 設定ファイルの差分が残っていて、選んでもらう必要がある
    conflicts: bool,
    /// Java の引数の推奨が前回の同期から変わった
    jvm_args_change: Option<JvmArgsChangeOut>,
    /// 上書きしているため、推奨の更新はインスタンスに反映していない
    jvm_args_overridden: bool,
}

#[derive(Serialize)]
pub struct JvmArgsChangeOut {
    diff: Vec<jvm_args::Edit>,
}

#[derive(Serialize)]
pub struct JvmArgsView {
    recommended: String,
    override_value: Option<String>,
    effective: String,
    diff: Vec<jvm_args::Edit>,
}

fn jvm_args_view(p: &ProfileRow) -> JvmArgsView {
    let recommended = p.jvm_args_recommended.clone().unwrap_or_default();
    let effective = p.effective_jvm_args().to_string();
    JvmArgsView {
        diff: jvm_args::diff(&recommended, &effective),
        recommended,
        override_value: p.jvm_args_override.clone(),
        effective,
    }
}

#[tauri::command]
async fn get_jvm_args(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<JvmArgsView> {
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    Ok(jvm_args_view(&p))
}

/// 上書きを保存してインスタンスに書く（`None` で上書きを外す）。引数の中身は検証しない
#[tauri::command]
async fn set_jvm_args(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    value: Option<String>,
) -> Res<JvmArgsView> {
    let _busy = g.lock(&key)?;
    let value = value.map(|v| jvm_args::normalize(&v));
    g.client
        .set_jvm_args_override(&key, value.as_deref())
        .await
        .map_err(err)?;
    g.client.sync_instance_config(&key).await.map_err(err)?;
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    Ok(jvm_args_view(&p))
}

/// 確認した計画で同期だけを行う（起動しない）
#[tauri::command]
async fn sync_gateway(
    app: tauri::AppHandle,
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
) -> Res<SyncOut> {
    let _busy = g.lock(&key)?;
    let jvm_args_change = apply_plan(&app, &g, &key).await?;
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    Ok(SyncOut {
        conflicts: !g.client.conflicts(&key).await.map_err(err)?.is_empty(),
        jvm_args_change: jvm_args_change.map(|c| JvmArgsChangeOut {
            diff: jvm_args::diff(&c.from, &c.to),
        }),
        jvm_args_overridden: p.jvm_args_override.is_some(),
    })
}

/// `sync = true` なら確認した計画で同期してから、`false` なら前回同期した状態のまま起動する
#[tauri::command]
async fn launch(
    app: tauri::AppHandle,
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    sync: bool,
) -> Res<()> {
    let _busy = g.lock(&key)?;
    let emit = |phase: &'static str, done: u64, total: u64, file: Option<String>| {
        let _ = app.emit(
            "sync-progress",
            ProgressEvent {
                key: key.clone(),
                phase,
                done,
                total,
                file,
                files_done: 0,
                files_total: 0,
            },
        );
    };
    let pin = PrismPin::current().map_err(err)?;
    let install = match prism::installed(g.client.data(), &pin) {
        Some(i) => i,
        None => {
            emit("prism", 0, 0, None);
            prism::ensure_prism(g.client.data(), g.client.http(), &pin, &|d, t| {
                emit("prism", d, t, None)
            })
            .await
            .map_err(err)?
        }
    };
    let b = PrismBackend::new(install);
    if sync {
        apply_plan(&app, &g, &key).await?;
    }
    // 設定ファイルの差分が残っていれば、選んでもらってから起動する
    if sync && !g.client.conflicts(&key).await.map_err(err)?.is_empty() {
        return Err("conflicts".into());
    }
    emit("launching", 0, 0, None);
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    g.client.start(&p, &b).await.map_err(err)
}

#[tauri::command]
async fn conflicts(g: tauri::State<'_, Arc<Gui>>, key: String) -> Res<Vec<ConflictView>> {
    g.client.conflicts(&key).await.map_err(err)
}

#[tauri::command]
async fn resolve_conflict(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    item_id: String,
    resolution: Resolution,
) -> Res<()> {
    let _busy = g.lock(&key)?;
    g.client
        .resolve(&key, &es_core::ItemId(item_id), resolution)
        .await
        .map_err(err)
}

#[tauri::command]
async fn add_user_mod(g: tauri::State<'_, Arc<Gui>>, key: String, path: String) -> Res<String> {
    let _busy = g.lock(&key)?;
    g.client
        .add_user_mod(&key, std::path::Path::new(&path))
        .await
        .map_err(err)
}

#[tauri::command]
async fn remove_user_mod(g: tauri::State<'_, Arc<Gui>>, key: String, file: String) -> Res<()> {
    let _busy = g.lock(&key)?;
    g.client.remove_user_mod(&key, &file).await.map_err(err)
}

#[tauri::command]
async fn force_user_mod(
    g: tauri::State<'_, Arc<Gui>>,
    key: String,
    file: String,
    on: bool,
) -> Res<()> {
    let _busy = g.lock(&key)?;
    g.client.force_user_mod(&key, &file, on).await.map_err(err)
}

/// インスタンスのフォルダ（user = true なら自分の MOD のフォルダ）を開く
#[tauri::command]
async fn open_folder(g: tauri::State<'_, Arc<Gui>>, key: String, user: bool) -> Res<()> {
    let p = g.client.find(Some(&key)).await.map_err(err)?;
    let inst = g.client.data().instance(&p.instance_id);
    let dir = if user {
        es_client::state::user_dir(&inst)
    } else {
        es_client::state::game_dir(&inst)
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    es_client::host::open_folder(&dir).map_err(|e| e.to_string())
}

pub fn run(data_dir: Option<std::path::PathBuf>) {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let client = tauri::async_runtime::block_on(Client::open(DataDir::resolve(data_dir)))?;
            app.manage(Arc::new(Gui {
                client,
                prepared: Mutex::new(HashMap::new()),
                busy: Default::default(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_locale,
            set_locale,
            update_available,
            list_gateways,
            gateway_status,
            add_gateway,
            gateway_details,
            update_gateway,
            remove_gateway,
            change_list,
            optional_items,
            set_optional,
            prepare_launch,
            discard_plan,
            launch,
            sync_gateway,
            conflicts,
            resolve_conflict,
            mod_inspector,
            set_optional_state,
            set_user_mod_disabled,
            add_user_mod,
            remove_user_mod,
            force_user_mod,
            open_folder,
            get_jvm_args,
            set_jvm_args
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the End Ship GUI");
}
