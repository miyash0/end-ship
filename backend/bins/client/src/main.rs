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
            println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"))
        }
        None => tauri::Builder::default()
            .run(tauri::generate_context!())
            .expect("failed to run the End Ship GUI"),
    }
}
