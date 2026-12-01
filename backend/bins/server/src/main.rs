//! end-ship-gateway: `serve` で常駐し、その他のサブコマンドは管理 API を呼ぶ。

/// 今の言語で翻訳を引き、clap の説明文に使える String にする
macro_rules! tr {
    ($key:literal) => {
        rust_i18n::t!($key).into_owned()
    };
}

mod cli;
mod client;
mod commands;
mod output;
mod serve;
mod service;
mod ui;
mod update;

use std::process::ExitCode;

use clap::FromArgMatches;

rust_i18n::i18n!("../../locales", fallback = "en");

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
    // ヘルプも翻訳するため、引数を解釈する前に言語を決める
    let data = es_server::paths::DataDir::resolve(es_cli::data_dir_arg(std::env::args_os()));
    es_cli::apply(es_server::config::Config::read_locale(&data));
    let cli =
        cli::Cli::from_arg_matches(&cli::command().get_matches()).unwrap_or_else(|e| e.exit());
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
