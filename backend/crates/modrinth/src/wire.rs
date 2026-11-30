//! Modrinth の JSON。想定外の値でも解析を失敗させない。
use es_core::{
    Dependency, DependencyType, EnvSupport, Hashes, Project, Version, VersionFile, VersionType,
};
use serde::Deserialize;

fn env(s: &str) -> EnvSupport {
    match s {
        "required" => EnvSupport::Required,
        "unsupported" => EnvSupport::Unsupported,
        _ => EnvSupport::Optional,
    }
}

#[derive(Deserialize)]
pub struct WProject {
    id: String,
    slug: String,
    title: String,
    #[serde(default)]
    client_side: String,
    #[serde(default)]
    server_side: String,
}

impl From<WProject> for Project {
    fn from(w: WProject) -> Self {
        Project {
            id: w.id,
            slug: w.slug,
            title: w.title,
            client_side: env(&w.client_side),
            server_side: env(&w.server_side),
        }
    }
}

#[derive(Deserialize)]
struct WHashes {
    #[serde(default)]
    sha1: String,
    #[serde(default)]
    sha512: String,
}

#[derive(Deserialize)]
struct WFile {
    url: String,
    filename: String,
    #[serde(default)]
    primary: bool,
    #[serde(default)]
    size: u64,
    hashes: WHashes,
}

#[derive(Deserialize)]
struct WDep {
    version_id: Option<String>,
    project_id: Option<String>,
    #[serde(default)]
    dependency_type: String,
}

#[derive(Deserialize)]
pub struct WVersion {
    id: String,
    project_id: String,
    version_number: String,
    #[serde(default)]
    version_type: String,
    #[serde(default)]
    date_published: String,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    files: Vec<WFile>,
    #[serde(default)]
    dependencies: Vec<WDep>,
}

impl From<WVersion> for Version {
    fn from(w: WVersion) -> Self {
        Version {
            id: w.id,
            project_id: w.project_id,
            version_number: w.version_number,
            version_type: match w.version_type.as_str() {
                "release" => VersionType::Release,
                "beta" => VersionType::Beta,
                _ => VersionType::Alpha,
            },
            date_published: w.date_published,
            loaders: w.loaders,
            game_versions: w.game_versions,
            files: w
                .files
                .into_iter()
                .map(|f| VersionFile {
                    url: f.url,
                    filename: f.filename,
                    primary: f.primary,
                    size: f.size,
                    hashes: Hashes {
                        sha1: f.hashes.sha1.to_lowercase(),
                        sha512: f.hashes.sha512.to_lowercase(),
                    },
                })
                .collect(),
            dependencies: w
                .dependencies
                .into_iter()
                .map(|d| Dependency {
                    version_id: d.version_id,
                    project_id: d.project_id,
                    dependency_type: match d.dependency_type.as_str() {
                        "required" => DependencyType::Required,
                        "incompatible" => DependencyType::Incompatible,
                        "embedded" => DependencyType::Embedded,
                        _ => DependencyType::Optional,
                    },
                })
                .collect(),
        }
    }
}
