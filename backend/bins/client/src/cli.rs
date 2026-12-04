use std::path::PathBuf;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};

/// 今の言語で説明文を付けたコマンドの定義
pub fn command() -> clap::Command {
    es_cli::localize(Cli::command(), env!("CARGO_PKG_VERSION"))
}

// 説明文は実行時に今の言語で引く（backend/locales/help.json）
#[derive(Parser)]
#[command(name = "end-ship", about = tr!("help.client.about"))]
pub struct Cli {
    #[command(flatten)]
    pub g: Global,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Args, Clone)]
pub struct Global {
    #[arg(long, global = true, help = tr!("help.client.data_dir"))]
    pub data_dir: Option<PathBuf>,
    #[arg(long, global = true, help = tr!("help.json"))]
    pub json: bool,
    #[arg(short = 'y', long = "yes", global = true, help = tr!("help.yes"))]
    pub yes: bool,
    // End Ship では何も変わらない（Gateway と共通の選択肢として受け付けるだけ）
    #[arg(short, long, global = true, hide = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
    #[arg(short, long, global = true, help = tr!("help.quiet"))]
    pub quiet: bool,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(subcommand, about = tr!("help.client.gateway"))]
    Gateway(GatewayCmd),
    #[command(about = tr!("help.client.launch"))]
    Launch {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
        #[arg(long, help = tr!("help.client.launch.offline"))]
        offline: bool,
        #[arg(long, help = tr!("help.client.launch.no_sync"))]
        no_sync: bool,
        #[arg(long, value_enum, default_value = "ask", hide_possible_values = true, help = tr!("help.client.on_conflict"))]
        on_conflict: OnConflict,
    },
    #[command(about = tr!("help.client.sync"))]
    Sync {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
        #[arg(long, value_enum, default_value = "ask", hide_possible_values = true, help = tr!("help.client.on_conflict"))]
        on_conflict: OnConflict,
    },
    #[command(about = tr!("help.client.status"))]
    Status {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(about = tr!("help.client.diff"))]
    Diff {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(about = tr!("help.client.mods"))]
    Mods {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(subcommand, about = tr!("help.client.optional"))]
    Optional(OptionalCmd),
    #[command(subcommand, about = tr!("help.client.usermod"))]
    Usermod(UsermodCmd),
    #[command(subcommand, about = tr!("help.client.jvm"))]
    Jvm(JvmCmd),
    #[command(about = tr!("help.client.open"))]
    Open {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(about = tr!("help.client.doctor"))]
    Doctor,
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

#[derive(Subcommand)]
pub enum GatewayCmd {
    #[command(about = tr!("help.client.gateway.add"))]
    Add {
        #[arg(required_unless_present_all = ["url", "id"], help = tr!("help.client.gateway.add.code"))]
        code: Option<String>,
        #[arg(long, requires_all = ["id", "token_stdin"], conflicts_with = "code", help = tr!("help.client.gateway.add.url"))]
        url: Option<String>,
        #[arg(long, requires = "url", help = tr!("help.client.gateway.add.id"))]
        id: Option<String>,
        #[arg(long, requires = "url", help = tr!("help.client.gateway.add.token_stdin"))]
        token_stdin: bool,
        #[arg(long, help = tr!("help.client.gateway.add.name"))]
        name: Option<String>,
    },
    #[command(about = tr!("help.client.gateway.list"))]
    List,
    #[command(about = tr!("help.client.gateway.set"))]
    #[command(group(clap::ArgGroup::new("change").required(true).multiple(true).args(["url", "name"])))]
    Set {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
        #[arg(long, value_parser = http_url, help = tr!("help.client.gateway.set.url"))]
        url: Option<String>,
        #[arg(long, help = tr!("help.client.gateway.set.name"))]
        name: Option<String>,
        #[arg(long, help = tr!("help.client.no_verify"))]
        no_verify: bool,
    },
    #[command(about = tr!("help.client.gateway.token"))]
    Token {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
        #[arg(long, help = tr!("help.client.no_verify"))]
        no_verify: bool,
    },
    #[command(about = tr!("help.client.gateway.remove"))]
    Remove {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum OptionalCmd {
    #[command(about = tr!("help.client.optional.list"))]
    List {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(about = tr!("help.client.optional.enable"), override_usage = "end-ship optional enable [OPTIONS] [GW] <ITEM>...")]
    Enable {
        #[arg(required = true, value_name = "GW ITEM", help = tr!("help.client.optional.items"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.optional.disable"), override_usage = "end-ship optional disable [OPTIONS] [GW] <ITEM>...")]
    Disable {
        #[arg(required = true, value_name = "GW ITEM", help = tr!("help.client.optional.items"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.optional.remove"), override_usage = "end-ship optional remove [OPTIONS] [GW] <ITEM>...")]
    Remove {
        #[arg(required = true, value_name = "GW ITEM", help = tr!("help.client.optional.items"))]
        args: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum JvmCmd {
    #[command(about = tr!("help.client.jvm.show"))]
    Show {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(about = tr!("help.client.jvm.set"), override_usage = "end-ship jvm set [OPTIONS] [GW] <ARGS>")]
    Set {
        #[arg(required = true, num_args = 1..=2, allow_hyphen_values = true, value_name = "GW ARGS", help = tr!("help.client.jvm.args"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.jvm.reset"))]
    Reset {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum UsermodCmd {
    #[command(about = tr!("help.client.usermod.list"))]
    List {
        #[arg(help = tr!("help.client.gw"))]
        gw: Option<String>,
    },
    #[command(about = tr!("help.client.usermod.add"), override_usage = "end-ship usermod add [OPTIONS] [GW] <JAR>")]
    Add {
        #[arg(required = true, num_args = 1..=2, value_name = "GW JAR", help = tr!("help.client.usermod.jar"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.usermod.remove"), override_usage = "end-ship usermod remove [OPTIONS] [GW] <FILE>")]
    Remove {
        #[arg(required = true, num_args = 1..=2, value_name = "GW FILE", help = tr!("help.client.usermod.file"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.usermod.enable"), override_usage = "end-ship usermod enable [OPTIONS] [GW] <FILE>")]
    Enable {
        #[arg(required = true, num_args = 1..=2, value_name = "GW FILE", help = tr!("help.client.usermod.file"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.usermod.disable"), override_usage = "end-ship usermod disable [OPTIONS] [GW] <FILE>")]
    Disable {
        #[arg(required = true, num_args = 1..=2, value_name = "GW FILE", help = tr!("help.client.usermod.file"))]
        args: Vec<String>,
    },
    #[command(about = tr!("help.client.usermod.force"), override_usage = "end-ship usermod force [OPTIONS] [GW] <FILE>")]
    Force {
        #[arg(required = true, num_args = 1..=2, value_name = "GW FILE", help = tr!("help.client.usermod.file"))]
        args: Vec<String>,
        #[arg(long, help = tr!("help.client.usermod.force.off"))]
        off: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OnConflict {
    Ask,
    Keep,
    Theirs,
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
