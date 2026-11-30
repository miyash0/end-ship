// Windows のリリースビルドでコンソールを出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::{Parser, Subcommand};

/// End Ship
#[derive(Parser)]
#[command(name = "end-ship", version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Print the version
    Version,
}

fn main() {
    match Cli::parse().command {
        // サブコマンドがあるときは Tauri を初期化しない（画面の無い環境でも動かすため）
        Some(Command::Version) => {
            attach_parent_console();
            println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"))
        }
        None => tauri::Builder::default()
            .run(tauri::generate_context!())
            .expect("failed to run the End Ship GUI"),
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
