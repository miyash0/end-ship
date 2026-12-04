use std::io::Read;

use es_client::db::Choice;
use es_client::db::ProfileRow;
use es_client::gateway::GatewayError;
use es_client::launch::{JvmArgsView, Prepared};
use es_client::mods::{Applied, ModState};
use es_client::paths::DataDir;
use es_client::prism::{self, PrismBackend, PrismPin};
use es_client::state::State;
use es_client::sync::Progress;
use es_client::{Client, Error};
use es_core::ConnectionCode;
use es_core::jvm_args::{self, Edit};
use rust_i18n::t;
use serde::Serialize;

use crate::cli::*;
use crate::output::{bytes, confirm, json, table};
use crate::{CmdResult, Exit};

/// クライアントのエラーを利用者向けの文に直す
fn explain(e: Error) -> Exit {
    let m: String = match &e {
        Error::Gateway(GatewayError::Disabled(m)) => t!("client.disabled", message = m).into(),
        Error::Gateway(GatewayError::Unauthorized) => t!("client.unauthorized").into(),
        Error::Gateway(GatewayError::Unreachable(err)) => {
            t!("client.unreachable", error = err).into()
        }
        Error::Gateway(GatewayError::TooOld { min }) => t!("client.too_old", min = min).into(),
        Error::GameRunning => t!("client.game_running").into(),
        Error::NeverSynced => t!("client.never_synced_error").into(),
        Error::InvalidUrl(m) => t!("client.invalid_url", message = m).into(),
        Error::GatewayIdMismatch { expected, got } => {
            t!("client.gateway_id_mismatch", expected = expected, got = got).into()
        }
        _ => t!("common.error", message = e.to_string()).into(),
    };
    Exit::Fail(m)
}

fn msg(e: Exit) -> String {
    match e {
        Exit::Fail(m) | Exit::Decide(m) => m,
    }
}

trait Explain<T> {
    fn ex(self) -> Result<T, Exit>;
}
impl<T> Explain<T> for Result<T, Error> {
    fn ex(self) -> Result<T, Exit> {
        self.map_err(explain)
    }
}

pub async fn run(g: Global, cmd: Command) -> CmdResult {
    match cmd {
        Command::Version => {
            println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"));
            if let Some((v, page)) = crate::update::check().await {
                println!("{}", t!("common.update_available", version = v, url = page));
            }
            return Ok(());
        }
        Command::Completions { shell } => {
            clap_complete::generate(
                shell,
                &mut crate::cli::command(),
                "end-ship",
                &mut std::io::stdout(),
            );
            return Ok(());
        }
        _ => {}
    }
    let client = Client::open(DataDir::resolve(g.data_dir.clone()))
        .await
        .ex()?;
    let c = &client;
    match cmd {
        Command::Gateway(GatewayCmd::Add {
            code,
            url,
            id,
            token_stdin,
            name,
        }) => {
            let code = match code {
                Some(s) => ConnectionCode::parse(&s)?,
                None => {
                    // clap が --url に --id と --token-stdin を求める
                    debug_assert!(token_stdin);
                    let token = read_stdin()?;
                    ConnectionCode {
                        base_url: url.unwrap_or_default(),
                        gateway_id: id.unwrap_or_default(),
                        token,
                    }
                }
            };
            let r = c.add_gateway(code, name).await.ex()?;
            if r.plain_http_warning && c.setting("hide_plain_http_warning").await.ex()?.is_none() {
                eprintln!("{}", t!("client.plain_http", url = r.profile.base_url));
            }
            if r.token_fallback {
                eprintln!(
                    "{}",
                    t!("client.token_fallback", path = c.data().tokens().display())
                );
            }
            if g.json {
                json(&ProfileOut::from(&r.profile, 0));
            } else if !g.quiet {
                println!("{}", t!("client.added", name = r.profile.name()));
            }
        }
        Command::Gateway(GatewayCmd::List) => {
            let mut out = Vec::new();
            for p in c.profiles().await.ex()? {
                let rev = State::load(&c.data().instance(&p.instance_id))?.revision;
                let mut o = ProfileOut::from(&p, rev);
                o.counts = Some(c.mod_counts(&p.key).await.ex()?);
                out.push(o);
            }
            if g.json {
                json(&out);
            } else if out.is_empty() {
                println!("{}", t!("client.list.empty"));
            } else {
                let rows: Vec<Vec<String>> = out
                    .iter()
                    .map(|p| {
                        vec![
                            p.name.clone(),
                            p.server_name.clone(),
                            p.gateway_id.clone(),
                            format!(
                                "{} / {} {}",
                                p.target.mc_version, p.target.loader, p.target.loader_version
                            ),
                            if p.local_revision == 0 {
                                t!("client.never_synced").into()
                            } else {
                                p.local_revision.to_string()
                            },
                            p.base_url.clone(),
                        ]
                    })
                    .collect();
                table(&t!("client.list.header"), &rows);
            }
        }
        Command::Gateway(GatewayCmd::Remove { gw }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            confirm(&g, &t!("client.remove.confirm", name = p.name()))?;
            c.remove(&p.key).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.removed", name = p.name()));
            }
        }
        Command::Gateway(GatewayCmd::Set {
            gw,
            url,
            name,
            no_verify,
        }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let u = es_client::ProfileUpdate {
                base_url: url,
                name,
                token: None,
            };
            let r = c.update_profile(&p.key, u, !no_verify).await.ex()?;
            if r.plain_http_warning && c.setting("hide_plain_http_warning").await.ex()?.is_none() {
                eprintln!("{}", t!("client.plain_http", url = r.profile.base_url));
            }
            if !g.quiet {
                println!("{}", t!("client.updated"));
            }
        }
        Command::Gateway(GatewayCmd::Token { gw, no_verify }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            if !g.quiet {
                eprintln!("{}", t!("client.token.prompt"));
            }
            let u = es_client::ProfileUpdate {
                token: Some(read_stdin()?),
                ..Default::default()
            };
            c.update_profile(&p.key, u, !no_verify).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.token.replaced"));
            }
        }
        Command::Status { gw } => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let s = c.status(&p.key).await.ex()?;
            let (remote_revision, changes, error) = match s.remote {
                Ok(r) => (Some(r.profile.revision), Some(r.changes), None),
                Err(e) => (None, None, Some(explain(Error::Gateway(e)))),
            };
            if g.json {
                #[derive(Serialize)]
                struct Out {
                    gateway_id: String,
                    local_revision: u64,
                    remote_revision: Option<u64>,
                    added: Option<usize>,
                    updated: Option<usize>,
                    removed: Option<usize>,
                    error: Option<String>,
                }
                json(&Out {
                    gateway_id: s.profile.gateway_id,
                    local_revision: s.local_revision,
                    remote_revision,
                    added: changes.as_ref().map(|c| c.added),
                    updated: changes.as_ref().map(|c| c.updated),
                    removed: changes.as_ref().map(|c| c.removed),
                    error: error.map(msg),
                });
            } else {
                println!("{}", s.profile.name());
                let local = if s.local_revision == 0 {
                    t!("client.never_synced").to_string()
                } else {
                    s.local_revision.to_string()
                };
                println!("{}", t!("client.status.synced", rev = local));
                if let Some(r) = remote_revision {
                    println!("{}", t!("client.status.remote", rev = r));
                }
                match (changes, error) {
                    (Some(ch), _) if ch.added + ch.updated + ch.removed > 0 => {
                        println!(
                            "{}",
                            t!(
                                "client.status.changes",
                                added = ch.added,
                                updated = ch.updated,
                                removed = ch.removed
                            )
                        )
                    }
                    (Some(_), _) => println!("{}", t!("client.status.up_to_date")),
                    (None, Some(e)) => println!("{}", msg(e)),
                    _ => {}
                }
            }
        }
        Command::Sync { gw, on_conflict } => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let backend = running_check(c);
            let prepared = c.prepare(&p, &backend).await.ex()?;
            sync(&g, c, &prepared).await?;
            conflicts(&g, c, &p.key, on_conflict).await?;
        }
        Command::Diff { gw } => {
            let p = c.find(gw.as_deref()).await.ex()?;
            conflicts(&g, c, &p.key, OnConflict::Ask).await?;
        }
        Command::Launch {
            gw,
            offline,
            no_sync,
            on_conflict,
        } => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let backend = PrismBackend::new(ensure_prism(&g, c).await?);
            if offline || no_sync {
                c.start(&p, &backend).await.ex()?;
            } else {
                match c.prepare(&p, &backend).await {
                    Ok(prepared) => {
                        sync(&g, c, &prepared).await?;
                        conflicts(&g, c, &p.key, on_conflict).await?;
                        let p = c.find(Some(&p.key)).await.ex()?;
                        c.start(&p, &backend).await.ex()?;
                    }
                    Err(Error::Gateway(GatewayError::Unreachable(_))) => {
                        eprintln!("{}", t!("client.offline_fallback"));
                        c.start(&p, &backend).await.ex()?;
                    }
                    Err(e) => return Err(explain(e)),
                }
            }
            if !g.quiet {
                println!("{}", t!("client.launched", name = p.name()));
            }
        }
        Command::Optional(OptionalCmd::List { gw }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let v = c.inspector(&p.key).await.ex()?;
            #[derive(Serialize)]
            struct Out {
                item_id: String,
                title: String,
                enabled: bool,
                state: es_client::mods::ModState,
                tags: Vec<String>,
                comment: Option<String>,
            }
            let out: Vec<Out> = v
                .optional
                .into_iter()
                .filter(|m| !m.dependency)
                .map(|m| Out {
                    enabled: m.state == es_client::mods::ModState::On,
                    item_id: m.id,
                    title: m.title,
                    state: m.state,
                    tags: m.tags,
                    comment: m.comment,
                })
                .collect();
            if g.json {
                json(&out);
            } else if out.is_empty() {
                println!("{}", t!("client.optional.empty"));
            } else {
                let rows: Vec<Vec<String>> = out
                    .iter()
                    .map(|o| {
                        vec![
                            o.title.clone(),
                            state_text(&o.state),
                            o.tags.join(", "),
                            o.comment.clone().unwrap_or_default(),
                        ]
                    })
                    .collect();
                table(&t!("client.optional.header"), &rows);
            }
        }
        Command::Optional(OptionalCmd::Enable { args }) => choose(&g, c, args, Choice::On).await?,
        Command::Optional(OptionalCmd::Disable { args }) => {
            choose(&g, c, args, Choice::Kept).await?
        }
        Command::Optional(OptionalCmd::Remove { args }) => choose(&g, c, args, Choice::Off).await?,
        Command::Mods { gw } => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let v = c.inspector(&p.key).await.ex()?;
            if g.json {
                json(&v);
            } else {
                let kinds = [
                    (t!("client.mods.required"), &v.required),
                    (t!("client.mods.optional"), &v.optional),
                    (t!("client.mods.user"), &v.user),
                ];
                let rows: Vec<Vec<String>> = kinds
                    .iter()
                    .flat_map(|(k, list)| {
                        list.iter().map(move |m| {
                            vec![
                                k.to_string(),
                                m.title.clone(),
                                m.version.clone().unwrap_or_default(),
                                state_text(&m.state),
                                m.depends_on.join(", "),
                                m.used_by.join(", "),
                            ]
                        })
                    })
                    .collect();
                table(&t!("client.mods.header"), &rows);
                if !v.live {
                    println!("{}", t!("client.mods.stale"));
                }
            }
        }
        Command::Jvm(JvmCmd::Show { gw }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let v = JvmArgsView::from(&p);
            if g.json {
                json(&v);
            } else {
                let shown = |s: &str| {
                    if s.is_empty() {
                        t!("client.jvm.empty").to_string()
                    } else {
                        s.to_string()
                    }
                };
                println!(
                    "{}",
                    t!("client.jvm.recommended", value = shown(&v.recommended))
                );
                println!(
                    "{}",
                    t!(
                        "client.jvm.override",
                        value = v
                            .override_value
                            .as_deref()
                            .map_or_else(|| t!("client.jvm.none").to_string(), shown)
                    )
                );
                println!(
                    "{}",
                    t!("client.jvm.effective", value = shown(&v.effective))
                );
                for e in &v.diff {
                    match e {
                        Edit::Removed(x) => println!("- {x}"),
                        Edit::Added(x) => println!("+ {x}"),
                        Edit::Same(_) => {}
                    }
                }
            }
        }
        Command::Jvm(JvmCmd::Set { args }) => {
            let (p, rest) = split_gw(c, &args).await?;
            let value = es_core::jvm_args::normalize(&rest[0]);
            c.set_jvm_args_override(&p.key, Some(&value)).await.ex()?;
            c.sync_instance_config(&p.key).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.updated"));
            }
        }
        Command::Jvm(JvmCmd::Reset { gw }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            c.set_jvm_args_override(&p.key, None).await.ex()?;
            c.sync_instance_config(&p.key).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.updated"));
            }
        }
        Command::Usermod(UsermodCmd::Enable { args }) => {
            let (p, rest) = split_gw(c, &args).await?;
            c.set_user_mod_disabled(&p.key, &rest[0], false)
                .await
                .ex()?;
            if !g.quiet {
                println!("{}", t!("client.updated"));
            }
        }
        Command::Usermod(UsermodCmd::Disable { args }) => {
            let (p, rest) = split_gw(c, &args).await?;
            c.set_user_mod_disabled(&p.key, &rest[0], true).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.updated"));
            }
        }
        Command::Usermod(UsermodCmd::List { gw }) => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let mods = c.user_mods(&p.key).await.ex()?;
            if g.json {
                json(&mods);
            } else if mods.is_empty() {
                println!("{}", t!("client.usermod.empty"));
            } else {
                let rows: Vec<Vec<String>> = mods
                    .iter()
                    .map(|m| {
                        let state: String = match &m.state {
                            es_client::UserModState::Enabled => t!("client.usermod.enabled").into(),
                            es_client::UserModState::Disabled(r) => {
                                let k = format!("client.usermod.reason.{r}");
                                t!(k.as_str()).into_owned()
                            }
                            es_client::UserModState::Forced(_) => {
                                t!("client.usermod.forced").into()
                            }
                        };
                        vec![
                            m.mod_id.clone().unwrap_or_default(),
                            m.file_name.clone(),
                            state,
                        ]
                    })
                    .collect();
                table(&t!("client.usermod.header"), &rows);
            }
        }
        Command::Usermod(UsermodCmd::Add { args }) => {
            let (p, rest) = split_gw(c, &args).await?;
            let path = std::path::absolute(&rest[0])?;
            let name = c.add_user_mod(&p.key, &path).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.usermod.added", file = name));
            }
        }
        Command::Usermod(UsermodCmd::Remove { args }) => {
            let (p, rest) = split_gw(c, &args).await?;
            confirm(&g, &t!("client.usermod.remove_confirm", file = rest[0]))?;
            c.remove_user_mod(&p.key, &rest[0]).await.ex()?;
        }
        Command::Usermod(UsermodCmd::Force { args, off }) => {
            let (p, rest) = split_gw(c, &args).await?;
            c.force_user_mod(&p.key, &rest[0], !off).await.ex()?;
            if !g.quiet {
                println!("{}", t!("client.updated"));
            }
        }
        Command::Open { gw } => {
            let p = c.find(gw.as_deref()).await.ex()?;
            let dir = es_client::state::game_dir(&c.data().instance(&p.instance_id));
            std::fs::create_dir_all(&dir)?;
            es_client::host::open_folder(&dir)?;
            if !g.quiet {
                println!("{}", dir.display());
            }
        }
        Command::Locale { value } => match value {
            Some(v) => {
                c.set_setting(crate::gui::LOCALE_KEY, v.as_str())
                    .await
                    .ex()?;
                es_cli::apply(v);
                if !g.quiet {
                    println!("{}", t!("common.locale.saved", setting = v));
                }
            }
            None => {
                let setting = crate::gui::saved_locale(c.data());
                let language = setting.resolve(es_cli::detect().as_deref());
                if g.json {
                    json(&serde_json::json!({ "locale": setting, "language": language }));
                } else {
                    println!(
                        "{}",
                        t!("common.locale.show", setting = setting, language = language)
                    );
                }
            }
        },
        Command::Doctor => {
            let pin = PrismPin::current().ex()?;
            match prism::installed(c.data(), &pin) {
                Some(i) => println!("{}", t!("client.doctor.prism_ok", version = i.version)),
                None => println!("{}", t!("client.doctor.prism_missing")),
            }
            if es_client::secrets::KeyringStore::available() {
                println!("{}", t!("client.doctor.keyring_ok"));
            } else {
                println!("{}", t!("client.doctor.keyring_missing"));
            }
            for p in c.profiles().await.ex()? {
                let r = match c.gateway(&p).await {
                    Ok(gw) => gw.profile().await.map_err(Error::Gateway),
                    Err(e) => Err(e),
                };
                match r {
                    Ok(rp) => println!(
                        "{}",
                        t!(
                            "client.doctor.gateway_ok",
                            name = p.name(),
                            rev = rp.revision
                        )
                    ),
                    Err(e) => {
                        let m = msg(explain(e));
                        println!(
                            "{}",
                            t!("client.doctor.gateway_ng", name = p.name(), error = m)
                        )
                    }
                }
            }
        }
        Command::Version | Command::Completions { .. } => unreachable!(),
    }
    Ok(())
}

#[derive(Serialize)]
struct ProfileOut {
    key: String,
    gateway_id: String,
    /// 表示する名前（`custom_name` があればそれ）
    name: String,
    custom_name: Option<String>,
    server_name: String,
    base_url: String,
    target: es_core::Target,
    server_address: Option<String>,
    instance_id: String,
    local_revision: u64,
    /// 一覧の 3 列の数（前回同期した構成から）
    counts: Option<es_client::mods::ModCounts>,
}

impl ProfileOut {
    fn from(p: &ProfileRow, local_revision: u64) -> ProfileOut {
        ProfileOut {
            key: p.key.clone(),
            gateway_id: p.gateway_id.clone(),
            name: p.name().to_string(),
            custom_name: p.custom_name.clone(),
            server_name: p.server_name.clone(),
            base_url: p.base_url.clone(),
            target: p.target.clone(),
            server_address: p.server_address.clone(),
            instance_id: p.instance_id.clone(),
            local_revision,
            counts: None,
        }
    }
}

fn read_stdin() -> Result<String, Exit> {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s)?;
    let s = s.trim().to_string();
    if s.is_empty() {
        return Err(Exit::Fail(t!("client.token.empty").into()));
    }
    Ok(s)
}

/// 起動中かどうかだけを確かめる（sync では Prism を取らない）
fn running_check(c: &Client) -> PrismBackend {
    PrismBackend::new(prism::PrismInstall {
        dir: c.data().prism(),
        exe: c.data().prism(),
        version: String::new(),
    })
}

async fn ensure_prism(g: &Global, c: &Client) -> Result<prism::PrismInstall, Exit> {
    let pin = PrismPin::current().ex()?;
    if let Some(i) = prism::installed(c.data(), &pin) {
        return Ok(i);
    }
    if !g.quiet {
        eprintln!("{}", t!("client.prism.fetching", version = pin.version));
        eprintln!("{}", t!("client.prism.license"));
    }
    prism::ensure_prism(c.data(), c.http(), &pin, &|_, _| {})
        .await
        .ex()
}

/// 同期で取得した Java の引数の推奨が変わっていれば、差分を出す（上書きしていれば反映されていないことも添える）
fn jvm_change_notice(g: &Global, p: &Prepared) {
    let Some(ch) = &p.jvm_args_change else { return };
    if g.quiet || g.json {
        return;
    }
    let overridden = p.profile.jvm_args_override.is_some();
    println!(
        "{}",
        if overridden {
            t!("client.jvm.changed_overridden")
        } else {
            t!("client.jvm.changed")
        }
    );
    for e in jvm_args::diff(&ch.from, &ch.to) {
        match e {
            Edit::Removed(x) => println!("- {x}"),
            Edit::Added(x) => println!("+ {x}"),
            Edit::Same(_) => {}
        }
    }
}

async fn sync(g: &Global, c: &Client, p: &Prepared) -> CmdResult {
    let plan = &p.plan;
    let nothing = plan.download.is_empty()
        && plan.delete.is_empty()
        && p.state.revision == p.manifest.revision;
    if nothing {
        c.sync_instance_config(&p.profile.key).await.ex()?;
        if !g.quiet && !g.json {
            println!("{}", t!("client.nothing_to_sync"));
        }
        jvm_change_notice(g, p);
        return Ok(());
    }
    if !g.json {
        let ch = &plan.changes;
        println!(
            "{}",
            t!(
                "client.plan",
                added = ch.added,
                updated = ch.updated,
                removed = ch.removed,
                download = bytes(plan.download_bytes),
                total = bytes(plan.total_bytes)
            )
        );
    }
    if !plan.download.is_empty() || !plan.delete.is_empty() {
        confirm(g, &t!("client.plan.confirm"))?;
    }
    let quiet = g.quiet || g.json;
    let st = c
        .apply(p, &move |pr| {
            if let Progress::Download { file, .. } = pr
                && !quiet
            {
                eprintln!("{}", t!("client.downloading", file = file));
            }
        })
        .await
        .ex()?;
    jvm_change_notice(g, p);
    if g.json {
        json(&serde_json::json!({ "revision": st.revision }));
    } else if !g.quiet {
        println!("{}", t!("client.synced", rev = st.revision));
    }
    Ok(())
}

/// 引数が 2 つなら 1 つめが Gateway
async fn split_gw<'a>(c: &Client, args: &'a [String]) -> Result<(ProfileRow, &'a [String]), Exit> {
    if args.len() == 2 {
        Ok((c.find(Some(&args[0])).await.ex()?, &args[1..]))
    } else {
        Ok((c.find(None).await.ex()?, args))
    }
}

/// `[<gw>] <item>...`。先頭が Gateway に一致し、ほかにも引数があれば Gateway として扱う
async fn choose(g: &Global, c: &Client, args: Vec<String>, choice: Choice) -> CmdResult {
    let (p, items) = match c.find(Some(&args[0])).await {
        Ok(p) if args.len() > 1 => (p, &args[1..]),
        _ => (c.find(None).await.ex()?, &args[..]),
    };
    // Gateway に接続できなければ前回同期した構成から探す（無効化と削除は手元だけで行える）
    let v = c.inspector(&p.key).await.ex()?;
    for q in items {
        let ql = q.to_lowercase();
        let hit = v.optional.iter().filter(|m| !m.dependency).find(|m| {
            let id = es_core::ItemId(m.id.clone());
            m.id == *q || id.modrinth_project() == Some(q) || m.title.to_lowercase() == ql
        });
        let Some(item) = hit else {
            return Err(Exit::Fail(t!("client.optional.not_found", item = q).into()));
        };
        let id = es_core::ItemId(item.id.clone());
        let applied = c.set_optional(&p.key, &id, choice).await.ex()?;
        if !g.quiet {
            let m = match applied {
                Applied::Now => t!("client.optional.applied", item = item.title),
                Applied::Reserved => t!("client.optional.reserved", item = item.title),
                Applied::Recorded => t!("client.optional.recorded", item = item.title),
            };
            println!("{m}");
        }
    }
    Ok(())
}

fn state_text(s: &ModState) -> String {
    let k = match s {
        ModState::Present => "present",
        ModState::Pending => "pending",
        ModState::On => "on",
        ModState::Kept => "kept",
        ModState::Off => "off",
        ModState::KeptBecauseUsed(by) => {
            return t!("client.mods.state.kept_because_used", by = by.join(", ")).into();
        }
        ModState::Enabled => "enabled",
        ModState::AutoDisabled(r) => {
            let k = format!("client.usermod.reason.{r}");
            return t!(k.as_str()).into_owned();
        }
        ModState::Forced(_) => "forced",
        ModState::UserDisabled => "user_disabled",
    };
    let k = format!("client.mods.state.{k}");
    t!(k.as_str()).into_owned()
}

/// 設定ファイルの差分。対話では変更箇所ごとに y / n で選ぶ
async fn conflicts(g: &Global, c: &Client, key: &str, mode: OnConflict) -> CmdResult {
    use es_client::diff::{By, Side};
    use es_client::launch::Resolution;
    use std::io::{BufRead, IsTerminal, Write};
    let list = c.conflicts(key).await.ex()?;
    if list.is_empty() {
        if mode == OnConflict::Ask && !g.quiet && !g.json {
            println!("{}", t!("client.diff.none"));
        }
        return Ok(());
    }
    let ask = |q: &str| -> Result<bool, Exit> {
        print!("{q} ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        Ok(matches!(line.trim(), "y" | "Y" | "yes" | "t"))
    };
    for cf in list {
        let r = match mode {
            OnConflict::Keep => Resolution::All(Side::Mine),
            OnConflict::Theirs => Resolution::All(Side::Theirs),
            OnConflict::Fail => {
                return Err(Exit::Decide(
                    t!("client.diff.pending", path = cf.path).into(),
                ));
            }
            OnConflict::Ask if g.yes || !std::io::stdin().is_terminal() => {
                return Err(Exit::Decide(
                    t!("client.diff.pending", path = cf.path).into(),
                ));
            }
            OnConflict::Ask => {
                println!("{}", t!("client.diff.file", path = cf.path));
                if cf.binary {
                    let theirs = ask(&t!(
                        "client.diff.binary",
                        mine = bytes(cf.mine_size),
                        theirs = bytes(cf.theirs_size)
                    ))?;
                    Resolution::All(if theirs { Side::Theirs } else { Side::Mine })
                } else {
                    let mut choices = Vec::new();
                    for h in &cf.hunks {
                        let by = match h.by {
                            By::Gateway => t!("client.diff.by_gateway"),
                            By::Me => t!("client.diff.by_me"),
                            By::Both => t!("client.diff.by_both"),
                        };
                        println!("@@ {} {} @@", t!("client.diff.line", line = h.line), by);
                        for l in &h.mine {
                            println!("- {l}");
                        }
                        for l in &h.theirs {
                            println!("+ {l}");
                        }
                        choices.push(if ask(&t!("client.diff.take"))? {
                            Side::Theirs
                        } else {
                            Side::Mine
                        });
                    }
                    Resolution::Hunks(choices)
                }
            }
        };
        c.resolve(key, &cf.item_id, r).await.ex()?;
        if !g.quiet {
            println!("{}", t!("client.diff.resolved", path = cf.path));
        }
    }
    Ok(())
}
