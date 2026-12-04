//! Prism Launcher の取得とインスタンス
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use es_core::{Loader, Target, jvm_args};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::error::{Error, Result};
use crate::paths::DataDir;
use crate::state;

pub const ENV_PIN: &str = "END_SHIP_PRISM_PIN";
const EMBEDDED: &str = include_str!("../data/prism.toml");
const MARKER: &str = ".end-ship-prism.json";

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    /// 展開先からの実行ファイルの相対パス
    pub exe: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrismPin {
    pub version: String,
    pub assets: BTreeMap<String, Asset>,
}

impl PrismPin {
    pub fn embedded() -> PrismPin {
        toml::from_str(EMBEDDED).expect("embedded prism.toml")
    }
    pub fn load(path: &Path) -> Result<PrismPin> {
        let s = std::fs::read_to_string(path)?;
        toml::from_str(&s).map_err(|e| Error::Prism(format!("invalid pin file: {e}")))
    }
    /// 環境変数があればそのファイル、無ければ埋め込みの版
    pub fn current() -> Result<PrismPin> {
        match std::env::var_os(ENV_PIN) {
            Some(p) if !p.is_empty() => Self::load(Path::new(&p)),
            _ => Ok(Self::embedded()),
        }
    }
    pub fn asset(&self) -> Result<&Asset> {
        self.assets
            .get(&platform_key())
            .ok_or_else(|| Error::Prism(format!("no Prism build for {}", platform_key())))
    }
}

pub fn platform_key() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismInstall {
    pub dir: PathBuf,
    pub exe: PathBuf,
    pub version: String,
}

#[derive(Serialize, Deserialize)]
struct Marker {
    version: String,
    sha256: String,
    /// 展開したトップレベルの名前（版を上げるときに消す）
    entries: Vec<String>,
}

pub fn installed(data: &DataDir, pin: &PrismPin) -> Option<PrismInstall> {
    let dir = data.prism();
    let m: Marker = serde_json::from_str(&std::fs::read_to_string(dir.join(MARKER)).ok()?).ok()?;
    let asset = pin.asset().ok()?;
    let exe = dir.join(&asset.exe);
    (m.version == pin.version && m.sha256 == asset.sha256 && exe.exists()).then_some(PrismInstall {
        dir,
        exe,
        version: m.version,
    })
}

/// 固定版の Prism が無ければ取得して展開する。`progress(done, total)`。
pub async fn ensure_prism(
    data: &DataDir,
    http: &reqwest::Client,
    pin: &PrismPin,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<PrismInstall> {
    if let Some(i) = installed(data, pin) {
        return Ok(i);
    }
    let asset = pin.asset()?.clone();
    let dir = data.prism();
    std::fs::create_dir_all(&dir)?;
    let fail = |m: String| Error::Prism(m);
    let r = http
        .get(&asset.url)
        .send()
        .await
        .map_err(|e| fail(format!("download failed: {e}")))?;
    if !r.status().is_success() {
        return Err(fail(format!("download failed: HTTP {}", r.status())));
    }
    let total = r.content_length().unwrap_or(0);
    let mut buf = Vec::with_capacity(total as usize);
    let mut s = r.bytes_stream();
    while let Some(c) = s.next().await {
        buf.extend_from_slice(&c.map_err(|e| fail(format!("download failed: {e}")))?);
        progress(buf.len() as u64, total);
    }
    if hex::encode(sha2::Sha256::digest(&buf)) != asset.sha256 {
        return Err(fail("checksum mismatch".into()));
    }
    let staging = dir.join(".staging");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let url = asset.url.clone();
    let st = staging.clone();
    tokio::task::spawn_blocking(move || extract(&url, &buf, &st))
        .await
        .map_err(|e| fail(e.to_string()))??;
    // トップのフォルダが 1 つだけなら、その中身を使う
    let mut root = staging.clone();
    let tops: Vec<_> = std::fs::read_dir(&staging)?.flatten().collect();
    if tops.len() == 1
        && tops[0].path().is_dir()
        && !tops[0].file_name().to_string_lossy().ends_with(".app")
    {
        root = tops[0].path();
    }
    // 前の版の本体を消す（instances/ や Prism の設定は残す）
    if let Ok(s) = std::fs::read_to_string(dir.join(MARKER))
        && let Ok(old) = serde_json::from_str::<Marker>(&s)
    {
        for e in old.entries {
            let p = dir.join(&e);
            let _ = if p.is_dir() {
                std::fs::remove_dir_all(&p)
            } else {
                std::fs::remove_file(&p)
            };
        }
    }
    let mut entries = Vec::new();
    for e in std::fs::read_dir(&root)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "instances" {
            continue;
        }
        let dest = dir.join(&name);
        if dest.exists() {
            let _ = if dest.is_dir() {
                std::fs::remove_dir_all(&dest)
            } else {
                std::fs::remove_file(&dest)
            };
        }
        std::fs::rename(e.path(), &dest)?;
        entries.push(name);
    }
    let _ = std::fs::remove_dir_all(&staging);
    let exe = dir.join(&asset.exe);
    if !exe.exists() {
        return Err(fail(format!("{} not found in the archive", asset.exe)));
    }
    let marker = Marker {
        version: pin.version.clone(),
        sha256: asset.sha256.clone(),
        entries,
    };
    std::fs::write(
        dir.join(MARKER),
        serde_json::to_vec_pretty(&marker).expect("json"),
    )?;
    Ok(PrismInstall {
        dir,
        exe,
        version: pin.version.clone(),
    })
}

fn extract(url: &str, buf: &[u8], dest: &Path) -> Result<()> {
    let fail = |e: String| Error::Prism(format!("cannot extract: {e}"));
    if url.ends_with(".zip") {
        let mut z =
            zip::ZipArchive::new(std::io::Cursor::new(buf)).map_err(|e| fail(e.to_string()))?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| fail(e.to_string()))?;
            let Some(rel) = f.enclosed_name() else {
                continue;
            };
            if rel.starts_with("__MACOSX") {
                continue;
            }
            let out = dest.join(rel);
            let mode = f.unix_mode();
            if f.is_dir() {
                std::fs::create_dir_all(&out)?;
                continue;
            }
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            // .app の中のシンボリックリンクを保つ
            if mode.is_some_and(|m| m & 0o170000 == 0o120000) {
                let mut target = String::new();
                f.read_to_string(&mut target)?;
                #[cfg(unix)]
                std::os::unix::fs::symlink(&target, &out)?;
                #[cfg(not(unix))]
                let _ = target;
                continue;
            }
            let mut w = std::fs::File::create(&out)?;
            std::io::copy(&mut f, &mut w)?;
            #[cfg(unix)]
            if let Some(m) = mode {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&out, std::fs::Permissions::from_mode(m & 0o777))?;
            }
        }
        Ok(())
    } else {
        let gz = flate2::read::GzDecoder::new(buf);
        let mut t = tar::Archive::new(gz);
        t.set_preserve_permissions(true);
        t.unpack(dest).map_err(|e| fail(e.to_string()))
    }
}

/// `instance.cfg` と `mmc-pack.json` を書く（既存の instance.cfg の他のキーは残す）
pub fn write_instance(instance: &Path, name: &str, target: &Target) -> Result<()> {
    std::fs::create_dir_all(state::game_dir(instance))?;
    let cfg_path = instance.join("instance.cfg");
    let mut lines: Vec<String> = std::fs::read_to_string(&cfg_path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with("name=") && !l.starts_with("InstanceType="))
        .map(str::to_string)
        .collect();
    lines.insert(0, format!("name={}", name.replace('\n', " ")));
    lines.insert(0, "InstanceType=OneSix".into());
    std::fs::write(&cfg_path, lines.join("\n") + "\n")?;

    let mc = serde_json::json!({ "uid": "net.minecraft", "version": target.mc_version, "important": true });
    let intermediary = serde_json::json!({ "uid": "net.fabricmc.intermediary", "version": target.mc_version, "dependencyOnly": true });
    let loader = |uid: &str| serde_json::json!({ "uid": uid, "version": target.loader_version });
    let components = match target.loader {
        Loader::Fabric => vec![mc, intermediary, loader("net.fabricmc.fabric-loader")],
        Loader::Quilt => vec![mc, intermediary, loader("org.quiltmc.quilt-loader")],
        Loader::Forge => vec![mc, loader("net.minecraftforge")],
        Loader::NeoForge => vec![mc, loader("net.neoforged")],
    };
    let pack = serde_json::json!({ "components": components, "formatVersion": 1 });
    std::fs::write(
        instance.join("mmc-pack.json"),
        serde_json::to_vec_pretty(&pack).expect("json"),
    )?;
    Ok(())
}

const JVM_KEYS: [&str; 5] = [
    "OverrideJavaArgs",
    "JvmArgs",
    "OverrideMemory",
    "MinMemAlloc",
    "MaxMemAlloc",
];

/// Java の引数を `instance.cfg` に書く。空なら関係するキーを消して Prism の既定に戻す（他のキーは残す）
pub fn write_jvm_args(instance: &Path, jvm_args: &str) -> Result<()> {
    let cfg_path = instance.join("instance.cfg");
    if jvm_args.trim().is_empty() && !cfg_path.exists() {
        return Ok(());
    }
    let mut lines: Vec<String> = std::fs::read_to_string(&cfg_path)
        .unwrap_or_default()
        .lines()
        .filter(|l| {
            l.split_once('=')
                .is_none_or(|(k, _)| !JVM_KEYS.contains(&k))
        })
        .map(str::to_string)
        .collect();
    let args = jvm_args::normalize(jvm_args).replace('\n', " ");
    if !args.is_empty() {
        let mem = jvm_args::memory(&args);
        lines.push("OverrideJavaArgs=true".into());
        lines.push(format!("JvmArgs={args}"));
        if mem.min_mb.is_some() || mem.max_mb.is_some() {
            lines.push("OverrideMemory=true".into());
        }
        if let Some(v) = mem.min_mb {
            lines.push(format!("MinMemAlloc={v}"));
        }
        if let Some(v) = mem.max_mb {
            lines.push(format!("MaxMemAlloc={v}"));
        }
    }
    std::fs::write(&cfg_path, lines.join("\n") + "\n")?;
    Ok(())
}

/// 起動方式
pub trait LaunchBackend: Send + Sync {
    fn launch(&self, instance_id: &str, server: Option<&str>) -> Result<()>;
    fn is_running(&self, instance_dir: &Path) -> bool;
}

pub struct PrismBackend {
    pub install: PrismInstall,
}

impl PrismBackend {
    pub fn new(install: PrismInstall) -> PrismBackend {
        PrismBackend { install }
    }
}

impl LaunchBackend for PrismBackend {
    fn launch(&self, instance_id: &str, server: Option<&str>) -> Result<()> {
        let mut c = crate::host::command(&self.install.exe);
        c.arg("--dir")
            .arg(&self.install.dir)
            .arg("--launch")
            .arg(instance_id);
        if let Some(s) = server.filter(|s| !s.trim().is_empty()) {
            c.arg("--server").arg(s);
        }
        c.current_dir(&self.install.dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c.spawn().map_err(|e| {
            Error::Prism(format!("cannot start {}: {e}", self.install.exe.display()))
        })?;
        Ok(())
    }

    fn is_running(&self, instance_dir: &Path) -> bool {
        is_game_running(instance_dir)
    }
}

/// ゲームディレクトリをワークディレクトリにしているか、コマンドラインに含むプロセスがあるか
pub fn is_game_running(instance_dir: &Path) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let game = state::game_dir(instance_dir);
    // Windows の canonicalize は \\?\ を付けるので、付けない dunce を使う
    let game = dunce::canonicalize(&game).unwrap_or(game);
    let norm = |s: &str| {
        if cfg!(windows) {
            s.to_lowercase().replace('/', "\\")
        } else {
            s.to_string()
        }
    };
    let needle = norm(&game.to_string_lossy());
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cwd(UpdateKind::Always)
            .with_cmd(UpdateKind::Always),
    );
    let me = sysinfo::get_current_pid().ok();
    sys.processes().iter().any(|(pid, p)| {
        Some(*pid) != me
            && (p.cwd().is_some_and(|c| c.starts_with(&game))
                || p.cmd()
                    .iter()
                    .any(|a| a.to_string_lossy().contains(&needle)))
    })
}
