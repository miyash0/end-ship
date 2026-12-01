//! es-cli: End Ship と Gateway の CLI に共通する、表示の言語の決定とヘルプの翻訳。

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Arg, ArgAction, Command};
use es_core::{Language, Locale};
use rust_i18n::t;

rust_i18n::i18n!("../../locales", fallback = "en");

/// 実行環境の言語タグ。POSIX の慣習どおり LC_ALL ＞ LC_MESSAGES ＞ LANG の順に見て、
/// どれも無ければ OS の設定（Windows と macOS では環境変数が無いことが多い）
pub fn detect() -> Option<String> {
    for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(k)
            && !v.is_empty()
        {
            return Some(v);
        }
    }
    sys_locale::get_locale()
}

/// 設定から表示の言語を決め、メッセージの言語にする
pub fn apply(pref: Locale) -> Language {
    let lang = pref.resolve(detect().as_deref());
    rust_i18n::set_locale(lang.as_str());
    lang
}

/// 引数を解釈する前に `--data-dir` の値を取り出す（言語の設定がデータディレクトリにあるため）
pub fn data_dir_arg(args: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    let mut it = args.into_iter().skip(1);
    while let Some(a) = it.next() {
        if a == "--" {
            break;
        }
        if a == "--data-dir" {
            return it.next().map(PathBuf::from);
        }
        if let Some(v) = a.to_str().and_then(|s| s.strip_prefix("--data-dir=")) {
            return Some(PathBuf::from(v));
        }
    }
    None
}

fn tr(key: &str) -> String {
    t!(key).into_owned()
}

/// clap が出す定型文（見出し、help、version、値の候補、既定値）を今の言語にし、
/// `-V` / `--version` を足す。`apply` のあとに呼ぶ
pub fn localize(cmd: Command, version: &'static str) -> Command {
    let cmd = cmd
        .version(version)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(
            Arg::new("help")
                .short('h')
                .long("help")
                .global(true)
                .action(ArgAction::Help)
                .help(tr("cli.help")),
        )
        .arg(
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::Version)
                .help(tr("cli.version")),
        );
    let mut cmd = headings(cmd);
    // help サブコマンドと、サブコマンドに配られる共通のオプションは build で作られるので、そのあとで直す
    cmd.build();
    after_build(cmd)
}

fn template() -> String {
    format!(
        "{{before-help}}{{about-with-newline}}\n{} {{usage}}\n\n{{all-args}}{{after-help}}",
        tr("cli.usage")
    )
}

fn headings(mut cmd: Command) -> Command {
    cmd = cmd
        .help_template(template())
        .subcommand_help_heading(tr("cli.commands"));
    let ids: Vec<_> = cmd.get_arguments().map(|a| a.get_id().clone()).collect();
    for id in ids {
        // 共通のオプションは、定義したコマンドでは普通のオプションとして並べる
        cmd = cmd.mut_arg(id, |a| {
            let heading = if a.is_positional() {
                "cli.arguments"
            } else {
                "cli.options"
            };
            values(a).help_heading(tr(heading))
        });
    }
    let subs: Vec<String> = cmd
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    for s in subs {
        cmd = cmd.mut_subcommand(s, headings);
    }
    cmd
}

/// 値の候補と既定値を、clap の英語の書き方ではなく今の言語で説明に付ける
fn values(a: Arg) -> Arg {
    if !a.get_action().takes_values() {
        return a;
    }
    let mut help = a.get_help().map(|h| h.to_string()).unwrap_or_default();
    let mut a = a;
    let possible: Vec<String> = a
        .get_possible_values()
        .iter()
        .filter(|v| !v.is_hide_set())
        .map(|v| v.get_name().to_string())
        .collect();
    if !possible.is_empty() && !a.is_hide_possible_values_set() {
        help = format!("{help} [{}: {}]", tr("cli.values"), possible.join(", "));
        a = a.hide_possible_values(true);
    }
    let defaults: Vec<String> = a
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    if !defaults.is_empty() && !a.is_hide_default_value_set() {
        help = format!("{help} [{}: {}]", tr("cli.default"), defaults.join(", "));
        a = a.hide_default_value(true);
    }
    a.help(help.trim_start().to_string())
}

/// サブコマンドでは共通のオプションを分けて並べ、clap が作る help サブコマンドの説明を直す
fn after_build(mut cmd: Command) -> Command {
    let subs: Vec<String> = cmd
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    for s in subs {
        let is_help = s == "help";
        cmd = cmd.mut_subcommand(s, |mut c| {
            let ids: Vec<_> = c
                .get_arguments()
                .filter(|a| a.is_global_set())
                .map(|a| a.get_id().clone())
                .collect();
            for id in ids {
                c = c.mut_arg(id, |a| a.help_heading(tr("cli.global_options")));
            }
            if is_help {
                c = help_command(c);
            }
            after_build(c)
        });
    }
    cmd
}

fn help_command(h: Command) -> Command {
    let ids: Vec<_> = h
        .get_arguments()
        .filter(|a| a.is_positional())
        .map(|a| a.get_id().clone())
        .collect();
    let mut h = h
        .about(tr("cli.help_command"))
        .help_template(template())
        .subcommand_help_heading(tr("cli.commands"));
    for id in ids {
        h = h.mut_arg(id, |a| {
            a.help(tr("cli.help_command_arg"))
                .help_heading(tr("cli.arguments"))
        });
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn finds_the_data_dir_before_parsing() {
        assert_eq!(
            data_dir_arg(args(&["x", "list", "--data-dir", "/d"])),
            Some(PathBuf::from("/d"))
        );
        assert_eq!(
            data_dir_arg(args(&["x", "--data-dir=/d", "list"])),
            Some(PathBuf::from("/d"))
        );
        assert_eq!(data_dir_arg(args(&["x", "list"])), None);
        assert_eq!(data_dir_arg(args(&["x", "--", "--data-dir", "/d"])), None);
        // 値に使われた文字列は見ない
        assert_eq!(data_dir_arg(args(&["--data-dir"])), None);
    }

    fn sample() -> Command {
        Command::new("x")
            .about("about")
            .arg(Arg::new("data-dir").long("data-dir").global(true))
            .subcommand(
                Command::new("add").arg(Arg::new("id").required(true)).arg(
                    Arg::new("mode")
                        .long("mode")
                        .value_parser(["ask", "keep"])
                        .default_value("ask")
                        .help("Mode"),
                ),
            )
    }

    fn help(cmd: &mut Command, path: &[&str]) -> String {
        let mut c = cmd.clone();
        for p in path {
            c = c.find_subcommand(p).unwrap().clone();
        }
        c.render_help().to_string()
    }

    #[test]
    fn localizes_the_fixed_text() {
        rust_i18n::set_locale("ja");
        let mut cmd = localize(sample(), "1.0");
        let root = help(&mut cmd, &[]);
        assert!(root.contains("使い方: x"), "{root}");
        assert!(root.contains("コマンド:"), "{root}");
        assert!(root.contains("ヘルプを表示する"), "{root}");
        assert!(!root.contains("Print"), "{root}");
        // 定義したコマンドでは、共通のオプションも普通のオプションとして並べる
        assert!(!root.contains("共通のオプション"), "{root}");
        let add = help(&mut cmd, &["add"]);
        assert!(add.contains("引数:"), "{add}");
        assert!(add.contains("共通のオプション:"), "{add}");
        assert!(add.contains("Mode [値: ask, keep] [既定: ask]"), "{add}");
        let h = help(&mut cmd, &["help"]);
        assert!(!h.contains("Print"), "{h}");
        let hh = help(&mut cmd, &["help", "help"]);
        assert!(!hh.contains("Print"), "{hh}");

        rust_i18n::set_locale("en");
        let mut cmd = localize(sample(), "1.0");
        let add = help(&mut cmd, &["add"]);
        assert!(add.contains("Usage: x add"), "{add}");
        assert!(add.contains("Global options:"), "{add}");
        assert!(
            add.contains("Mode [values: ask, keep] [default: ask]"),
            "{add}"
        );
    }

    #[test]
    fn adds_the_version_flag() {
        let cmd = localize(sample(), "1.2.3");
        let e = cmd.try_get_matches_from(["x", "--version"]).unwrap_err();
        assert_eq!(e.kind(), clap::error::ErrorKind::DisplayVersion);
        assert_eq!(e.to_string(), "x 1.2.3\n");
    }
}

#[cfg(test)]
mod locale_files {
    use std::collections::BTreeSet;

    fn placeholders(s: &str) -> BTreeSet<String> {
        s.match_indices("%{")
            .filter_map(|(i, _)| s[i..].find('}').map(|j| s[i..i + j + 1].to_string()))
            .collect()
    }

    /// すべてのキーに en と ja があり、差し込む値が同じ
    #[test]
    fn every_key_has_both_languages() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            let v: serde_json::Value = serde_json::from_str(&text).unwrap();
            for (key, langs) in v.as_object().unwrap() {
                if key == "_version" {
                    continue;
                }
                let en = langs["en"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{key}: no en"));
                let ja = langs["ja"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{key}: no ja"));
                assert!(!en.is_empty() && !ja.is_empty(), "{key}: empty");
                assert_eq!(placeholders(en), placeholders(ja), "{key}");
                assert_eq!(langs.as_object().unwrap().len(), 2, "{key}");
                n += 1;
            }
        }
        assert!(n > 100, "{n}");
    }
}
