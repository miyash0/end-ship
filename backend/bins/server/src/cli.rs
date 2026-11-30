use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "end-ship-gateway",
    about = "End Ship Gateway",
    disable_version_flag = true
)]
pub struct Cli {
    #[command(flatten)]
    pub g: Global,
    #[command(subcommand)]
    pub command: Command,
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
    /// 出力を増やす
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
    /// 出力を減らす
    #[arg(short, long, global = true)]
    pub quiet: bool,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum LoaderArg {
    Fabric,
    Quilt,
    Forge,
    Neoforge,
}

impl From<LoaderArg> for es_core::Loader {
    fn from(l: LoaderArg) -> Self {
        match l {
            LoaderArg::Fabric => es_core::Loader::Fabric,
            LoaderArg::Quilt => es_core::Loader::Quilt,
            LoaderArg::Forge => es_core::Loader::Forge,
            LoaderArg::Neoforge => es_core::Loader::NeoForge,
        }
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// 公開 API と管理 API を常駐させる
    Serve {
        #[arg(long)]
        listen: Option<std::net::SocketAddr>,
        #[arg(long)]
        admin_listen: Option<std::net::SocketAddr>,
    },
    /// 管理画面を開く（一時的なログイン用の URL を表示する）
    Gui {
        /// ブラウザを開かない
        #[arg(long)]
        no_open: bool,
    },
    /// OS のサービスとして登録する
    #[command(subcommand)]
    Service(ServiceCmd),
    /// 設定
    #[command(subcommand)]
    Config(ConfigCmd),
    /// バージョンを表示する
    Version,
    /// シェル補完を出力する
    Completions { shell: clap_complete::Shell },
    /// 登録の一覧
    List,
    /// サーバを登録する
    Register {
        id: String,
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        server_address: Option<String>,
        #[arg(long, requires_all = ["loader", "loader_version"])]
        mc: Option<String>,
        #[arg(long, value_enum, requires_all = ["mc", "loader_version"])]
        loader: Option<LoaderArg>,
        #[arg(long, requires_all = ["mc", "loader"])]
        loader_version: Option<String>,
    },
    /// 詳細を表示する
    Show { id: String },
    /// 表示名とサーバのアドレスを変える
    Set {
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// 空文字で消す
        #[arg(long)]
        server_address: Option<String>,
    },
    /// 有効にする
    Enable { id: String },
    /// 無効にする
    Disable {
        id: String,
        #[arg(long)]
        message: String,
    },
    /// 登録を削除する
    Unregister {
        id: String,
        /// Gateway が置いたファイルも削除する
        #[arg(long)]
        purge_files: bool,
    },
    /// バージョンを検出し直す
    Detect {
        id: Option<String>,
        /// 登録前のディレクトリを調べる
        #[arg(long, conflicts_with = "id")]
        dir: Option<PathBuf>,
    },
    /// MC / Loader のバージョンを変え、全 MOD を解決し直す
    Retarget {
        id: String,
        #[arg(long)]
        mc: String,
        #[arg(long)]
        loader_version: String,
        #[command(flatten)]
        w: WriteOnly,
    },
    /// token
    #[command(subcommand)]
    Token(TokenCmd),
    /// MOD
    #[command(subcommand, name = "mod")]
    Mod(ModCmd),
    /// 配布するファイル（config など）
    #[command(subcommand)]
    File(FileCmd),
    /// 書き込み済みで未公開のリビジョンを公開する
    Publish { id: String },
    /// 未公開のリビジョンを破棄する
    Discard { id: String },
    /// リビジョン
    #[command(subcommand)]
    Revision(RevisionCmd),
    /// サーバの mods/ にある管理外のファイル
    #[command(subcommand)]
    Untracked(UntrackedCmd),
}

#[derive(Args, Clone, Copy)]
pub struct WriteOnly {
    /// サーバへの書き込みだけ行い、公開は `publish` で行う
    #[arg(long)]
    pub write_only: bool,
}

#[derive(Subcommand)]
pub enum ConfigCmd {
    Show,
    Set { key: String, value: String },
}

#[derive(Subcommand)]
pub enum TokenCmd {
    /// token を作り直す
    Rotate { id: String },
    /// 発行日時と最終使用日時
    Show { id: String },
}

#[derive(Subcommand)]
pub enum ModCmd {
    List {
        id: String,
    },
    /// Modrinth の MOD を追加する（URL / slug / project ID）
    Add {
        id: String,
        #[arg(required = true)]
        projects: Vec<String>,
        #[arg(long)]
        optional: bool,
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[arg(long)]
        comment: Option<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    /// 互換性のある新しい版を確認する
    Outdated {
        id: String,
    },
    /// 更新する（省略時はすべて）
    Update {
        id: String,
        items: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    /// カスタム MOD（jar）を登録する
    Upload {
        id: String,
        #[arg(required = true)]
        jars: Vec<std::path::PathBuf>,
        #[arg(long)]
        optional: bool,
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[arg(long)]
        comment: Option<String>,
        /// サーバにだけ置き、クライアントには配らない
        #[arg(long)]
        server_only: bool,
        #[command(flatten)]
        w: WriteOnly,
    },
    /// MOD を削除する
    Remove {
        id: String,
        #[arg(required = true)]
        items: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    /// 属性を変える
    Set {
        id: String,
        item: String,
        #[arg(long, conflicts_with = "optional")]
        required: bool,
        #[arg(long)]
        optional: bool,
        #[arg(long = "tag")]
        tags: Option<Vec<String>>,
        #[arg(long)]
        comment: Option<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
}

#[derive(Subcommand)]
pub enum RevisionCmd {
    List {
        id: String,
    },
    /// 過去のリビジョンに戻す（新しいリビジョンとして作る）
    Rollback {
        id: String,
        revision: u64,
        #[command(flatten)]
        w: WriteOnly,
    },
}

#[derive(Subcommand)]
pub enum UntrackedCmd {
    List {
        id: String,
    },
    /// Gateway が置いたのに手で変えられたファイルを、Gateway の版に戻す
    Restore {
        id: String,
        file: String,
    },
    /// 取り込む。Modrinth で見つかったものは既定ですべて取り込む
    Import {
        id: String,
        /// 取り込まないファイル（Modrinth で見つかったもの）
        #[arg(long = "skip")]
        skip: Vec<String>,
        /// 見つからなかったファイルの扱い: <file>=custom|server-only|skip
        #[arg(long = "as")]
        r#as: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum PolicyArg {
    Always,
    Once,
}

#[derive(Subcommand)]
pub enum FileCmd {
    List {
        id: String,
    },
    /// ファイルまたはフォルダを登録する（フォルダは中のファイルごとに登録する）
    Add {
        id: String,
        /// 手元のファイルまたはフォルダ
        source: std::path::PathBuf,
        /// 配る先のパス（例: config/xaerominimap.txt、フォルダなら config/xaero）
        #[arg(long = "as")]
        r#as: String,
        #[arg(long, value_enum)]
        policy: PolicyArg,
        #[arg(long)]
        optional: bool,
        #[command(flatten)]
        w: WriteOnly,
    },
    /// 登録を外す（配る先のパス）
    Remove {
        id: String,
        #[arg(required = true)]
        paths: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Platform {
    Linux,
    Macos,
    Windows,
}

#[derive(Subcommand)]
pub enum ServiceCmd {
    /// 登録して起動する（Linux: systemd、Mac: launchd、Windows: タスク スケジューラ）
    Install {
        /// 書き込む内容を表示するだけ
        #[arg(long)]
        print: bool,
        /// 対象の OS（--print で別の OS の定義を見るとき）
        #[arg(long, value_enum)]
        platform: Option<Platform>,
        /// systemd のユーザのサービスにする
        #[arg(long)]
        user: bool,
        /// システムのサービスを動かすユーザ（MC サーバと同じユーザ）
        #[arg(long)]
        run_as: Option<String>,
    },
    Uninstall {
        #[arg(long)]
        user: bool,
    },
    Status {
        #[arg(long)]
        user: bool,
    },
}
