use es_core::*;
use es_modrinth::{FakeModrinth, ModrinthClient, fake};
use es_resolver::{Entry, ResolveError, ResolveRequest, resolve};

fn target(loader: Loader) -> Target {
    Target {
        mc_version: "1.21.1".into(),
        loader,
        loader_version: "x".into(),
    }
}

fn entry(project: &str, requirement: Requirement) -> Entry {
    Entry::Modrinth {
        project: project.into(),
        pinned_version: None,
        requirement,
        tags: vec!["t".into()],
        comment: Some("c".into()),
        env_override: None,
    }
}

fn proj(f: &mut FakeModrinth, id: &str) {
    f.add_project(fake::project(
        id,
        &format!("{id}-slug"),
        EnvSupport::Required,
        EnvSupport::Required,
    ));
}

fn ver(id: &str, p: &str, deps: Vec<Dependency>) -> Version {
    let mut v = fake::version(id, p, id, &["fabric"], &["1.21.1"]);
    v.dependencies = deps;
    v
}

fn dep(project: Option<&str>, version: Option<&str>, t: DependencyType) -> Dependency {
    Dependency {
        project_id: project.map(Into::into),
        version_id: version.map(Into::into),
        dependency_type: t,
    }
}

async fn run(
    f: FakeModrinth,
    t: Target,
    entries: Vec<Entry>,
) -> (Result<Vec<Item>, ResolveError>, es_modrinth::FakeHandle) {
    let h = f.start().await;
    let c = ModrinthClient::new(&h.base_url());
    let r = resolve(
        &c,
        &ResolveRequest {
            target: t,
            entries,
            locked: Default::default(),
        },
    )
    .await;
    (r, h)
}

fn find<'a>(items: &'a [Item], id: &str) -> &'a Item {
    items
        .iter()
        .find(|i| i.item_id == ItemId::modrinth(id))
        .unwrap_or_else(|| panic!("{id} missing"))
}

#[tokio::test]
async fn resolves_transitive_dependencies() {
    let mut f = FakeModrinth::new();
    for p in ["A", "B", "C"] {
        proj(&mut f, p);
    }
    f.add_version(
        ver(
            "a1",
            "A",
            vec![
                dep(Some("B"), None, DependencyType::Required),
                dep(Some("Z"), None, DependencyType::Optional),
            ],
        ),
        b"a".to_vec(),
    );
    f.add_version(
        ver(
            "b1",
            "B",
            vec![dep(None, Some("c1"), DependencyType::Required)],
        ),
        b"b".to_vec(),
    );
    f.add_version(ver("c1", "C", vec![]), b"c".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![entry("A-slug", Requirement::Required)],
    )
    .await;
    let items = r.unwrap();
    assert_eq!(items.len(), 3);
    let a = find(&items, "A");
    assert_eq!(a.reason, InstallReason::Explicit);
    assert_eq!(a.tags, vec!["t"]);
    assert_eq!(a.comment.as_deref(), Some("c"));
    assert_eq!(a.path, "mods/A-a1.jar");
    assert_eq!(
        a.mod_info.as_ref().unwrap().depends_on,
        vec![ItemId::modrinth("B")]
    );
    let b = find(&items, "B");
    assert_eq!(b.reason, InstallReason::Dependency);
    assert!(b.tags.is_empty() && b.comment.is_none());
    assert_eq!(
        b.mod_info.as_ref().unwrap().depends_on,
        vec![ItemId::modrinth("C")]
    );
    assert_eq!(
        find(&items, "C")
            .mod_info
            .as_ref()
            .unwrap()
            .version
            .modrinth_version_id
            .as_deref(),
        Some("c1")
    );
}

#[tokio::test]
async fn quilt_uses_fabric_versions() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    f.add_version(ver("a1", "A", vec![]), b"a".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Quilt),
        vec![entry("A", Requirement::Required)],
    )
    .await;
    assert_eq!(r.unwrap().len(), 1);
}

#[tokio::test]
async fn prefers_release_then_newest() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    let mut old_rel = ver("a-rel", "A", vec![]);
    old_rel.date_published = "2025-01-01T00:00:00Z".into();
    let mut new_beta = ver("a-beta", "A", vec![]);
    new_beta.version_type = VersionType::Beta;
    new_beta.date_published = "2026-06-01T00:00:00Z".into();
    f.add_version(old_rel, b"1".to_vec());
    f.add_version(new_beta, b"2".to_vec());
    let mut b_old = ver("b-old", "B", vec![]);
    b_old.version_type = VersionType::Beta;
    b_old.date_published = "2025-01-01T00:00:00Z".into();
    let mut b_new = ver("b-new", "B", vec![]);
    b_new.version_type = VersionType::Beta;
    b_new.date_published = "2026-01-01T00:00:00Z".into();
    f.add_version(b_old, b"3".to_vec());
    f.add_version(b_new, b"4".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![
            entry("A", Requirement::Required),
            entry("B", Requirement::Required),
        ],
    )
    .await;
    let items = r.unwrap();
    let vid = |id| {
        find(&items, id)
            .mod_info
            .as_ref()
            .unwrap()
            .version
            .modrinth_version_id
            .clone()
            .unwrap()
    };
    assert_eq!(vid("A"), "a-rel");
    assert_eq!(vid("B"), "b-new");
}

#[tokio::test]
async fn dependency_requirement_follows_dependents() {
    let mut f = FakeModrinth::new();
    for p in ["A", "X", "Y", "Z"] {
        proj(&mut f, p);
    }
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("Y"), None, DependencyType::Required)],
        ),
        b"a".to_vec(),
    );
    f.add_version(
        ver(
            "x1",
            "X",
            vec![
                dep(Some("Y"), None, DependencyType::Required),
                dep(Some("Z"), None, DependencyType::Required),
            ],
        ),
        b"x".to_vec(),
    );
    f.add_version(ver("y1", "Y", vec![]), b"y".to_vec());
    f.add_version(ver("z1", "Z", vec![]), b"z".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![
            entry("X", Requirement::Optional),
            entry("A", Requirement::Required),
        ],
    )
    .await;
    let items = r.unwrap();
    assert_eq!(find(&items, "Y").requirement, Requirement::Required);
    assert_eq!(find(&items, "Z").requirement, Requirement::Optional);
    assert_eq!(find(&items, "X").requirement, Requirement::Optional);
}

#[tokio::test]
async fn cycles_terminate() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("B"), None, DependencyType::Required)],
        ),
        b"a".to_vec(),
    );
    f.add_version(
        ver(
            "b1",
            "B",
            vec![dep(Some("A"), None, DependencyType::Required)],
        ),
        b"b".to_vec(),
    );
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![entry("A", Requirement::Required)],
    )
    .await;
    assert_eq!(r.unwrap().len(), 2);
}

#[tokio::test]
async fn missing_dependency_version_is_an_error() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("B"), None, DependencyType::Required)],
        ),
        b"a".to_vec(),
    );
    f.add_version(
        fake::version("b1", "B", "1", &["forge"], &["1.21.1"]),
        b"b".to_vec(),
    );
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![entry("A", Requirement::Required)],
    )
    .await;
    match r {
        Err(ResolveError::NoCompatibleVersion {
            project,
            required_by,
        }) => {
            assert_eq!(project, "B");
            assert_eq!(required_by, Some(ItemId::modrinth("A")));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn incompatible_pair_is_a_conflict() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("B"), None, DependencyType::Incompatible)],
        ),
        b"a".to_vec(),
    );
    f.add_version(ver("b1", "B", vec![]), b"b".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![
            entry("A", Requirement::Required),
            entry("B", Requirement::Required),
        ],
    )
    .await;
    assert!(
        matches!(r, Err(ResolveError::Conflicts(c)) if c == vec![Conflict::Incompatible { item: ItemId::modrinth("A"), with: ItemId::modrinth("B") }])
    );
}

#[tokio::test]
async fn pinned_version_is_used_and_custom_items_pass_through() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    let mut old = ver("a-old", "A", vec![]);
    old.date_published = "2020-01-01T00:00:00Z".into();
    f.add_version(old, b"1".to_vec());
    f.add_version(ver("a-new", "A", vec![]), b"2".to_vec());
    let custom = Item {
        item_id: ItemId::custom("e1"),
        kind: ItemKind::Mod,
        path: "mods/custom.jar".into(),
        download: Download::GatewayFile("ff".into()),
        hashes: Hashes::of(b"c"),
        size: 1,
        requirement: Requirement::Required,
        reason: InstallReason::Explicit,
        title: "Custom".into(),
        tags: vec![],
        comment: None,
        mod_info: None,
        file: None,
    };
    let e = Entry::Modrinth {
        project: "A".into(),
        pinned_version: Some("a-old".into()),
        requirement: Requirement::Required,
        tags: vec![],
        comment: None,
        env_override: None,
    };
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![e, Entry::Item(Box::new(custom.clone()))],
    )
    .await;
    let items = r.unwrap();
    assert_eq!(
        find(&items, "A")
            .mod_info
            .as_ref()
            .unwrap()
            .version
            .modrinth_version_id
            .as_deref(),
        Some("a-old")
    );
    assert!(items.contains(&custom));
}

#[tokio::test]
async fn explicit_optional_needed_by_required_becomes_required() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("B"), None, DependencyType::Required)],
        ),
        b"a".to_vec(),
    );
    f.add_version(ver("b1", "B", vec![]), b"b".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![
            entry("A", Requirement::Required),
            entry("B", Requirement::Optional),
        ],
    )
    .await;
    let items = r.unwrap();
    assert_eq!(find(&items, "B").requirement, Requirement::Required);
    assert_eq!(find(&items, "B").reason, InstallReason::Explicit);
}

#[tokio::test]
async fn pinned_dependency_overrides_unpinned_choice() {
    let mut f = FakeModrinth::new();
    for p in ["API", "M"] {
        proj(&mut f, p);
    }
    let mut old = ver("api-old", "API", vec![]);
    old.date_published = "2020-01-01T00:00:00Z".into();
    f.add_version(old, b"o".to_vec());
    f.add_version(ver("api-new", "API", vec![]), b"n".to_vec());
    f.add_version(
        ver(
            "m1",
            "M",
            vec![dep(Some("API"), Some("api-old"), DependencyType::Required)],
        ),
        b"m".to_vec(),
    );
    // API（固定なし）を先に処理させる
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![
            entry("API", Requirement::Required),
            entry("M", Requirement::Required),
        ],
    )
    .await;
    let items = r.unwrap();
    assert_eq!(
        find(&items, "API")
            .mod_info
            .as_ref()
            .unwrap()
            .version
            .modrinth_version_id
            .as_deref(),
        Some("api-old")
    );
}

#[tokio::test]
async fn pinned_dependency_for_wrong_loader_is_rejected() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("B"), Some("b-forge"), DependencyType::Required)],
        ),
        b"a".to_vec(),
    );
    f.add_version(
        fake::version("b-forge", "B", "1", &["forge"], &["1.21.1"]),
        b"b".to_vec(),
    );
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![entry("A", Requirement::Required)],
    )
    .await;
    assert!(
        matches!(r, Err(ResolveError::NoCompatibleVersion { .. })),
        "{r:?}"
    );
}

#[tokio::test]
async fn unsafe_filename_from_source_is_rejected() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    let mut v = ver("a1", "A", vec![]);
    v.files = vec![VersionFile {
        url: String::new(),
        filename: "../evil.jar".into(),
        primary: true,
        size: 0,
        hashes: Hashes::of(b""),
    }];
    f.add_version(v, b"a".to_vec());
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![entry("A", Requirement::Required)],
    )
    .await;
    assert!(matches!(r, Err(ResolveError::InvalidFile { .. })), "{r:?}");
}

#[tokio::test]
async fn unknown_explicit_project_is_project_not_found() {
    let f = FakeModrinth::new();
    let (r, _h) = run(
        f,
        target(Loader::Fabric),
        vec![entry("typo", Requirement::Required)],
    )
    .await;
    assert!(
        matches!(r, Err(ResolveError::ProjectNotFound { ref project }) if project == "typo"),
        "{r:?}"
    );
}

#[tokio::test]
async fn locked_versions_are_kept_when_compatible() {
    let mut f = FakeModrinth::new();
    proj(&mut f, "A");
    proj(&mut f, "B");
    let mut old_b = ver("b-old", "B", vec![]);
    old_b.date_published = "2020-01-01T00:00:00Z".into();
    f.add_version(old_b, b"bo".to_vec());
    f.add_version(ver("b-new", "B", vec![]), b"bn".to_vec());
    f.add_version(
        ver(
            "a1",
            "A",
            vec![dep(Some("B"), None, DependencyType::Required)],
        ),
        b"a".to_vec(),
    );
    let mut forge_only = fake::version("a-forge", "A", "x", &["forge"], &["1.21.1"]);
    forge_only.date_published = "2019-01-01T00:00:00Z".into();
    f.add_version(forge_only, b"af".to_vec());
    let h = f.start().await;
    let c = ModrinthClient::new(&h.base_url());
    let mut locked = std::collections::BTreeMap::new();
    locked.insert("B".to_string(), "b-old".to_string());
    // 互換性の無い固定は無視して選び直す
    locked.insert("A".to_string(), "a-forge".to_string());
    let req = ResolveRequest {
        target: target(Loader::Fabric),
        entries: vec![entry("A", Requirement::Required)],
        locked,
    };
    let items = resolve(&c, &req).await.unwrap();
    let vid = |id| {
        find(&items, id)
            .mod_info
            .as_ref()
            .unwrap()
            .version
            .modrinth_version_id
            .clone()
            .unwrap()
    };
    assert_eq!(vid("B"), "b-old");
    assert_eq!(vid("A"), "a1");
}
