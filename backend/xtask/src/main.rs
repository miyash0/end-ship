//! 開発用のタスク（`cargo xtask <command>`）

use clap::{Parser, Subcommand};
use std::{fs, io, path::PathBuf};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// es-api の型から frontend/packages/api-types の TypeScript を生成する
    GenTypes,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match Cli::parse().command {
        Command::GenTypes => gen_types()?,
    }
    Ok(())
}

/// 生成先（ワークディレクトリに依存させないため、このクレートの位置から組み立てる）
fn generated_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../frontend/packages/api-types/src/generated")
}

fn gen_types() -> Result<(), Box<dyn std::error::Error>> {
    let dir = generated_dir();
    // 削除した型の古いファイルを残さないよう、生成物の .ts を消してから書き出す
    if dir.exists() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "ts") {
                fs::remove_file(path)?;
            }
        }
    } else {
        fs::create_dir_all(&dir)?;
    }
    es_api::export_types(&dir)?;
    write_index(&dir)?;
    println!("generated {}", dir.display());
    Ok(())
}

/// 生成した型をまとめて再エクスポートする index.ts を書く（順番を固定して決定的にする）
fn write_index(dir: &PathBuf) -> io::Result<()> {
    let mut names: Vec<String> = fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".ts").map(str::to_owned))
        .filter(|n| n != "index")
        .collect();
    names.sort();
    let mut out = String::from("// cargo xtask gen-types が生成したファイル。手で編集しない\n");
    for n in names {
        out.push_str(&format!("export type {{ {n} }} from \"./{n}\";\n"));
    }
    fs::write(dir.join("index.ts"), out)
}
