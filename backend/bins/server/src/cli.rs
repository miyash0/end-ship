use std::path::PathBuf;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};

/// 今の言語で説明文を付けたコマンドの定義
pub fn command() -> clap::Command {
    es_cli::localize(Cli::command(), env!("CARGO_PKG_VERSION"))
}

// 説明文は実行時に今の言語で引く（backend/locales/help.json）
#[derive(Parser)]
#[command(name = "end-gateway", about = tr!("help.server.about"))]
pub struct Cli {
    #[command(flatten)]
    pub g: Global,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Args, Clone)]
pub struct Global {
    #[arg(long, global = true, help = tr!("help.server.data_dir"))]
    pub data_dir: Option<PathBuf>,
    #[arg(long, global = true, help = tr!("help.json"))]
    pub json: bool,
    #[arg(short = 'y', long = "yes", global = true, help = tr!("help.yes"))]
    pub yes: bool,
    #[arg(short, long, global = true, action = clap::ArgAction::Count, help = tr!("help.server.verbose"))]
    pub verbose: u8,
    #[arg(short, long, global = true, help = tr!("help.quiet"))]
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
    #[command(about = tr!("help.server.list"))]
    List,
    #[command(about = tr!("help.server.show"))]
    Show {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.register"))]
    Register {
        #[arg(help = tr!("help.server.register.id"))]
        id: String,
        #[arg(long, help = tr!("help.server.register.dir"))]
        dir: PathBuf,
        #[arg(long, help = tr!("help.server.name"))]
        name: Option<String>,
        #[arg(long, help = tr!("help.server.register.server_address"))]
        server_address: Option<String>,
        #[arg(long, requires_all = ["loader", "loader_version"], help = tr!("help.server.register.mc"))]
        mc: Option<String>,
        #[arg(long, value_enum, requires_all = ["mc", "loader_version"], help = tr!("help.server.register.loader"))]
        loader: Option<LoaderArg>,
        #[arg(long, requires_all = ["mc", "loader"], help = tr!("help.server.register.loader_version"))]
        loader_version: Option<String>,
    },
    #[command(about = tr!("help.server.set"))]
    #[command(group(clap::ArgGroup::new("change").required(true).multiple(true).args(["name", "server_address"])))]
    Set {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(long, help = tr!("help.server.name"))]
        name: Option<String>,
        #[arg(long, help = tr!("help.server.set.server_address"))]
        server_address: Option<String>,
    },
    #[command(about = tr!("help.server.enable"))]
    Enable {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.disable"))]
    Disable {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(long, help = tr!("help.server.disable.message"))]
        message: String,
    },
    #[command(about = tr!("help.server.unregister"))]
    Unregister {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(long, help = tr!("help.server.unregister.purge_files"))]
        purge_files: bool,
    },
    #[command(about = tr!("help.server.detect"))]
    Detect {
        #[arg(required_unless_present = "dir", help = tr!("help.server.id"))]
        id: Option<String>,
        #[arg(long, conflicts_with = "id", help = tr!("help.server.detect.dir"))]
        dir: Option<PathBuf>,
    },
    #[command(about = tr!("help.server.retarget"))]
    Retarget {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(long, help = tr!("help.server.retarget.mc"))]
        mc: String,
        #[arg(long, help = tr!("help.server.retarget.loader_version"))]
        loader_version: String,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(subcommand, name = "mod", about = tr!("help.server.mod"))]
    Mod(ModCmd),
    #[command(subcommand, about = tr!("help.server.file"))]
    File(FileCmd),
    #[command(subcommand, about = tr!("help.server.untracked"))]
    Untracked(UntrackedCmd),
    #[command(about = tr!("help.server.publish"))]
    Publish {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.discard"))]
    Discard {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(subcommand, about = tr!("help.server.revision"))]
    Revision(RevisionCmd),
    #[command(subcommand, about = tr!("help.server.token"))]
    Token(TokenCmd),
    #[command(subcommand, name = "jvm-args", about = tr!("help.server.jvm_args"))]
    JvmArgs(JvmArgsCmd),
    #[command(about = tr!("help.server.serve"))]
    Serve {
        #[arg(long, help = tr!("help.server.serve.listen"))]
        listen: Option<std::net::SocketAddr>,
        #[arg(long, help = tr!("help.server.serve.admin_listen"))]
        admin_listen: Option<std::net::SocketAddr>,
    },
    #[command(about = tr!("help.server.gui"))]
    Gui {
        #[arg(long, help = tr!("help.server.gui.no_open"))]
        no_open: bool,
    },
    #[command(subcommand, about = tr!("help.server.service"))]
    Service(ServiceCmd),
    #[command(subcommand, about = tr!("help.server.config"))]
    Config(ConfigCmd),
    #[command(about = tr!("help.locale"))]
    Locale {
        #[arg(help = tr!("help.locale.value"))]
        value: Option<es_core::Locale>,
    },
    #[command(about = tr!("help.version"))]
    Version,
    #[command(about = tr!("help.completions"))]
    Completions {
        #[arg(help = tr!("help.completions.shell"))]
        shell: clap_complete::Shell,
    },
}

#[derive(Args, Clone, Copy)]
pub struct WriteOnly {
    #[arg(long, help = tr!("help.server.write_only"))]
    pub write_only: bool,
}

#[derive(Subcommand)]
pub enum ConfigCmd {
    #[command(about = tr!("help.server.config.show"))]
    Show,
    #[command(about = tr!("help.server.config.set"))]
    Set {
        #[arg(help = tr!("help.server.config.set.key"))]
        key: String,
        #[arg(help = tr!("help.server.config.set.value"))]
        value: String,
    },
}

#[derive(Subcommand)]
pub enum JvmArgsCmd {
    #[command(about = tr!("help.server.jvm_args.show"))]
    Show {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.jvm_args.set"))]
    Set {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(allow_hyphen_values = true, help = tr!("help.server.jvm_args.set.args"))]
        args: String,
    },
}

#[derive(Subcommand)]
pub enum TokenCmd {
    #[command(about = tr!("help.server.token.show"))]
    Show {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.token.rotate"))]
    Rotate {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
}

#[derive(Subcommand)]
pub enum ModCmd {
    #[command(about = tr!("help.server.mod.list"))]
    List {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.mod.add"))]
    Add {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(required = true, help = tr!("help.server.mod.add.projects"))]
        projects: Vec<String>,
        #[arg(long, help = tr!("help.server.mod.optional"))]
        optional: bool,
        #[arg(long = "tag", value_name = "TAG", help = tr!("help.server.mod.tag"))]
        tags: Vec<String>,
        #[arg(long, help = tr!("help.server.mod.comment"))]
        comment: Option<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(about = tr!("help.server.mod.upload"))]
    Upload {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(required = true, help = tr!("help.server.mod.upload.jars"))]
        jars: Vec<std::path::PathBuf>,
        #[arg(long, help = tr!("help.server.mod.optional"))]
        optional: bool,
        #[arg(long = "tag", value_name = "TAG", help = tr!("help.server.mod.tag"))]
        tags: Vec<String>,
        #[arg(long, help = tr!("help.server.mod.comment"))]
        comment: Option<String>,
        #[arg(long, help = tr!("help.server.mod.upload.server_only"))]
        server_only: bool,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(about = tr!("help.server.mod.remove"))]
    Remove {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(required = true, help = tr!("help.server.mod.items"))]
        items: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(about = tr!("help.server.mod.set"))]
    Set {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(help = tr!("help.server.mod.item"))]
        item: String,
        #[arg(long, conflicts_with = "optional", help = tr!("help.server.mod.set.required"))]
        required: bool,
        #[arg(long, help = tr!("help.server.mod.set.optional"))]
        optional: bool,
        #[arg(long = "tag", value_name = "TAG", help = tr!("help.server.mod.set.tag"))]
        tags: Option<Vec<String>>,
        #[arg(long, help = tr!("help.server.mod.comment"))]
        comment: Option<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(about = tr!("help.server.mod.outdated"))]
    Outdated {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.mod.update"))]
    Update {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(help = tr!("help.server.mod.update.items"))]
        items: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
}

#[derive(Subcommand)]
pub enum RevisionCmd {
    #[command(about = tr!("help.server.revision.list"))]
    List {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.revision.rollback"))]
    Rollback {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(help = tr!("help.server.revision.rollback.revision"))]
        revision: u64,
        #[command(flatten)]
        w: WriteOnly,
    },
}

#[derive(Subcommand)]
pub enum UntrackedCmd {
    #[command(about = tr!("help.server.untracked.list"))]
    List {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.untracked.import"))]
    Import {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(long = "skip", value_name = "FILE", help = tr!("help.server.untracked.import.skip"))]
        skip: Vec<String>,
        #[arg(long = "as", value_name = "FILE=KIND", help = tr!("help.server.untracked.import.as"))]
        r#as: Vec<String>,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(about = tr!("help.server.untracked.restore"))]
    Restore {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(help = tr!("help.server.untracked.restore.file"))]
        file: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum PolicyArg {
    Always,
    Once,
}

#[derive(Subcommand)]
pub enum FileCmd {
    #[command(about = tr!("help.server.file.list"))]
    List {
        #[arg(help = tr!("help.server.id"))]
        id: String,
    },
    #[command(about = tr!("help.server.file.add"))]
    Add {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(help = tr!("help.server.file.add.source"))]
        source: std::path::PathBuf,
        #[arg(long = "as", value_name = "PATH", help = tr!("help.server.file.add.as"))]
        r#as: String,
        #[arg(long, value_enum, hide_possible_values = true, help = tr!("help.server.file.add.policy"))]
        policy: PolicyArg,
        #[arg(long, help = tr!("help.server.file.add.optional"))]
        optional: bool,
        #[command(flatten)]
        w: WriteOnly,
    },
    #[command(about = tr!("help.server.file.remove"))]
    Remove {
        #[arg(help = tr!("help.server.id"))]
        id: String,
        #[arg(required = true, value_name = "PATH", help = tr!("help.server.file.remove.paths"))]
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
    #[command(about = tr!("help.server.service.install"))]
    Install {
        #[arg(long, help = tr!("help.server.service.install.print"))]
        print: bool,
        #[arg(long, value_enum, requires = "print", help = tr!("help.server.service.install.platform"))]
        platform: Option<Platform>,
        #[arg(long, help = tr!("help.server.service.install.user"))]
        user: bool,
        #[arg(long, help = tr!("help.server.service.install.run_as"))]
        run_as: Option<String>,
    },
    #[command(about = tr!("help.server.service.uninstall"))]
    Uninstall {
        #[arg(long, help = tr!("help.server.service.user"))]
        user: bool,
    },
    #[command(about = tr!("help.server.service.status"))]
    Status {
        #[arg(long, help = tr!("help.server.service.user"))]
        user: bool,
    },
}
