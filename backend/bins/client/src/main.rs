// Windows では console サブシステムのままにする（端末が CLI の終了を待ち、終了コードを受け取れるように）。
// GUI として起動したときは、自分のために作られたコンソールだけを閉じる

// cargo build --release だけでは tauri の custom-protocol が有効にならず、画面を devUrl（Vite）から
// 読もうとする不完全なバイナリになる。release では tauri build を使わせる
#[cfg(all(dev, not(debug_assertions)))]
compile_error!(
    "release builds of end-ship must use `tauri build` (run it in backend/bins/client); \
     `cargo build --release` would load the UI from the Vite dev server"
);

/// 今の言語で翻訳を引き、clap の説明文に使える String にする
macro_rules! tr {
    ($key:literal) => {
        rust_i18n::t!($key).into_owned()
    };
}

mod cli;
mod commands;
mod gui;
mod output;
mod update;

use std::process::ExitCode;

use clap::FromArgMatches;

rust_i18n::i18n!("../../locales", fallback = "en");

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
    // ヘルプも翻訳するため、引数を解釈する前に言語を決める
    let data = es_client::paths::DataDir::resolve(es_cli::data_dir_arg(std::env::args_os()));
    es_cli::apply(gui::saved_locale(&data));
    let cli =
        cli::Cli::from_arg_matches(&cli::command().get_matches()).unwrap_or_else(|e| e.exit());
    let Some(command) = cli.command else {
        // サブコマンドが無いときは GUI
        hide_own_console();
        gui::run(cli.g.data_dir.clone());
        return ExitCode::SUCCESS;
    };
    // サブコマンドがあるときは Tauri を初期化しない（画面の無い環境でも動かすため）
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

/// エクスプローラから起動したとき（コンソールを使うのが自分だけのとき）は、そのコンソールを閉じる。
/// 端末から起動したときは端末を残す
#[cfg(windows)]
fn hide_own_console() {
    use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
    let mut pids = [0u32; 2];
    unsafe {
        if GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) == 1 {
            FreeConsole();
        }
    }
}

#[cfg(not(windows))]
fn hide_own_console() {}
