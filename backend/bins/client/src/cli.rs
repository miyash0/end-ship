use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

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
    Sync {
        gw: Option<String>,
        /// 設定ファイルの差分の扱い
        #[arg(long, value_enum, default_value = "ask")]
        on_conflict: OnConflict,
    },
    /// 設定ファイルの未解決の差分を解決する
    Diff { gw: Option<String> },
    /// 同期してから起動する
    Launch {
        gw: Option<String>,
        /// Gateway に接続せず、前回同期した状態で起動する
        #[arg(long)]
        offline: bool,
        /// 同期を確認せずに起動する
        #[arg(long)]
        no_sync: bool,
        /// 設定ファイルの差分の扱い
        #[arg(long, value_enum, default_value = "ask")]
        on_conflict: OnConflict,
    },
    /// 任意 MOD
    #[command(subcommand)]
    Optional(OptionalCmd),
    /// ユーザ MOD（自分で入れる MOD）
    #[command(subcommand)]
    Usermod(UsermodCmd),
    /// 必須・任意・ユーザ MOD の一覧（バージョン、状態、依存先）
    Mods { gw: Option<String> },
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
    /// エンドポイント URL と表示名を変える（URL は保存の前に接続を確かめる）
    #[command(group(clap::ArgGroup::new("change").required(true).multiple(true).args(["url", "name"])))]
    Set {
        gw: Option<String>,
        #[arg(long, value_parser = http_url)]
        url: Option<String>,
        /// 空にすると Gateway の表示名に戻る
        #[arg(long)]
        name: Option<String>,
        /// 接続を確かめずに保存する
        #[arg(long)]
        no_verify: bool,
    },
    /// token を差し替える（標準入力から読み、保存の前に接続を確かめる）
    Token {
        gw: Option<String>,
        /// 接続を確かめずに保存する
        #[arg(long)]
        no_verify: bool,
    },
}

#[derive(Subcommand)]
pub enum OptionalCmd {
    List {
        gw: Option<String>,
    },
    /// 有効にする（`[<gw>] <item>...`）。ファイルが無ければ次の起動で入る
    Enable {
        #[arg(required = true)]
        args: Vec<String>,
    },
    /// 無効にする（`[<gw>] <item>...`）。ファイルは残し、有効に戻すときにダウンロードしない
    Disable {
        #[arg(required = true)]
        args: Vec<String>,
    },
    /// 入れていない状態にし、ファイルを消す（`[<gw>] <item>...`）
    Remove {
        #[arg(required = true)]
        args: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum UsermodCmd {
    List {
        gw: Option<String>,
    },
    /// 追加する（`[<gw>] <jar>`）
    Add {
        #[arg(required = true, num_args = 1..=2)]
        args: Vec<String>,
    },
    /// 削除する（`[<gw>] <ファイル名>`）
    Remove {
        #[arg(required = true, num_args = 1..=2)]
        args: Vec<String>,
    },
    /// 有効にする（自分で無効にした印を外す。`[<gw>] <ファイル名>`）
    Enable {
        #[arg(required = true, num_args = 1..=2)]
        args: Vec<String>,
    },
    /// 自分で無効にする（`[<gw>] <ファイル名>`）
    Disable {
        #[arg(required = true, num_args = 1..=2)]
        args: Vec<String>,
    },
    /// Gateway の MOD と重複していても使う（`[<gw>] <ファイル名>`）
    Force {
        #[arg(required = true, num_args = 1..=2)]
        args: Vec<String>,
        /// 承知の選択を外す
        #[arg(long)]
        off: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OnConflict {
    /// 対話で選ぶ（対話できなければ終了コード 3）
    Ask,
    /// すべて自分の方を使う
    Keep,
    /// すべて Gateway の方を使う
    Theirs,
    /// 差分を残したまま終了コード 3 で止まる
    Fail,
}

/// `--url` は http:// か https:// で始まる（誤りは引数の誤りとして終了コード 2）
fn http_url(s: &str) -> Result<String, String> {
    if s.starts_with("http://") || s.starts_with("https://") {
        Ok(s.to_string())
    } else {
        Err("must start with http:// or https://".into())
    }
}
