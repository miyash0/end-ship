//! サーバのディレクトリから MC と Loader のバージョンを検出する（version-detection 3.1）。
use std::cmp::Ordering;
use std::path::Path;

use es_api::admin::DetectResponse;
use es_core::{Loader, Target};

/// 数字の並びとして比べる（`0.16.10` > `0.16.5`）。
pub fn cmp_version(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    parts(a).cmp(&parts(b)).then_with(|| a.cmp(b))
}

fn subdirs(p: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    v.sort_by(|a, b| cmp_version(a, b));
    v
}

/// 起動スクリプトの中身（参照しているライブラリの版を優先するため）。
fn scripts(dir: &Path) -> String {
    [
        "run.sh",
        "run.bat",
        "user_jvm_args.txt",
        "start.sh",
        "start.bat",
    ]
    .iter()
    .filter_map(|f| std::fs::read_to_string(dir.join(f)).ok())
    .collect::<Vec<_>>()
    .join("\n")
}

/// 候補から 1 つ選ぶ。スクリプトが参照するものを優先し、無ければ最も新しいもの。
fn choose(
    cands: &[String],
    lib_rel: &str,
    scripts: &str,
    notes: &mut Vec<String>,
    what: &str,
) -> Option<String> {
    if cands.is_empty() {
        return None;
    }
    let referenced = cands
        .iter()
        .rev()
        .find(|c| scripts.contains(&format!("{lib_rel}/{c}")));
    let pick = referenced
        .unwrap_or_else(|| cands.last().expect("non-empty"))
        .clone();
    if cands.len() > 1 {
        let others: Vec<&str> = cands
            .iter()
            .filter(|c| **c != pick)
            .map(String::as_str)
            .collect();
        notes.push(format!(
            "multiple {what} versions found; using {pick}, ignoring {}",
            others.join(", ")
        ));
    }
    Some(pick)
}

/// NeoForge の版から MC の版を求める（`21.1.x` → `1.21.1`、`21.0.x` → `1.21`）。
fn neoforge_mc(v: &str) -> Option<String> {
    let mut it = v.split('.');
    let major = it.next()?;
    let minor = it.next()?;
    Some(if minor == "0" {
        format!("1.{major}")
    } else {
        format!("1.{major}.{minor}")
    })
}

pub fn detect(dir: &Path) -> DetectResponse {
    let lib = dir.join("libraries");
    let sc = scripts(dir);
    let mut notes = Vec::new();
    let mut found: Vec<(Loader, String, Option<String>)> = Vec::new();

    let neo_rel = "libraries/net/neoforged/neoforge";
    if let Some(v) = choose(
        &subdirs(&lib.join("net/neoforged/neoforge")),
        neo_rel,
        &sc,
        &mut notes,
        "neoforge",
    ) {
        let mc = neoforge_mc(&v);
        found.push((Loader::NeoForge, v, mc));
    }
    let forge_rel = "libraries/net/minecraftforge/forge";
    if let Some(v) = choose(
        &subdirs(&lib.join("net/minecraftforge/forge")),
        forge_rel,
        &sc,
        &mut notes,
        "forge",
    ) {
        match v.split_once('-') {
            Some((mc, fv)) => found.push((Loader::Forge, fv.to_string(), Some(mc.to_string()))),
            None => found.push((Loader::Forge, v, None)),
        }
    }
    let quilt_rel = "libraries/org/quiltmc/quilt-loader";
    if let Some(v) = choose(
        &subdirs(&lib.join("org/quiltmc/quilt-loader")),
        quilt_rel,
        &sc,
        &mut notes,
        "quilt-loader",
    ) {
        found.push((Loader::Quilt, v, None));
    }
    let fabric_rel = "libraries/net/fabricmc/fabric-loader";
    if let Some(v) = choose(
        &subdirs(&lib.join("net/fabricmc/fabric-loader")),
        fabric_rel,
        &sc,
        &mut notes,
        "fabric-loader",
    ) {
        found.push((Loader::Fabric, v, None));
    }
    if found.len() > 1 {
        let names: Vec<&str> = found.iter().map(|f| f.0.as_str()).collect();
        notes.push(format!(
            "multiple loaders found ({}); using {}",
            names.join(", "),
            names[0]
        ));
    }

    // MC の版: ライブラリ → Fabric のサーバ jar → Loader から分かる版
    let mc_lib = choose(
        &subdirs(&lib.join("net/minecraft/server")),
        "libraries/net/minecraft/server",
        &sc,
        &mut notes,
        "minecraft",
    );
    let mc_fabric = std::fs::read_dir(dir.join(".fabric/server"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix("-server.jar").map(str::to_string))
        .max_by(|a, b| cmp_version(a, b));

    let first = found.into_iter().next();
    let mc_version = mc_lib
        .or(mc_fabric)
        .or_else(|| first.as_ref().and_then(|f| f.2.clone()));
    let loader = first.as_ref().map(|f| f.0);
    let loader_version = first.map(|f| f.1);
    let target = match (&mc_version, loader, &loader_version) {
        (Some(mc), Some(l), Some(lv)) => Some(Target {
            mc_version: mc.clone(),
            loader: l,
            loader_version: lv.clone(),
        }),
        _ => None,
    };
    DetectResponse {
        target,
        mc_version,
        loader,
        loader_version,
        notes,
    }
}
