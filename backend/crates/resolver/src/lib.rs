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
    /// 前のロックファイルで選ばれていた版（project ID → version ID）。
    /// 互換性があればそのまま使い、勝手に更新しない（config-change 3.2）
    pub locked: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ResolveError {
    #[error("project not found: {project}")]
    ProjectNotFound { project: String },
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
    #[error("invalid file in {project}: {reason}")]
    InvalidFile { project: String, reason: String },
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
    /// 明示的な固定か、依存の version 指定で選んだ
    pinned: bool,
    explicit: Option<Explicit>,
    depends: Vec<DepRef>,
    incompatible: Vec<DepRef>,
}

#[derive(Clone)]
struct DepRef {
    project: Option<String>,
    version: Option<String>,
}

struct Job {
    /// project ID / slug。version だけ指定された依存では None
    project: Option<String>,
    version: Option<String>,
    required_by: Option<ItemId>,
    explicit: Option<Explicit>,
}

enum Internal {
    /// 固定なしで選んだ版と違う version を依存が指定していた。その版に固定してやり直す
    Repin {
        project: String,
        version: String,
    },
    Public(ResolveError),
}

impl<E: Into<ResolveError>> From<E> for Internal {
    fn from(e: E) -> Self {
        Internal::Public(e.into())
    }
}

/// 互換性のあるバージョンのうち、release > beta > alpha、同じ種類では新しいものを選ぶ。
pub fn pick_version(mut versions: Vec<Version>) -> Option<Version> {
    versions.retain(|v| v.primary_file().is_some());
    versions.sort_by(|a, b| {
        a.version_type
            .cmp(&b.version_type)
            .then_with(|| date_key(&b.date_published).cmp(&date_key(&a.date_published)))
    });
    versions.into_iter().next()
}

/// RFC 3339 の小数秒の桁数が違っても正しく並ぶように、秒より下を 9 桁にそろえる。
fn date_key(s: &str) -> String {
    let s = s.trim_end_matches('Z');
    match s.split_once('.') {
        Some((head, frac)) => {
            let digits: String = frac.chars().take_while(char::is_ascii_digit).collect();
            format!("{head}.{digits:0<9}")
        }
        None => format!("{s}.000000000"),
    }
}

fn compatible(v: &Version, loaders: &[&str], mc: &str) -> bool {
    v.loaders.iter().any(|l| loaders.contains(&l.as_str()))
        && v.game_versions.iter().any(|g| g == mc)
}

pub async fn resolve<S: ModSource>(
    src: &S,
    req: &ResolveRequest,
) -> Result<Vec<Item>, ResolveError> {
    let mut forced: BTreeMap<String, String> = BTreeMap::new();
    loop {
        match resolve_once(src, req, &forced).await {
            Ok(items) => return Ok(items),
            Err(Internal::Public(e)) => return Err(e),
            Err(Internal::Repin { project, version }) => {
                if let Some(chosen) = forced.get(&project) {
                    return Err(ResolveError::VersionConflict {
                        project,
                        wanted: version,
                        chosen: chosen.clone(),
                    });
                }
                forced.insert(project, version);
            }
        }
    }
}

async fn resolve_once<S: ModSource>(
    src: &S,
    req: &ResolveRequest,
    forced: &BTreeMap<String, String>,
) -> Result<Vec<Item>, Internal> {
    let loaders = query_loaders(req.target.loader, &req.target.mc_version);
    let mc = req.target.mc_version.as_str();
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    let mut queue: VecDeque<Job> = VecDeque::new();
    let mut passthrough = Vec::new();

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
        let no_version = |p: &str| -> Internal {
            ResolveError::NoCompatibleVersion {
                project: p.to_string(),
                required_by: job.required_by.clone(),
            }
            .into()
        };
        let explicit_pin = job.explicit.is_some() && job.version.is_some();
        // version だけ指定された依存は、先に version を取って project を知る
        let pre_version = match (&job.project, &job.version) {
            (None, Some(vid)) => match src.version(vid).await {
                Ok(v) => Some(v),
                Err(SourceError::NotFound(_)) => return Err(no_version(vid)),
                Err(e) => return Err(e.into()),
            },
            _ => None,
        };
        let pref = job
            .project
            .clone()
            .or_else(|| pre_version.as_ref().map(|v| v.project_id.clone()))
            .expect("dependency has project or version");
        let project = match src.project(&pref).await {
            Ok(p) => p,
            Err(SourceError::NotFound(_)) if job.required_by.is_none() => {
                return Err(ResolveError::ProjectNotFound { project: pref }.into());
            }
            Err(SourceError::NotFound(_)) => return Err(no_version(&pref)),
            Err(e) => return Err(e.into()),
        };
        let wanted = job
            .version
            .clone()
            .or_else(|| forced.get(&project.id).cloned());
        if let Some(existing) = nodes.get_mut(&project.id) {
            if let Some(want) = &wanted
                && want != &existing.version.id
            {
                if existing.pinned {
                    return Err(ResolveError::VersionConflict {
                        project: project.id,
                        wanted: want.clone(),
                        chosen: existing.version.id.clone(),
                    }
                    .into());
                }
                return Err(Internal::Repin {
                    project: project.id,
                    version: want.clone(),
                });
            }
            if existing.explicit.is_none() {
                existing.explicit = job.explicit;
            }
            continue;
        }
        let version = match (pre_version, &wanted) {
            (Some(v), _) => v,
            (None, Some(vid)) => match src.version(vid).await {
                Ok(v) => v,
                Err(SourceError::NotFound(_)) => return Err(no_version(&project.id)),
                Err(e) => return Err(e.into()),
            },
            (None, None) => 'pick: {
                if let Some(lv) = req.locked.get(&project.id)
                    && let Ok(v) = src.version(lv).await
                    && v.project_id == project.id
                    && compatible(&v, &loaders, mc)
                {
                    break 'pick v;
                }
                let vs = src.versions(&project.id, &loaders, mc).await?;
                pick_version(
                    vs.into_iter()
                        .filter(|v| compatible(v, &loaders, mc))
                        .collect(),
                )
                .ok_or_else(|| no_version(&project.id))?
            }
        };
        if version.primary_file().is_none() || version.project_id != project.id {
            return Err(no_version(&project.id));
        }
        // 管理者が明示的に固定したもの以外は、Loader と MC のバージョンが合うことを確かめる
        if !explicit_pin && !compatible(&version, &loaders, mc) {
            return Err(no_version(&project.id));
        }
        let me = ItemId::modrinth(&project.id);
        let mut depends = Vec::new();
        let mut incompatible = Vec::new();
        for d in &version.dependencies {
            let r = DepRef {
                project: d.project_id.clone(),
                version: d.version_id.clone(),
            };
            match d.dependency_type {
                DependencyType::Required => {
                    queue.push_back(Job {
                        project: d.project_id.clone(),
                        version: d.version_id.clone(),
                        required_by: Some(me.clone()),
                        explicit: None,
                    });
                    depends.push(r);
                }
                DependencyType::Incompatible => incompatible.push(r),
                DependencyType::Optional | DependencyType::Embedded => {}
            }
        }
        nodes.insert(
            project.id.clone(),
            Node {
                project,
                version,
                pinned: wanted.is_some(),
                explicit: job.explicit,
                depends,
                incompatible,
            },
        );
    }

    // 依存の参照（slug・version だけのもの）を project ID に直す
    let by_version: BTreeMap<String, String> = nodes
        .values()
        .map(|n| (n.version.id.clone(), n.project.id.clone()))
        .collect();
    let slugs: BTreeMap<String, String> = nodes
        .values()
        .map(|n| (n.project.slug.clone(), n.project.id.clone()))
        .collect();
    let mut unresolved_incompatible: BTreeSet<String> = BTreeSet::new();
    let to_id = |r: &DepRef| -> Option<String> {
        match (&r.project, &r.version) {
            (Some(p), _) => Some(slugs.get(p).cloned().unwrap_or_else(|| p.clone())),
            (None, Some(v)) => by_version.get(v).cloned(),
            _ => None,
        }
    };
    let mut depends: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut incompatible: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, n) in &nodes {
        depends.insert(id.clone(), n.depends.iter().filter_map(to_id).collect());
        let mut inc = Vec::new();
        for r in &n.incompatible {
            match to_id(r) {
                Some(p) => inc.push(p),
                None => {
                    if let Some(v) = &r.version {
                        unresolved_incompatible.insert(v.clone());
                    }
                }
            }
        }
        incompatible.insert(id.clone(), inc);
    }
    // version だけで指定された非互換は、その version の project を引く
    let mut inc_by_version: BTreeMap<String, String> = BTreeMap::new();
    for v in unresolved_incompatible {
        if let Ok(ver) = src.version(&v).await {
            inc_by_version.insert(v, ver.project_id);
        }
    }
    for (id, n) in &nodes {
        let list = incompatible.get_mut(id).expect("inserted");
        for r in &n.incompatible {
            if r.project.is_none()
                && let Some(p) = r.version.as_ref().and_then(|v| inc_by_version.get(v))
            {
                list.push(p.clone());
            }
        }
    }

    // 必須の項目からたどれるものは required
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
            && let Some(d) = depends.get(&id)
        {
            stack.extend(d.iter().cloned());
        }
    }

    let mut items = Vec::new();
    for (id, n) in &nodes {
        items.push(to_item(
            n,
            required.contains(id),
            &depends[id],
            &incompatible[id],
        )?);
    }
    items.extend(passthrough);
    items.sort_by(|a, b| a.item_id.cmp(&b.item_id));
    check_items(&items).map_err(ResolveError::Conflicts)?;
    Ok(items)
}

fn is_hex(h: &str, len: usize) -> bool {
    h.len() == len && h.bytes().all(|b| b.is_ascii_hexdigit())
}

fn to_item(
    n: &Node,
    required: bool,
    depends: &[String],
    incompatible: &[String],
) -> Result<Item, ResolveError> {
    let file = n.version.primary_file().expect("checked");
    let invalid = |reason: String| ResolveError::InvalidFile {
        project: n.project.id.clone(),
        reason,
    };
    let path = format!("mods/{}", file.filename);
    validate_item_path(ItemKind::Mod, &path).map_err(|e| invalid(e.to_string()))?;
    if !is_hex(&file.hashes.sha1, 40) || !is_hex(&file.hashes.sha512, 128) {
        return Err(invalid(format!(
            "missing or malformed hashes for {}",
            file.filename
        )));
    }
    let (requirement, reason, tags, comment, env_override) = match &n.explicit {
        Some(e) => (
            // 必須の項目から使われるなら、任意として追加されていても必須にする
            if required {
                Requirement::Required
            } else {
                e.requirement
            },
            InstallReason::Explicit,
            e.tags.clone(),
            e.comment.clone(),
            e.env_override,
        ),
        None => (
            if required {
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
    let ids = |v: &[String]| -> Vec<ItemId> {
        let mut out: Vec<ItemId> = v.iter().map(|p| ItemId::modrinth(p)).collect();
        out.sort();
        out.dedup();
        out
    };
    Ok(Item {
        item_id: ItemId::modrinth(&n.project.id),
        kind: ItemKind::Mod,
        path,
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
            depends_on: ids(depends),
            incompatible_with: ids(incompatible),
        }),
        file: None,
    })
}
