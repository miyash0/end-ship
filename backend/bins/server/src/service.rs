//! OS のサービスとしての登録（gateway-process-and-deployment 4.1）
use std::path::{Path, PathBuf};
use std::process::Command;

use rust_i18n::t;

use crate::cli::{Platform, ServiceCmd};
use crate::{CmdResult, Exit};

pub const NAME: &str = "end-ship-gateway";
const LAUNCHD_LABEL: &str = "io.github.end-ship.gateway";
const WINDOWS_TASK: &str = "End Ship Gateway";

fn systemd_quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    )
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn systemd_unit(exe: &Path, data: &Path, run_as: Option<&str>, user_mode: bool) -> String {
    let mut s = String::from(
        "[Unit]\nDescription=End Ship Gateway\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\n",
    );
    s.push_str(&format!(
        "ExecStart={} --data-dir {} serve\n",
        systemd_quote(&exe.to_string_lossy()),
        systemd_quote(&data.to_string_lossy())
    ));
    s.push_str("Restart=on-failure\nRestartSec=5\n");
    if !user_mode && let Some(u) = run_as {
        s.push_str(&format!("User={u}\n"));
    }
    s.push_str(&format!(
        "\n[Install]\nWantedBy={}\n",
        if user_mode {
            "default.target"
        } else {
            "multi-user.target"
        }
    ));
    s
}

pub fn launchd_plist(exe: &Path, data: &Path) -> String {
    let log = data.join("logs").join("launchd.log");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LAUNCHD_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>--data-dir</string>
    <string>{}</string>
    <string>serve</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardErrorPath</key>
  <string>{}</string>
</dict>
</plist>
"#,
        xml(&exe.to_string_lossy()),
        xml(&data.to_string_lossy()),
        xml(&log.to_string_lossy())
    )
}

pub fn windows_task_args(exe: &Path, data: &Path) -> Vec<String> {
    let tr = format!(
        "\"{}\" --data-dir \"{}\" serve",
        exe.display(),
        data.display()
    );
    [
        "/Create",
        "/F",
        "/TN",
        WINDOWS_TASK,
        "/SC",
        "ONSTART",
        "/RU",
        "SYSTEM",
        "/TR",
        &tr,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn current_platform() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

fn run(cmd: &str, args: &[&str]) -> CmdResult {
    let status = Command::new(cmd)
        .args(args)
        .status()
        .map_err(|e| Exit::Fail(format!("{cmd}: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Exit::Fail(format!(
            "{cmd} {} failed ({status})",
            args.join(" ")
        )))
    }
}

fn systemd_path(user_mode: bool) -> PathBuf {
    if user_mode {
        directories::BaseDirs::new()
            .map(|b| b.config_dir().join("systemd/user"))
            .unwrap_or_default()
            .join(format!("{NAME}.service"))
    } else {
        PathBuf::from(format!("/etc/systemd/system/{NAME}.service"))
    }
}

fn launchd_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|b| b.home_dir().join("Library/LaunchAgents"))
        .unwrap_or_default()
        .join(format!("{LAUNCHD_LABEL}.plist"))
}

pub fn handle(cmd: ServiceCmd, data_flag: Option<PathBuf>) -> CmdResult {
    let exe = std::env::current_exe()?;
    match cmd {
        ServiceCmd::Install {
            print,
            platform,
            user,
            run_as,
        } => {
            let platform = platform.unwrap_or_else(current_platform);
            // システムのサービスの既定のデータディレクトリ
            let data = match (&data_flag, platform, user) {
                (Some(d), _, _) => std::path::absolute(d)?,
                (None, Platform::Linux, false) => PathBuf::from("/var/lib/end-ship-gateway"),
                (None, _, _) => es_server::paths::DataDir::resolve(None)
                    .root()
                    .to_path_buf(),
            };
            let run_as = run_as.or_else(|| std::env::var("SUDO_USER").ok());
            match platform {
                Platform::Linux => {
                    let unit = systemd_unit(&exe, &data, run_as.as_deref(), user);
                    if print {
                        print!("{unit}");
                        return Ok(());
                    }
                    let path = systemd_path(user);
                    if let Some(p) = path.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    std::fs::write(&path, unit).map_err(|e| {
                        Exit::Fail(
                            t!(
                                "server.service.write_failed",
                                path = path.display(),
                                error = e
                            )
                            .into(),
                        )
                    })?;
                    let ctl: Vec<&str> = if user { vec!["--user"] } else { vec![] };
                    run("systemctl", &[ctl.as_slice(), &["daemon-reload"]].concat())?;
                    run(
                        "systemctl",
                        &[ctl.as_slice(), &["enable", "--now", NAME]].concat(),
                    )?;
                    println!(
                        "{}",
                        t!(
                            "server.service.installed",
                            path = path.display(),
                            data = data.display()
                        )
                    );
                }
                Platform::Macos => {
                    let plist = launchd_plist(&exe, &data);
                    if print {
                        print!("{plist}");
                        return Ok(());
                    }
                    let path = launchd_path();
                    if let Some(p) = path.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    std::fs::create_dir_all(data.join("logs"))?;
                    std::fs::write(&path, plist)?;
                    run("launchctl", &["load", "-w", &path.to_string_lossy()])?;
                    println!(
                        "{}",
                        t!(
                            "server.service.installed",
                            path = path.display(),
                            data = data.display()
                        )
                    );
                }
                Platform::Windows => {
                    let args = windows_task_args(&exe, &data);
                    if print {
                        println!(
                            "schtasks {}",
                            args.iter()
                                .map(|a| if a.contains(' ') {
                                    format!("\"{}\"", a.replace('"', "\\\""))
                                } else {
                                    a.clone()
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        );
                        return Ok(());
                    }
                    let a: Vec<&str> = args.iter().map(String::as_str).collect();
                    run("schtasks", &a)?;
                    println!(
                        "{}",
                        t!(
                            "server.service.installed",
                            path = WINDOWS_TASK,
                            data = data.display()
                        )
                    );
                }
            }
        }
        ServiceCmd::Uninstall { user } => match current_platform() {
            Platform::Linux => {
                let ctl: Vec<&str> = if user { vec!["--user"] } else { vec![] };
                let _ = run(
                    "systemctl",
                    &[ctl.as_slice(), &["disable", "--now", NAME]].concat(),
                );
                let path = systemd_path(user);
                let _ = std::fs::remove_file(&path);
                let _ = run("systemctl", &[ctl.as_slice(), &["daemon-reload"]].concat());
                println!("{}", t!("server.service.removed"));
            }
            Platform::Macos => {
                let path = launchd_path();
                let _ = run("launchctl", &["unload", "-w", &path.to_string_lossy()]);
                let _ = std::fs::remove_file(path);
                println!("{}", t!("server.service.removed"));
            }
            Platform::Windows => {
                run("schtasks", &["/Delete", "/F", "/TN", WINDOWS_TASK])?;
                println!("{}", t!("server.service.removed"));
            }
        },
        ServiceCmd::Status { user } => match current_platform() {
            Platform::Linux => {
                let ctl: Vec<&str> = if user { vec!["--user"] } else { vec![] };
                run(
                    "systemctl",
                    &[ctl.as_slice(), &["status", "--no-pager", NAME]].concat(),
                )?;
            }
            Platform::Macos => run("launchctl", &["list", LAUNCHD_LABEL])?,
            Platform::Windows => run("schtasks", &["/Query", "/TN", WINDOWS_TASK])?,
        },
    }
    Ok(())
}
