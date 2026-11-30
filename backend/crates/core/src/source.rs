use std::collections::HashMap;
use std::future::Future;

use serde::{Deserialize, Serialize};

use crate::{EnvSupport, Hashes};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub client_side: EnvSupport,
    pub server_side: EnvSupport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VersionType {
    Release,
    Beta,
    Alpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DependencyType {
    Required,
    Optional,
    Incompatible,
    Embedded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: DependencyType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub size: u64,
    pub hashes: Hashes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    pub version_type: VersionType,
    pub date_published: String,
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub files: Vec<VersionFile>,
    pub dependencies: Vec<Dependency>,
}

impl Version {
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or(self.files.first())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("http error: {0}")]
    Http(String),
    #[error("decode error: {0}")]
    Decode(String),
}

/// MOD の取得元（v1 は Modrinth のみ）。
pub trait ModSource: Send + Sync {
    fn project(
        &self,
        id_or_slug: &str,
    ) -> impl Future<Output = Result<Project, SourceError>> + Send;
    fn versions(
        &self,
        project_id: &str,
        loaders: &[&str],
        mc_version: &str,
    ) -> impl Future<Output = Result<Vec<Version>, SourceError>> + Send;
    fn version(
        &self,
        version_id: &str,
    ) -> impl Future<Output = Result<Version, SourceError>> + Send;
    fn versions_by_sha512(
        &self,
        hashes: &[String],
    ) -> impl Future<Output = Result<HashMap<String, Version>, SourceError>> + Send;
}
