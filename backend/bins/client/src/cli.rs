use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// End Ship
#[derive(Parser)]
#[command(name = "end-ship", disable_version_flag = true)]
pub struct Cli {
    #[command(flatten)]
    pub g: Global,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Args, Clone)]
pub struct Global {
    /// データディレクトリ
    #[arg(long, global = true)]
    pub data_dir: Option<PathBuf>,
    /// 機械可読な JSON で出力する
    #[arg(long, global = true)]
    pub json: bool,
    /// 確認を省く
    #[arg(short = 'y', long = "yes", global = true)]
    pub yes: bool,
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
    #[arg(short, long, global = true)]
    pub quiet: bool,
}

#[derive(Subcommand)]
pub enum Command {
    /// Gateway の開通と管理
    #[command(subcommand)]
    Gateway(GatewayCmd),
    /// 構成の変更と同期の状態
    Status { gw: Option<String> },
    /// 同期だけ行う
    Sync { gw: Option<String> },
    /// 同期してから起動する
    Launch {
        gw: Option<String>,
        /// Gateway に接続せず、前回同期した状態で起動する
        #[arg(long)]
        offline: bool,
        /// 同期を確認せずに起動する
        #[arg(long)]
        no_sync: bool,
    },
    /// 任意 MOD
    #[command(subcommand)]
    Optional(OptionalCmd),
    /// インスタンスのフォルダを開く
    Open { gw: Option<String> },
    /// 環境を確認する
    Doctor,
    /// バージョンを表示する
    Version,
    /// シェル補完を出力する
    Completions { shell: clap_complete::Shell },
}

#[derive(Subcommand)]
pub enum GatewayCmd {
    /// 接続コードで開通する
    Add {
        #[arg(required_unless_present_all = ["url", "id"])]
        code: Option<String>,
        #[arg(long, requires = "id")]
        url: Option<String>,
        #[arg(long, requires = "url")]
        id: Option<String>,
        /// token を標準入力から読む（--url --id と使う）
        #[arg(long)]
        token_stdin: bool,
        #[arg(long)]
        name: Option<String>,
    },
    List,
    /// プロファイルとインスタンスを削除する
    Remove {
        gw: Option<String>,
    },
    /// URL と表示名を変える
    Set {
        gw: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },
    /// token を差し替える（標準入力から読む）
    Token {
        gw: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum OptionalCmd {
    List {
        gw: Option<String>,
    },
    /// 選ぶ（`[<gw>] <item>...`）
    Enable {
        #[arg(required = true)]
        args: Vec<String>,
    },
    /// 外す（`[<gw>] <item>...`）
    Disable {
        #[arg(required = true)]
        args: Vec<String>,
    },
}
