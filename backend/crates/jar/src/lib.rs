//! es-jar: jar のメタデータ（Fabric / Quilt / Forge / NeoForge）を読む。

use std::io::{Cursor, Read};

use es_core::{Env, EnvSupport, Loader};
use serde_json::Value as Json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JarMeta {
    pub loader: Loader,
    pub mod_id: String,
    pub version: String,
    pub depends: Vec<String>,
    pub incompatible: Vec<String>,
    pub env: Env,
}

#[derive(Debug, thiserror::Error)]
pub enum JarError {
    #[error("not a valid jar: {0}")]
    Zip(String),
    #[error("no mod metadata found")]
    NoMetadata,
    #[error("invalid metadata in {file}: {reason}")]
    Invalid { file: &'static str, reason: String },
}

/// Loader 本体やゲームそのものなど、MOD として扱わない依存。
const IGNORED_DEPS: [&str; 7] = [
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "forge",
    "neoforge",
];

fn keep(id: &str) -> bool {
    !IGNORED_DEPS.contains(&id)
}

pub fn parse_jar(bytes: &[u8]) -> Result<JarMeta, JarError> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| JarError::Zip(e.to_string()))?;
    let mut read = |name: &str| -> Option<String> {
        let f = zip.by_name(name).ok()?;
        let mut s = String::new();
        // 細工された jar でメモリを使い切らないよう、メタデータは 1 MiB までしか読まない
        f.take(1 << 20).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let manifest_version = read("META-INF/MANIFEST.MF").and_then(|m| {
        m.lines().find_map(|l| {
            l.strip_prefix("Implementation-Version:")
                .map(|v| v.trim().to_string())
        })
    });
    if let Some(s) = read("META-INF/neoforge.mods.toml") {
        return parse_forge(
            &s,
            Loader::NeoForge,
            "META-INF/neoforge.mods.toml",
            manifest_version,
        );
    }
    if let Some(s) = read("META-INF/mods.toml") {
        return parse_forge(&s, Loader::Forge, "META-INF/mods.toml", manifest_version);
    }
    if let Some(s) = read("quilt.mod.json") {
        return parse_quilt(&s);
    }
    if let Some(s) = read("fabric.mod.json") {
        return parse_fabric(&s);
    }
    Err(JarError::NoMetadata)
}

fn env_from(side: &str) -> Env {
    match side {
        "client" => Env {
            client: EnvSupport::Required,
            server: EnvSupport::Unsupported,
        },
        "server" | "dedicated_server" => Env {
            client: EnvSupport::Unsupported,
            server: EnvSupport::Required,
        },
        _ => Env::BOTH,
    }
}

fn json(src: &str, file: &'static str) -> Result<Json, JarError> {
    serde_json::from_str(src).map_err(|e| JarError::Invalid {
        file,
        reason: e.to_string(),
    })
}

fn str_field(v: &Json, key: &str, file: &'static str) -> Result<String, JarError> {
    v.get(key)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| JarError::Invalid {
            file,
            reason: format!("missing {key}"),
        })
}

fn obj_keys(v: Option<&Json>) -> Vec<String> {
    v.and_then(Json::as_object)
        .map(|o| o.keys().filter(|k| keep(k)).cloned().collect())
        .unwrap_or_default()
}

fn parse_fabric(src: &str) -> Result<JarMeta, JarError> {
    const F: &str = "fabric.mod.json";
    let v = json(src, F)?;
    Ok(JarMeta {
        loader: Loader::Fabric,
        mod_id: str_field(&v, "id", F)?,
        version: str_field(&v, "version", F)?,
        depends: obj_keys(v.get("depends")),
        incompatible: obj_keys(v.get("breaks")),
        env: env_from(v.get("environment").and_then(Json::as_str).unwrap_or("*")),
    })
}

fn parse_quilt(src: &str) -> Result<JarMeta, JarError> {
    const F: &str = "quilt.mod.json";
    let v = json(src, F)?;
    let ql = v.get("quilt_loader").ok_or(JarError::Invalid {
        file: F,
        reason: "missing quilt_loader".into(),
    })?;
    let ids = |key: &str| -> Vec<String> {
        ql.get(key)
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|d| d.as_str().or_else(|| d.get("id").and_then(Json::as_str)))
                    .filter(|id| keep(id))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let env = v
        .pointer("/minecraft/environment")
        .and_then(Json::as_str)
        .unwrap_or("*");
    Ok(JarMeta {
        loader: Loader::Quilt,
        mod_id: str_field(ql, "id", F)?,
        version: str_field(ql, "version", F)?,
        depends: ids("depends"),
        incompatible: ids("breaks"),
        env: env_from(env),
    })
}

fn parse_forge(
    src: &str,
    loader: Loader,
    file: &'static str,
    manifest_version: Option<String>,
) -> Result<JarMeta, JarError> {
    let v: toml::Value = toml::from_str(src).map_err(|e| JarError::Invalid {
        file,
        reason: e.to_string(),
    })?;
    let m = v
        .get("mods")
        .and_then(|m| m.as_array())
        .and_then(|a| a.first())
        .ok_or(JarError::Invalid {
            file,
            reason: "missing [[mods]]".into(),
        })?;
    let mod_id = m
        .get("modId")
        .and_then(|x| x.as_str())
        .ok_or(JarError::Invalid {
            file,
            reason: "missing modId".into(),
        })?
        .to_string();
    let mut version = m
        .get("version")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    if version.contains("${file.jarVersion}") {
        version = version.replace(
            "${file.jarVersion}",
            manifest_version.as_deref().unwrap_or("unknown"),
        );
    }
    let mut depends = Vec::new();
    let mut incompatible = Vec::new();
    let deps = v
        .get("dependencies")
        .and_then(|d| d.get(&mod_id))
        .and_then(|d| d.as_array());
    for d in deps.into_iter().flatten() {
        let Some(id) = d.get("modId").and_then(|x| x.as_str()) else {
            continue;
        };
        if !keep(id) {
            continue;
        }
        let kind = match (
            d.get("type").and_then(|x| x.as_str()),
            d.get("mandatory").and_then(|x| x.as_bool()),
        ) {
            (Some(t), _) => t.to_ascii_lowercase(),
            (None, Some(true)) => "required".into(),
            _ => "optional".into(),
        };
        match kind.as_str() {
            "required" => depends.push(id.to_string()),
            "incompatible" => incompatible.push(id.to_string()),
            _ => {}
        }
    }
    Ok(JarMeta {
        loader,
        mod_id,
        version,
        depends,
        incompatible,
        env: Env::BOTH,
    })
}
