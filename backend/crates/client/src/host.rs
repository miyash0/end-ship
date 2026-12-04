//! End Ship の外のプログラム（Prism Launcher、ファイルマネージャ）の起動
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

/// AppImage のランタイムと AppRun だけが設定する変数
const APPIMAGE_ONLY: [&str; 4] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD"];

/// AppImage の中で動いているときは、AppImage が足した環境変数を外して起動するコマンド。
/// 外さないと、同梱のライブラリが外のプログラムに読み込まれて起動できない。
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(program);
    if let Some(appdir) = std::env::var_os("APPDIR") {
        for (k, v) in appimage_fixes(Path::new(&appdir), std::env::vars_os()) {
            match v {
                Some(v) => c.env(k, v),
                None => c.env_remove(k),
            };
        }
    }
    c
}

/// フォルダを OS のファイルマネージャで開く
pub fn open_folder(dir: &Path) -> std::io::Result<()> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    command(opener).arg(dir).spawn()?;
    Ok(())
}

/// 変える変数と、その新しい値（`None` は消す）。パスの並びからは `appdir` の下のものを除く。
fn appimage_fixes(
    appdir: &Path,
    vars: impl Iterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    vars.filter_map(|(k, v)| {
        if APPIMAGE_ONLY.iter().any(|n| k == *n) {
            return Some((k, None));
        }
        let paths: Vec<_> = std::env::split_paths(&v).collect();
        if !paths.iter().any(|p| p.starts_with(appdir)) {
            return None;
        }
        let kept: Vec<_> = paths
            .into_iter()
            .filter(|p| !p.as_os_str().is_empty() && !p.starts_with(appdir))
            .collect();
        let new = (!kept.is_empty())
            .then(|| std::env::join_paths(kept).ok())
            .flatten();
        Some((k, new))
    })
    .collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn run(vars: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        let vars = vars.iter().map(|(k, v)| (k.into(), v.into()));
        appimage_fixes(Path::new("/tmp/.mount_es"), vars)
            .into_iter()
            .map(|(k, v)| {
                (
                    k.into_string().unwrap(),
                    v.map(|v| v.into_string().unwrap()),
                )
            })
            .collect()
    }

    #[test]
    fn strips_appimage_paths_and_keeps_the_rest() {
        let got = run(&[
            ("APPDIR", "/tmp/.mount_es"),
            ("APPIMAGE", "/home/u/end-ship.AppImage"),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_es/usr/lib/:/tmp/.mount_es/lib64/:",
            ),
            ("PATH", "/tmp/.mount_es/usr/bin/:/usr/local/bin:/usr/bin"),
            ("XDG_DATA_DIRS", "/tmp/.mount_es/usr/share:/usr/share:"),
            (
                "GSETTINGS_SCHEMA_DIR",
                "/tmp/.mount_es//usr/share/glib-2.0/schemas",
            ),
            ("HOME", "/home/u"),
            ("GTK_THEME", "Adwaita:dark"),
        ]);
        assert_eq!(
            got,
            vec![
                ("APPDIR".into(), None),
                ("APPIMAGE".into(), None),
                ("LD_LIBRARY_PATH".into(), None),
                ("PATH".into(), Some("/usr/local/bin:/usr/bin".into())),
                ("XDG_DATA_DIRS".into(), Some("/usr/share".into())),
                ("GSETTINGS_SCHEMA_DIR".into(), None),
            ]
        );
    }

    #[test]
    fn leaves_lookalike_paths() {
        assert!(run(&[("PATH", "/tmp/.mount_es2/bin:/usr/bin")]).is_empty());
    }
}
