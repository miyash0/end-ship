//! OS のサービスとしての登録（gateway-process-and-deployment 4.1）
//! - Linux: systemd。システムのサービスは MC サーバと同じユーザ（--run-as）で、データは /var/lib/end-ship-gateway
//! - Mac: root なら LaunchDaemon（UserName 付き。ログインしていなくても動く）、そうでなければ LaunchAgent
//! - Windows: タスク スケジューラ（起動時に開始、時間の上限なし、失敗したら再起動）
use std::path::{Path, PathBuf};
use std::process::Command;

use rust_i18n::t;

use crate::cli::{Platform, ServiceCmd};
use crate::{CmdResult, Exit};

pub const NAME: &str = "end-ship-gateway";
const LAUNCHD_LABEL: &str = "io.github.end-ship.gateway";
const WINDOWS_TASK: &str = "End Ship Gateway";
pub const SYSTEM_DATA_DIR: &str = "/var/lib/end-ship-gateway";

fn systemd_quote(s: &str) -> String {
    let e = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$")
        .replace('\n', " ");
    format!("\"{e}\"")
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn systemd_unit(exe: &Path, data: &Path, run_as: Option<&str>, user_mode: bool) -> String {
    let d = data.to_string_lossy();
    let mut s = String::from(
        "[Unit]\nDescription=End Ship Gateway\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\n",
    );
    // CLI も同じデータディレクトリを使えるよう、環境変数でも渡す
    s.push_str(&format!(
        "Environment={}\n",
        systemd_quote(&format!("END_SHIP_GATEWAY_DATA_DIR={d}"))
    ));
    s.push_str(&format!(
        "ExecStart={} --data-dir {} serve\n",
        systemd_quote(&exe.to_string_lossy()),
        systemd_quote(&d)
    ));
    s.push_str("Restart=on-failure\nRestartSec=5\n");
    if !user_mode && let Some(u) = run_as {
        s.push_str(&format!("User={}\n", u.trim()));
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

pub fn launchd_plist(exe: &Path, data: &Path, run_as: Option<&str>) -> String {
    let log = data.join("logs").join("launchd.log");
    let user = run_as
        .map(|u| format!("  <key>UserName</key>\n  <string>{}</string>\n", xml(u)))
        .unwrap_or_default();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LAUNCHD_LABEL}</string>
{user}  <key>ProgramArguments</key>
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

/// タスク スケジューラの定義（XML）。時間の上限を外し、失敗したら再起動する
pub fn windows_task_xml(exe: &Path, data: &Path, run_as: &str) -> String {
    // 末尾の \ は引用符を壊すので落とす
    let d = data.to_string_lossy().trim_end_matches('\\').to_string();
    let args = format!("--data-dir \"{d}\" serve");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <BootTrigger><Enabled>true</Enabled></BootTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{}</UserId>
      <LogonType>S4U</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>999</Count>
    </RestartOnFailure>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{}</Command>
      <Arguments>{}</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        xml(run_as),
        xml(&exe.to_string_lossy()),
        xml(&args)
    )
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

fn is_root() -> bool {
    !cfg!(windows)
        && Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
}

fn run(cmd: &str, args: &[&str]) -> CmdResult {
    let status = Command::new(cmd)
        .args(args)
        .status()
        .map_err(|e| Exit::Fail(format!("{cmd}: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Exit::Fail(
            t!(
                "server.service.command_failed",
                command = format!("{cmd} {}", args.join(" ")),
                status = status
            )
            .into(),
        ))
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

fn launchd_path(system: bool) -> PathBuf {
    if system {
        PathBuf::from(format!("/Library/LaunchDaemons/{LAUNCHD_LABEL}.plist"))
    } else {
        directories::BaseDirs::new()
            .map(|b| b.home_dir().join("Library/LaunchAgents"))
            .unwrap_or_default()
            .join(format!("{LAUNCHD_LABEL}.plist"))
    }
}

fn current_user() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default()
}

/// 消す。無いものは成功とみなし、それ以外の失敗は報告する
fn remove(path: &Path) -> CmdResult {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Exit::Fail(
            t!(
                "server.service.write_failed",
                path = path.display(),
                error = e
            )
            .into(),
        )),
    }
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
            // --platform は --print と一緒にしか受け付けない（clap が確かめる）
            let run_as = run_as
                .or_else(|| std::env::var("SUDO_USER").ok())
                .filter(|u| !u.trim().is_empty());
            let system = match platform {
                Platform::Linux => !user,
                Platform::Macos => run_as.is_some() || (!print && is_root()),
                Platform::Windows => false,
            };
            if !print && user && is_root() {
                return Err(Exit::Fail(t!("server.service.user_as_root").into()));
            }
            // root でサーバを動かさない（MC サーバと同じユーザで動かす。spec 4.3）
            if system
                && !print
                && platform != Platform::Windows
                && run_as.as_deref().is_none_or(|u| u == "root")
            {
                return Err(Exit::Fail(t!("server.service.need_run_as").into()));
            }
            let data = match (&data_flag, system) {
                (Some(d), _) => std::path::absolute(d)?,
                (None, true) if platform == Platform::Linux => PathBuf::from(SYSTEM_DATA_DIR),
                (None, _) => es_server::paths::DataDir::resolve(None)
                    .root()
                    .to_path_buf(),
            };
            match platform {
                Platform::Linux => {
                    let unit = systemd_unit(&exe, &data, run_as.as_deref(), user);
                    if print {
                        print!("{unit}");
                        return Ok(());
                    }
                    if system {
                        // データディレクトリを作り、サービスを動かすユーザのものにする
                        std::fs::create_dir_all(&data)?;
                        run(
                            "chown",
                            &[
                                "-R",
                                &format!("{0}:", run_as.as_deref().unwrap_or_default()),
                                &data.to_string_lossy(),
                            ],
                        )?;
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
                    if user {
                        println!("{}", t!("server.service.linger"));
                    } else {
                        println!(
                            "{}",
                            t!(
                                "server.service.cli_hint",
                                user = run_as.as_deref().unwrap_or_default(),
                                data = data.display()
                            )
                        );
                    }
                }
                Platform::Macos => {
                    let plist =
                        launchd_plist(&exe, &data, if system { run_as.as_deref() } else { None });
                    if print {
                        print!("{plist}");
                        return Ok(());
                    }
                    let path = launchd_path(system);
                    if let Some(p) = path.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    std::fs::create_dir_all(data.join("logs"))?;
                    if system {
                        run(
                            "chown",
                            &[
                                "-R",
                                run_as.as_deref().unwrap_or_default(),
                                &data.to_string_lossy(),
                            ],
                        )?;
                    }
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
                    if !system {
                        println!("{}", t!("server.service.agent_note"));
                    }
                }
                Platform::Windows => {
                    let who = run_as.unwrap_or_else(current_user);
                    let task = windows_task_xml(&exe, &data, &who);
                    if print {
                        print!("{task}");
                        return Ok(());
                    }
                    let file = std::env::temp_dir().join("end-ship-gateway-task.xml");
                    // schtasks は UTF-16 の XML を読む
                    let mut bytes = vec![0xFF, 0xFE];
                    for u in task.encode_utf16() {
                        bytes.extend_from_slice(&u.to_le_bytes());
                    }
                    std::fs::write(&file, bytes)?;
                    let r = run(
                        "schtasks",
                        &[
                            "/Create",
                            "/F",
                            "/TN",
                            WINDOWS_TASK,
                            "/XML",
                            &file.to_string_lossy(),
                        ],
                    );
                    let _ = std::fs::remove_file(&file);
                    r?;
                    run("schtasks", &["/Run", "/TN", WINDOWS_TASK])?;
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
                let path = systemd_path(user);
                if path.exists() {
                    run(
                        "systemctl",
                        &[ctl.as_slice(), &["disable", "--now", NAME]].concat(),
                    )?;
                }
                remove(&path)?;
                run("systemctl", &[ctl.as_slice(), &["daemon-reload"]].concat())?;
                println!("{}", t!("server.service.removed"));
            }
            Platform::Macos => {
                for system in [true, false] {
                    let path = launchd_path(system);
                    if path.exists() {
                        run("launchctl", &["unload", "-w", &path.to_string_lossy()])?;
                        remove(&path)?;
                    }
                }
                println!("{}", t!("server.service.removed"));
            }
            Platform::Windows => {
                let _ = run("schtasks", &["/End", "/TN", WINDOWS_TASK]);
                run("schtasks", &["/Delete", "/F", "/TN", WINDOWS_TASK])?;
                println!("{}", t!("server.service.removed"));
            }
        },
        ServiceCmd::Status { user } => match current_platform() {
            Platform::Linux => {
                let ctl: Vec<&str> = if user { vec!["--user"] } else { vec![] };
                // 止まっているときも状態を表示したいので、終了コードは見ない
                let _ = Command::new("systemctl")
                    .args([ctl.as_slice(), &["status", "--no-pager", NAME]].concat())
                    .status();
            }
            Platform::Macos => run("launchctl", &["list", LAUNCHD_LABEL])?,
            Platform::Windows => run("schtasks", &["/Query", "/TN", WINDOWS_TASK])?,
        },
    }
    Ok(())
}
