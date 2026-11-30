//! es-resolver: Modrinth の MOD の依存関係を解決し、ロックファイルの項目を作る。
//! `ModSource` だけに依存する。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use es_core::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Modrinth {
        /// project ID または slug
        project: String,
        pinned_version: Option<String>,
        requirement: Requirement,
        tags: Vec<String>,
        comment: Option<String>,
        env_override: Option<Env>,
    },
    /// カスタムなど、解決済みの項目
    Item(Box<Item>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolveRequest {
    pub target: Target,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ResolveError {
    #[error("no compatible version of {project}{}", required_by.as_ref().map(|r| format!(" (required by {r})")).unwrap_or_default())]
    NoCompatibleVersion {
        project: String,
        required_by: Option<ItemId>,
    },
    #[error("{project}: version {wanted} is required, but {chosen} was already chosen")]
    VersionConflict {
        project: String,
        wanted: String,
        chosen: String,
    },
    #[error("conflicts: {}", .0.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("; "))]
    Conflicts(Vec<Conflict>),
    #[error(transparent)]
    Source(#[from] SourceError),
}

struct Explicit {
    requirement: Requirement,
    tags: Vec<String>,
    comment: Option<String>,
    env_override: Option<Env>,
}

struct Node {
    project: Project,
    version: Version,
    explicit: Option<Explicit>,
    depends: Vec<String>,
    incompatible: Vec<String>,
}

struct Job {
    /// project ID / slug。version だけ指定された依存では None
    project: Option<String>,
    version: Option<String>,
    required_by: Option<ItemId>,
    explicit: Option<Explicit>,
}

/// 互換性のあるバージョンのうち、release > beta > alpha、同じ種類では新しいものを選ぶ。
pub fn pick_version(mut versions: Vec<Version>) -> Option<Version> {
    versions.retain(|v| v.primary_file().is_some());
    versions.sort_by(|a, b| {
        a.version_type
            .cmp(&b.version_type)
            .then_with(|| b.date_published.cmp(&a.date_published))
    });
    versions.into_iter().next()
}

fn compatible(v: &Version, loaders: &[&str], mc: &str) -> bool {
    v.loaders.iter().any(|l| loaders.contains(&l.as_str()))
        && v.game_versions.iter().any(|g| g == mc)
}

pub async fn resolve<S: ModSource>(
    src: &S,
    req: &ResolveRequest,
) -> Result<Vec<Item>, ResolveError> {
    let loaders = query_loaders(req.target.loader, &req.target.mc_version);
    let mc = req.target.mc_version.as_str();
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    let mut queue: VecDeque<Job> = VecDeque::new();
    let mut passthrough = Vec::new();
    let mut dep_refs: Vec<(String, Vec<DepRef>)> = Vec::new();

    for e in &req.entries {
        match e {
            Entry::Item(i) => passthrough.push((**i).clone()),
            Entry::Modrinth {
                project,
                pinned_version,
                requirement,
                tags,
                comment,
                env_override,
            } => queue.push_back(Job {
                project: Some(project.clone()),
                version: pinned_version.clone(),
                required_by: None,
                explicit: Some(Explicit {
                    requirement: *requirement,
                    tags: tags.clone(),
                    comment: comment.clone(),
                    env_override: *env_override,
                }),
            }),
        }
    }

    while let Some(job) = queue.pop_front() {
        let no_version = |p: &str| ResolveError::NoCompatibleVersion {
            project: p.to_string(),
            required_by: job.required_by.clone(),
        };
        // version だけ指定された依存は、先に version を取って project を知る
        let pre_version = match (&job.project, &job.version) {
            (None, Some(vid)) => Some(src.version(vid).await?),
            _ => None,
        };
        let pref = job
            .project
            .clone()
            .or_else(|| pre_version.as_ref().map(|v| v.project_id.clone()))
            .expect("dependency has project or version");
        let project = match src.project(&pref).await {
            Ok(p) => p,
            Err(SourceError::NotFound(_)) => return Err(no_version(&pref)),
            Err(e) => return Err(e.into()),
        };
        if let Some(existing) = nodes.get_mut(&project.id) {
            if let Some(want) = &job.version
                && want != &existing.version.id
            {
                return Err(ResolveError::VersionConflict {
                    project: project.id,
                    wanted: want.clone(),
                    chosen: existing.version.id.clone(),
                });
            }
            if existing.explicit.is_none() {
                existing.explicit = job.explicit;
            }
            continue;
        }
        let version = match (pre_version, &job.version) {
            (Some(v), _) => v,
            (None, Some(vid)) => match src.version(vid).await {
                Ok(v) => v,
                Err(SourceError::NotFound(_)) => return Err(no_version(&project.id)),
                Err(e) => return Err(e.into()),
            },
            (None, None) => {
                let vs = src.versions(&project.id, &loaders, mc).await?;
                pick_version(
                    vs.into_iter()
                        .filter(|v| compatible(v, &loaders, mc))
                        .collect(),
                )
                .ok_or_else(|| no_version(&project.id))?
            }
        };
        if version.primary_file().is_none() {
            return Err(no_version(&project.id));
        }
        let me = ItemId::modrinth(&project.id);
        let mut depends = Vec::new();
        let mut incompatible = Vec::new();
        for d in &version.dependencies {
            match d.dependency_type {
                DependencyType::Required => {
                    // project が分かるものは ID で記録し、version だけのものは後で埋める
                    queue.push_back(Job {
                        project: d.project_id.clone(),
                        version: d.version_id.clone(),
                        required_by: Some(me.clone()),
                        explicit: None,
                    });
                    depends.push(DepRef {
                        project: d.project_id.clone(),
                        version: d.version_id.clone(),
                    });
                }
                DependencyType::Incompatible => {
                    if let Some(p) = &d.project_id {
                        incompatible.push(p.clone());
                    }
                }
                DependencyType::Optional | DependencyType::Embedded => {}
            }
        }
        nodes.insert(
            project.id.clone(),
            Node {
                project,
                version,
                explicit: job.explicit,
                depends: Vec::new(),
                incompatible,
            },
        );
        dep_refs.push((
            me.modrinth_project().expect("modrinth id").to_string(),
            depends,
        ));
    }

    // version だけで指定された依存を project ID に直す
    let by_version: BTreeMap<String, String> = nodes
        .values()
        .map(|n| (n.version.id.clone(), n.project.id.clone()))
        .collect();
    let slugs: BTreeMap<String, String> = nodes
        .values()
        .map(|n| (n.project.slug.clone(), n.project.id.clone()))
        .collect();
    for (owner, refs) in dep_refs {
        let ids = refs
            .into_iter()
            .filter_map(|r| match (r.project, r.version) {
                (Some(p), _) => Some(slugs.get(&p).cloned().unwrap_or(p)),
                (None, Some(v)) => by_version.get(&v).cloned(),
                _ => None,
            })
            .collect();
        if let Some(n) = nodes.get_mut(&owner) {
            n.depends = ids;
        }
    }

    // 必須の項目からたどれる依存は required
    let mut required: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<String> = nodes
        .iter()
        .filter(|(_, n)| {
            n.explicit
                .as_ref()
                .is_some_and(|e| e.requirement == Requirement::Required)
        })
        .map(|(id, _)| id.clone())
        .collect();
    while let Some(id) = stack.pop() {
        if required.insert(id.clone())
            && let Some(n) = nodes.get(&id)
        {
            stack.extend(n.depends.iter().cloned());
        }
    }

    let mut items: Vec<Item> = nodes
        .values()
        .map(|n| to_item(n, required.contains(&n.project.id)))
        .collect();
    items.extend(passthrough);
    items.sort_by(|a, b| a.item_id.cmp(&b.item_id));
    check_items(&items).map_err(ResolveError::Conflicts)?;
    Ok(items)
}

struct DepRef {
    project: Option<String>,
    version: Option<String>,
}

fn to_item(n: &Node, reachable_from_required: bool) -> Item {
    let file = n.version.primary_file().expect("checked");
    let (requirement, reason, tags, comment, env_override) = match &n.explicit {
        Some(e) => (
            e.requirement,
            InstallReason::Explicit,
            e.tags.clone(),
            e.comment.clone(),
            e.env_override,
        ),
        None => (
            if reachable_from_required {
                Requirement::Required
            } else {
                Requirement::Optional
            },
            InstallReason::Dependency,
            Vec::new(),
            None,
            None,
        ),
    };
    let mut depends_on: Vec<ItemId> = n.depends.iter().map(|p| ItemId::modrinth(p)).collect();
    depends_on.sort();
    depends_on.dedup();
    Item {
        item_id: ItemId::modrinth(&n.project.id),
        kind: ItemKind::Mod,
        path: format!("mods/{}", file.filename),
        download: Download::Url(file.url.clone()),
        hashes: file.hashes.clone(),
        size: file.size,
        requirement,
        reason,
        title: n.project.title.clone(),
        tags,
        comment,
        mod_info: Some(ModInfo {
            mod_id: None,
            version: ModVersion {
                modrinth_version_id: Some(n.version.id.clone()),
                version_number: n.version.version_number.clone(),
            },
            env: env_override.unwrap_or(Env {
                client: n.project.client_side,
                server: n.project.server_side,
            }),
            depends_on,
            incompatible_with: n.incompatible.iter().map(|p| ItemId::modrinth(p)).collect(),
        }),
        file: None,
    }
}
