use es_api::admin::*;
use es_core::{InstallReason, Item, ItemId, Requirement, Target};
use es_server::paths::DataDir;
use rust_i18n::t;
use serde_json::Value;

use crate::cli::*;
use crate::client::AdminClient;
use crate::output::{self, confirm, json, table};
use crate::{CmdResult, Exit};

pub async fn run(cli: Cli) -> CmdResult {
    let g = cli.g.clone();
    let data = DataDir::resolve(g.data_dir.clone());
    match cli.command {
        Command::Serve {
            listen,
            admin_listen,
        } => crate::serve::serve(data, listen, admin_listen, g.verbose).await,
        Command::Version => {
            println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"));
            if let Some((v, page)) = crate::update::check().await {
                println!("{}", t!("common.update_available", version = v, url = page));
            }
            Ok(())
        }
        Command::Completions { shell } => {
            clap_complete::generate(
                shell,
                &mut crate::cli::command(),
                "end-gateway",
                &mut std::io::stdout(),
            );
            Ok(())
        }
        Command::Config(c) => config(&g, &data, c).await,
        Command::Locale { value } => locale(&g, &data, value).await,
        Command::Service(s) => crate::service::handle(s, g.data_dir.clone()),
        other => {
            let c = AdminClient::new(&data)?;
            admin(&g, &c, other).await
        }
    }
}

async fn config(g: &Global, data: &DataDir, cmd: ConfigCmd) -> CmdResult {
    // Gateway が止まっていても設定ファイルを直接扱えるようにする
    let client = AdminClient::new(data)?;
    match cmd {
        ConfigCmd::Show => {
            let r: ConfigResponse = match client.get("/config").await {
                Ok(r) => r,
                Err(_) => {
                    let c = es_server::config::Config::load(data)?;
                    ConfigResponse {
                        listen: c.listen.to_string(),
                        admin_listen: c.admin_listen.to_string(),
                        public_url: c.public_url,
                        locale: c.locale,
                    }
                }
            };
            if g.json {
                json(&r);
            } else {
                println!(
                    "listen = {}\nadmin_listen = {}\npublic_url = {}\nlocale = {}",
                    r.listen,
                    r.admin_listen,
                    r.public_url.unwrap_or_default(),
                    r.locale
                );
            }
        }
        ConfigCmd::Set { key, value } => {
            let req = ConfigSetRequest {
                key: key.clone(),
                value: value.clone(),
            };
            match client.patch::<ConfigResponse, _>("/config", &req).await {
                Ok(_) => {}
                Err(Exit::Fail(m)) if m == client.not_running() => {
                    let mut c = es_server::config::Config::load(data)?;
                    c.set(&key, &value)?;
                    c.save(data)?;
                }
                Err(e) => return Err(e),
            }
            if key == "locale" {
                es_cli::apply(value.parse().unwrap_or_default());
            }
            if !g.quiet {
                println!("{}", t!("server.config.saved"));
            }
        }
    }
    Ok(())
}

/// `locale`: 表示の言語。値が無ければ今の設定を表示し、あれば `config set locale` と同じく保存する
async fn locale(g: &Global, data: &DataDir, value: Option<es_core::Locale>) -> CmdResult {
    let Some(v) = value else {
        let setting = es_server::config::Config::read_locale(data);
        let language = setting.resolve(es_cli::detect().as_deref());
        if g.json {
            json(&serde_json::json!({ "locale": setting, "language": language }));
        } else {
            println!(
                "{}",
                t!("common.locale.show", setting = setting, language = language)
            );
        }
        return Ok(());
    };
    let client = AdminClient::new(data)?;
    let req = ConfigSetRequest {
        key: "locale".into(),
        value: v.to_string(),
    };
    match client.patch::<ConfigResponse, _>("/config", &req).await {
        Ok(_) => {}
        Err(Exit::Fail(m)) if m == client.not_running() => {
            let mut c = es_server::config::Config::load(data)?;
            c.locale = v;
            c.save(data)?;
        }
        Err(e) => return Err(e),
    }
    es_cli::apply(v);
    if !g.quiet {
        println!("{}", t!("common.locale.saved", setting = v));
    }
    Ok(())
}

fn state(s: &GatewaySummary) -> String {
    if s.enabled {
        t!("server.state.enabled").into()
    } else {
        t!("server.state.disabled").into()
    }
}

fn revision(s: &GatewaySummary) -> String {
    let p = s
        .published_revision
        .map(|r| r.to_string())
        .unwrap_or_else(|| "-".into());
    match s.written_revision {
        Some(w) => t!("server.revision.pending", published = p, written = w).into(),
        None => p,
    }
}

/// `<item>` を項目に直す: item_id、project ID、slug を含むパス名、タイトル（大文字小文字を区別しない）
fn find_item(items: &[Item], q: &str) -> Result<ItemId, Exit> {
    let ql = q.to_lowercase();
    let hit = items
        .iter()
        .find(|i| i.item_id.as_str() == q || i.item_id.modrinth_project() == Some(q))
        .or_else(|| {
            items
                .iter()
                .find(|i| i.title.to_lowercase() == ql || i.file_name().to_lowercase() == ql)
        });
    hit.map(|i| i.item_id.clone())
        .ok_or_else(|| Exit::Fail(t!("server.mod.not_found", item = q).into()))
}

/// プレビュー → 確認 → 本実行
async fn change(
    g: &Global,
    c: &AdminClient,
    id: &str,
    ops: Vec<ChangeOp>,
    write_only: bool,
) -> CmdResult {
    let path = format!("/gateways/{id}/changes");
    let dry: ChangeResponse = c
        .post(
            &path,
            &ChangeRequest {
                ops: ops.clone(),
                dry_run: true,
                publish: !write_only,
            },
        )
        .await?;
    if dry.preview.is_empty() {
        if g.json {
            json(&dry);
        } else {
            println!("{}", t!("common.no_changes"));
        }
        return Ok(());
    }
    if !g.json {
        output::preview(&dry.preview);
    }
    let q = if write_only {
        t!("server.change.confirm_write_only")
    } else {
        t!("server.change.confirm")
    };
    confirm(g, &q)?;
    let r: ChangeResponse = c
        .post(
            &path,
            &ChangeRequest {
                ops,
                dry_run: false,
                publish: !write_only,
            },
        )
        .await?;
    if g.json {
        json(&r);
    } else if !g.quiet {
        let rev = r.revision.unwrap_or_default();
        if r.published {
            println!("{}", t!("server.change.published", revision = rev));
        } else {
            println!("{}", t!("server.change.written", revision = rev, id = id));
        }
    }
    Ok(())
}

async fn admin(g: &Global, c: &AdminClient, cmd: Command) -> CmdResult {
    match cmd {
        Command::Gui { no_open } => {
            let r: GuiTokenResponse = c.post("/gui-token", &Value::Null).await?;
            let url = format!("http://{}/#t={}", c.addr(), r.token);
            if g.json {
                json(&serde_json::json!({ "url": url }));
            } else {
                println!("{}\n{url}", t!("server.gui.url"));
            }
            if !no_open {
                let opener = if cfg!(windows) {
                    "explorer"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = std::process::Command::new(opener)
                    .arg(&url)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
            }
        }
        Command::List => {
            let list: Vec<GatewaySummary> = c.get("/gateways").await?;
            if g.json {
                json(&list);
            } else if list.is_empty() {
                println!("{}", t!("server.list.empty"));
            } else {
                let rows: Vec<Vec<String>> = list
                    .iter()
                    .map(|s| {
                        vec![
                            s.gateway_id.clone(),
                            s.display_name.clone(),
                            output::target(&s.target),
                            s.mod_count.to_string(),
                            state(s),
                            revision(s),
                        ]
                    })
                    .collect();
                table(&t!("server.list.header"), &rows);
            }
        }
        Command::Register {
            id,
            dir,
            name,
            server_address,
            mc,
            loader,
            loader_version,
        } => {
            let dir = std::path::absolute(&dir)?;
            let target = match (mc, loader, loader_version) {
                (Some(mc), Some(l), Some(lv)) => Target {
                    mc_version: mc,
                    loader: l.into(),
                    loader_version: lv,
                },
                _ => {
                    let d: DetectResponse = c
                        .post(
                            "/detect",
                            &DetectRequest {
                                dir: dir.to_string_lossy().into(),
                            },
                        )
                        .await?;
                    let Some(t) = d.target else {
                        return Err(Exit::Fail(t!("server.detect.not_found").into()));
                    };
                    if !g.json {
                        println!(
                            "{}",
                            t!(
                                "server.detect.found",
                                mc = t.mc_version,
                                loader = t.loader,
                                loader_version = t.loader_version
                            )
                        );
                        for n in &d.notes {
                            println!("  {n}");
                        }
                    }
                    t
                }
            };
            confirm(g, &t!("server.register.confirm", id = id))?;
            let req = RegisterRequest {
                gateway_id: id.clone(),
                dir: dir.to_string_lossy().into(),
                display_name: name.unwrap_or_else(|| id.clone()),
                target: Some(target),
                server_address,
            };
            let r: RegisterResponse = c.post("/gateways", &req).await?;
            if g.json {
                json(&r);
            } else {
                println!("{}", t!("server.register.done", id = id));
                println!("{}\n{}", t!("server.connection_code"), r.connection_code);
                let cfg: ConfigResponse = c.get("/config").await?;
                if cfg.public_url.is_none() {
                    eprintln!("{}", t!("server.register.no_public_url"));
                }
            }
        }
        Command::Show { id } => {
            let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
            if g.json {
                json(&d);
            } else {
                let s = &d.summary;
                println!("{} ({})", s.display_name, s.gateway_id);
                println!("  {}", output::target(&s.target));
                println!("  {}", s.dir);
                if let Some(a) = &s.server_address {
                    println!("  {a}");
                }
                println!("  {} / {} / MOD {}", state(s), revision(s), s.mod_count);
                if let Some(m) = &s.disabled_message {
                    println!("  {m}");
                }
            }
        }
        Command::Set {
            id,
            name,
            server_address,
        } => {
            let req = UpdateGatewayRequest {
                display_name: name,
                server_address: server_address.map(Some),
                ..Default::default()
            };
            let s: GatewaySummary = c.patch(&format!("/gateways/{id}"), &req).await?;
            done(g, &s);
        }
        Command::Enable { id } => {
            let s: GatewaySummary = c
                .patch(
                    &format!("/gateways/{id}"),
                    &UpdateGatewayRequest {
                        enabled: Some(true),
                        ..Default::default()
                    },
                )
                .await?;
            done(g, &s);
        }
        Command::Disable { id, message } => {
            let req = UpdateGatewayRequest {
                enabled: Some(false),
                disabled_message: Some(message),
                ..Default::default()
            };
            let s: GatewaySummary = c.patch(&format!("/gateways/{id}"), &req).await?;
            done(g, &s);
        }
        Command::Unregister { id, purge_files } => {
            let _: GatewaySummary = c
                .get::<GatewayDetail>(&format!("/gateways/{id}"))
                .await
                .map(|d| d.summary)?;
            if !g.yes {
                let typed = output::prompt(g, &t!("server.unregister.prompt", id = id))?;
                if typed != id {
                    return Err(Exit::Fail(t!("server.unregister.mismatch").into()));
                }
            }
            let _: Value = c
                .delete(&format!("/gateways/{id}?purge_files={purge_files}"))
                .await?;
            if !g.quiet {
                println!("{}", t!("server.unregister.done", id = id));
            }
        }
        Command::Detect { id, dir } => {
            let (dir, confirmed) = match (id, dir) {
                (_, Some(d)) => (std::path::absolute(d)?.to_string_lossy().into_owned(), None),
                (Some(id), None) => {
                    let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
                    (d.summary.dir.clone(), Some(d.summary.target))
                }
                // clap が <id> と --dir のどちらかを求める
                (None, None) => unreachable!("<id> or --dir is required"),
            };
            let d: DetectResponse = c.post("/detect", &DetectRequest { dir }).await?;
            if g.json {
                json(&d);
                return Ok(());
            }
            match &d.target {
                Some(t) => println!(
                    "{}",
                    t!(
                        "server.detect.found",
                        mc = t.mc_version,
                        loader = t.loader,
                        loader_version = t.loader_version
                    )
                ),
                None => println!("{}", t!("server.detect.not_found")),
            }
            for n in &d.notes {
                println!("  {n}");
            }
            if let (Some(t), Some(conf)) = (&d.target, confirmed) {
                if *t == conf {
                    println!("{}", t!("server.detect.same"));
                } else {
                    println!(
                        "{}",
                        t!("server.detect.differs", confirmed = output::target(&conf))
                    );
                }
            }
        }
        Command::Retarget {
            id,
            mc,
            loader_version,
            w,
        } => {
            change(
                g,
                c,
                &id,
                vec![ChangeOp::Retarget {
                    mc_version: mc,
                    loader_version,
                }],
                w.write_only,
            )
            .await?;
        }
        Command::Token(TokenCmd::Rotate { id }) => {
            confirm(g, &t!("server.token.rotated"))?;
            let r: TokenResponse = c
                .post(&format!("/gateways/{id}/token"), &Value::Null)
                .await?;
            if g.json {
                json(&r);
            } else {
                println!("{}\n{}", t!("server.connection_code"), r.connection_code);
            }
        }
        Command::JvmArgs(cmd) => {
            let r: JvmArgsResponse = match cmd {
                JvmArgsCmd::Show { id } => c.get(&format!("/gateways/{id}/jvm-args")).await?,
                JvmArgsCmd::Set { id, args } => {
                    c.put(
                        &format!("/gateways/{id}/jvm-args"),
                        &SetJvmArgsRequest { raw: args },
                    )
                    .await?
                }
            };
            if g.json {
                json(&r);
            } else {
                if let Some(w) = &r.warning {
                    eprintln!("{}", t!("server.jvm_args.warning", warning = w));
                }
                if r.raw.is_empty() {
                    println!("{}", t!("server.jvm_args.empty"));
                } else {
                    println!("{}", r.raw.trim_end());
                }
            }
        }
        Command::Token(TokenCmd::Show { id }) => {
            let r: TokenInfo = c.get(&format!("/gateways/{id}/token")).await?;
            if g.json {
                json(&r);
            } else {
                let used = r
                    .last_used_at
                    .clone()
                    .unwrap_or_else(|| t!("server.token.never").into());
                println!(
                    "{}",
                    t!("server.token.info", created = r.created_at, used = used)
                );
            }
        }
        Command::Mod(ModCmd::List { id }) => {
            let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
            if g.json {
                json(&d.items);
            } else if d.items.is_empty() {
                println!("{}", t!("server.mod.empty"));
            } else {
                let mark = |b: bool| {
                    if b {
                        "✓".to_string()
                    } else {
                        "—".to_string()
                    }
                };
                let rows: Vec<Vec<String>> = d
                    .items
                    .iter()
                    .map(|i| {
                        let env = i.env();
                        vec![
                            i.title.clone(),
                            i.mod_info
                                .as_ref()
                                .map(|m| m.version.version_number.clone())
                                .unwrap_or_default(),
                            if i.reason == InstallReason::Explicit {
                                t!("server.mod.explicit").into()
                            } else {
                                t!("server.mod.dependency").into()
                            },
                            mark(env.server != es_core::EnvSupport::Unsupported),
                            mark(env.client != es_core::EnvSupport::Unsupported),
                            if i.requirement == Requirement::Required {
                                t!("server.mod.required").into()
                            } else {
                                t!("server.mod.optional").into()
                            },
                        ]
                    })
                    .collect();
                table(&t!("server.mod.header"), &rows);
            }
        }
        Command::Mod(ModCmd::Add {
            id,
            projects,
            optional,
            tags,
            comment,
            w,
        }) => {
            let requirement = if optional {
                Requirement::Optional
            } else {
                Requirement::Required
            };
            let ops = projects
                .into_iter()
                .map(|p| ChangeOp::AddModrinth {
                    project: p,
                    requirement,
                    tags: tags.clone(),
                    comment: comment.clone(),
                })
                .collect();
            change(g, c, &id, ops, w.write_only).await?;
        }
        Command::Mod(ModCmd::Outdated { id }) => {
            let r: Vec<OutdatedItem> = c.get(&format!("/gateways/{id}/outdated")).await?;
            if g.json {
                json(&r);
            } else if r.is_empty() {
                println!("{}", t!("server.outdated.none"));
            } else {
                for o in &r {
                    println!(
                        "{}",
                        t!(
                            "server.preview.updated",
                            title = o.title,
                            from = o.from,
                            to = o.to
                        )
                    );
                }
            }
        }
        Command::Mod(ModCmd::Update { id, items, w }) => {
            let item_ids = if items.is_empty() {
                None
            } else {
                let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
                Some(
                    items
                        .iter()
                        .map(|q| find_item(&d.items, q))
                        .collect::<Result<Vec<_>, _>>()?,
                )
            };
            change(g, c, &id, vec![ChangeOp::Update { item_ids }], w.write_only).await?;
        }
        Command::Mod(ModCmd::Upload {
            id,
            jars,
            optional,
            tags,
            comment,
            server_only,
            w,
        }) => {
            let requirement = if optional {
                Requirement::Optional
            } else {
                Requirement::Required
            };
            let env = server_only.then_some(es_core::Env {
                client: es_core::EnvSupport::Unsupported,
                server: es_core::EnvSupport::Required,
            });
            let mut ops = Vec::new();
            for jar in jars {
                let name = jar
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let bytes = std::fs::read(&jar)?;
                let q: String = name
                    .bytes()
                    .map(|b| {
                        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
                            (b as char).to_string()
                        } else {
                            format!("%{b:02X}")
                        }
                    })
                    .collect();
                let r: UploadResponse = c.upload(&format!("/uploads?name={q}"), bytes).await?;
                ops.push(ChangeOp::AddCustom {
                    sha512: r.sha512,
                    requirement,
                    tags: tags.clone(),
                    comment: comment.clone(),
                    env,
                });
            }
            change(g, c, &id, ops, w.write_only).await?;
        }
        Command::Mod(ModCmd::Remove { id, items, w }) => {
            let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
            let ops = items
                .iter()
                .map(|q| find_item(&d.items, q).map(|item_id| ChangeOp::Remove { item_id }))
                .collect::<Result<_, _>>()?;
            change(g, c, &id, ops, w.write_only).await?;
        }
        Command::Mod(ModCmd::Set {
            id,
            item,
            required,
            optional,
            tags,
            comment,
            w,
        }) => {
            let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
            let item_id = find_item(&d.items, &item)?;
            let requirement = match (required, optional) {
                (true, _) => Some(Requirement::Required),
                (_, true) => Some(Requirement::Optional),
                _ => None,
            };
            let op = ChangeOp::Set {
                item_id,
                requirement,
                tags,
                comment: comment.map(Some),
            };
            change(g, c, &id, vec![op], w.write_only).await?;
        }
        Command::File(FileCmd::List { id }) => {
            let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
            let files: Vec<&Item> = d
                .items
                .iter()
                .filter(|i| i.kind == es_core::ItemKind::File)
                .collect();
            if g.json {
                json(&files);
            } else if files.is_empty() {
                println!("{}", t!("server.file.empty"));
            } else {
                let rows: Vec<Vec<String>> = files
                    .iter()
                    .map(|i| {
                        let policy = match i.file.as_ref().map(|f| f.policy) {
                            Some(es_core::SyncPolicy::Always) => t!("server.file.always"),
                            _ => t!("server.file.once"),
                        };
                        let req = if i.requirement == Requirement::Required {
                            t!("server.mod.required")
                        } else {
                            t!("server.mod.optional")
                        };
                        vec![
                            i.path.clone(),
                            policy.into(),
                            req.into(),
                            i.size.to_string(),
                        ]
                    })
                    .collect();
                table(&t!("server.file.header"), &rows);
            }
        }
        Command::File(FileCmd::Add {
            id,
            source,
            r#as,
            policy,
            optional,
            w,
        }) => {
            let policy = match policy {
                PolicyArg::Always => es_core::SyncPolicy::Always,
                PolicyArg::Once => es_core::SyncPolicy::Once,
            };
            let requirement = if optional {
                Requirement::Optional
            } else {
                Requirement::Required
            };
            let mut files = Vec::new();
            if source.is_dir() {
                let mut stack = vec![source.clone()];
                while let Some(d) = stack.pop() {
                    for e in std::fs::read_dir(&d)?.flatten() {
                        let p = e.path();
                        if p.is_dir() {
                            stack.push(p);
                        } else {
                            let rel = p
                                .strip_prefix(&source)
                                .expect("under source")
                                .to_string_lossy()
                                .replace('\\', "/");
                            files.push((p, format!("{}/{rel}", r#as.trim_end_matches('/'))));
                        }
                    }
                }
                files.sort_by(|a, b| a.1.cmp(&b.1));
            } else {
                files.push((source.clone(), r#as.clone()));
            }
            let mut ops = Vec::new();
            for (local, target) in files {
                let name = local
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let q: String = name
                    .bytes()
                    .map(|b| {
                        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
                            (b as char).to_string()
                        } else {
                            format!("%{b:02X}")
                        }
                    })
                    .collect();
                let r: UploadResponse = c
                    .upload(
                        &format!("/uploads?kind=file&name={q}"),
                        std::fs::read(&local)?,
                    )
                    .await?;
                ops.push(ChangeOp::AddFile {
                    sha512: r.sha512,
                    path: target,
                    policy,
                    requirement,
                });
            }
            change(g, c, &id, ops, w.write_only).await?;
        }
        Command::File(FileCmd::Remove { id, paths, w }) => {
            let d: GatewayDetail = c.get(&format!("/gateways/{id}")).await?;
            let ops = paths
                .iter()
                .map(|p| {
                    d.items
                        .iter()
                        .find(|i| i.kind == es_core::ItemKind::File && &i.path == p)
                        .map(|i| ChangeOp::Remove {
                            item_id: i.item_id.clone(),
                        })
                        .ok_or_else(|| Exit::Fail(t!("server.mod.not_found", item = p).into()))
                })
                .collect::<Result<_, _>>()?;
            change(g, c, &id, ops, w.write_only).await?;
        }
        Command::Publish { id } => {
            let r: Value = c
                .post(&format!("/gateways/{id}/publish"), &Value::Null)
                .await?;
            if g.json {
                json(&r);
            } else if !g.quiet {
                println!("{}", t!("server.publish.done", revision = r["revision"]));
            }
        }
        Command::Discard { id } => {
            let r: Value = c
                .post(&format!("/gateways/{id}/discard"), &Value::Null)
                .await?;
            if g.json {
                json(&r);
            } else if !g.quiet {
                println!("{}", t!("server.discard.done", revision = r["revision"]));
            }
        }
        Command::Revision(RevisionCmd::List { id }) => {
            let r: Vec<RevisionInfo> = c.get(&format!("/gateways/{id}/revisions")).await?;
            if g.json {
                json(&r);
            } else {
                for x in r {
                    let st = match x.state {
                        RevisionState::Published => "published",
                        RevisionState::Written => "written",
                    };
                    println!(
                        "{}\t{st}\t{}\t{}",
                        x.revision,
                        x.created_at,
                        x.note.unwrap_or_default()
                    );
                }
            }
        }
        Command::Untracked(UntrackedCmd::List { id }) => {
            let r: UntrackedResponse = c.get(&format!("/gateways/{id}/untracked")).await?;
            if g.json {
                json(&r);
            } else if r.files.is_empty() {
                println!("{}", t!("server.untracked.none"));
            } else {
                let rows: Vec<Vec<String>> = r
                    .files
                    .iter()
                    .map(|f| {
                        let k = format!("server.untracked.reason.{}", f.reason);
                        vec![
                            f.file.clone(),
                            t!(k.as_str()).into_owned(),
                            f.modrinth
                                .as_ref()
                                .map(|m| format!("{} {}", m.title, m.version_number))
                                .unwrap_or_else(|| t!("server.untracked.not_found").into()),
                        ]
                    })
                    .collect();
                table(&t!("server.untracked.header"), &rows);
            }
        }
        Command::Untracked(UntrackedCmd::Restore { id, file }) => {
            let _: Value = c
                .post(
                    &format!("/gateways/{id}/untracked/restore"),
                    &serde_json::json!({ "file": file }),
                )
                .await?;
            if !g.quiet {
                println!("{}", t!("server.updated"));
            }
        }
        Command::Untracked(UntrackedCmd::Import { id, skip, r#as, w }) => {
            let r: UntrackedResponse = c.get(&format!("/gateways/{id}/untracked")).await?;
            let mut decided: std::collections::BTreeMap<String, String> =
                std::collections::BTreeMap::new();
            for a in &r#as {
                let (f, k) = a
                    .split_once('=')
                    .ok_or_else(|| Exit::Fail(t!("server.untracked.bad_as", value = a).into()))?;
                decided.insert(f.to_string(), k.to_string());
            }
            let mut ops = Vec::new();
            let mut undecided = Vec::new();
            // 手で変えられた Gateway のファイルは取り込まない（untracked restore で戻す）
            for f in r.files.iter().filter(|f| f.reason == "unmanaged") {
                let kind = match (decided.get(&f.file).map(String::as_str), &f.modrinth) {
                    (Some("skip"), _) => {
                        let _: Value = c
                            .post(
                                &format!("/gateways/{id}/untracked/ignore"),
                                &IgnoreRequest {
                                    sha512: f.sha512.clone(),
                                },
                            )
                            .await?;
                        continue;
                    }
                    (Some("custom"), _) => ImportAs::Custom,
                    (Some("server-only"), _) => ImportAs::ServerOnly,
                    (Some(other), _) => {
                        return Err(Exit::Fail(
                            t!("server.untracked.bad_kind", file = f.file, kind = other).into(),
                        ));
                    }
                    (None, Some(_)) if skip.contains(&f.file) => continue,
                    (None, Some(_)) => ImportAs::Modrinth,
                    (None, None) => {
                        undecided.push(f.file.clone());
                        continue;
                    }
                };
                ops.push(ChangeOp::Import {
                    file: f.file.clone(),
                    r#as: kind,
                });
            }
            if !ops.is_empty() {
                change(g, c, &id, ops, w.write_only).await?;
            }
            if !undecided.is_empty() {
                return Err(Exit::Decide(
                    t!("server.untracked.undecided", files = undecided.join(", ")).into(),
                ));
            }
        }
        Command::Revision(RevisionCmd::Rollback { id, revision, w }) => {
            change(
                g,
                c,
                &id,
                vec![ChangeOp::Rollback { revision }],
                w.write_only,
            )
            .await?;
        }
        Command::Serve { .. }
        | Command::Version
        | Command::Completions { .. }
        | Command::Config(_)
        | Command::Locale { .. }
        | Command::Service(_) => unreachable!(),
    }
    Ok(())
}

fn done(g: &Global, s: &GatewaySummary) {
    if g.json {
        json(s);
    } else if !g.quiet {
        println!("{}", t!("server.updated"));
    }
}
