use clap::{Parser, Subcommand};

/// End Ship Gateway
#[derive(Parser)]
#[command(name = "end-ship-gateway", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the version
    Version,
}

fn main() {
    match Cli::parse().command {
        Command::Version => println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION")),
    }
}
