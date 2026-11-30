//! end-ship-gateway: `serve` で常駐し、その他のサブコマンドは管理 API を呼ぶ。

mod cli;
mod client;
mod commands;
mod output;
mod serve;
mod service;
mod ui;
mod update;

use std::process::ExitCode;

use clap::Parser;

rust_i18n::i18n!("../../locales", fallback = "ja");

/// 終了コード（cli-design 3 章）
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

#[tokio::main]
async fn main() -> ExitCode {
    rust_i18n::set_locale("ja");
    let cli = cli::Cli::parse();
    match commands::run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(Exit::Fail(m)) => {
            eprintln!("{}", rust_i18n::t!("common.error", message = m));
            ExitCode::from(1)
        }
        Err(Exit::Decide(m)) => {
            eprintln!("{m}");
            ExitCode::from(3)
        }
    }
}
