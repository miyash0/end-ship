// Windows のリリースビルドでコンソールを出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod commands;
mod output;

use std::process::ExitCode;

use clap::Parser;

rust_i18n::i18n!("../../locales", fallback = "ja");

pub enum Exit {
    Fail(String),
    /// 利用者の判断が必要で止まった
    Decide(String),
}

impl<E: std::fmt::Display> From<E> for Exit {
    fn from(e: E) -> Self {
        Exit::Fail(e.to_string())
    }
}

pub type CmdResult = Result<(), Exit>;

fn main() -> ExitCode {
    rust_i18n::set_locale("ja");
    let cli = cli::Cli::parse();
    let Some(command) = cli.command else {
        // サブコマンドが無いときは GUI
        tauri::Builder::default()
            .run(tauri::generate_context!())
            .expect("failed to run the End Ship GUI");
        return ExitCode::SUCCESS;
    };
    // サブコマンドがあるときは Tauri を初期化しない（画面の無い環境でも動かすため）
    attach_parent_console();
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    match rt.block_on(commands::run(cli.g, command)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Exit::Fail(m)) => {
            eprintln!("{m}");
            ExitCode::from(1)
        }
        Err(Exit::Decide(m)) => {
            eprintln!("{m}");
            ExitCode::from(3)
        }
    }
}

/// Windows のリリースビルドは GUI サブシステムなので、端末から CLI として実行したときは
/// 親プロセスのコンソールにつなぎ、出力が見えるようにする
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // 親にコンソールが無い（エクスプローラから起動した）場合は失敗するが、そのままでよい
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}
