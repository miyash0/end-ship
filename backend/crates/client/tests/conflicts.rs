mod common;
use common::*;
use es_client::Client;
use es_client::diff::Side;
use es_client::launch::Resolution;
use es_client::paths::DataDir;
use es_client::prism::LaunchBackend;
use es_core::SyncPolicy;

struct NotRunning;
impl LaunchBackend for NotRunning {
    fn launch(&self, _: &str, _: Option<&str>) -> es_client::error::Result<()> {
        Ok(())
    }
    fn is_running(&self, _: &std::path::Path) -> bool {
        false
    }
}

async fn sync(c: &Client) {
    let p = c.find(None).await.unwrap();
    let prep = c.prepare(&p, &NotRunning).await.unwrap();
    c.apply(&prep, &|_| {}).await.unwrap();
}

#[tokio::test]
async fn conflicts_are_listed_and_resolved_hunk_by_hunk() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    g.set_manifest(
        1,
        vec![g.file_item(
            "m",
            "config/map.txt",
            b"a\nsize:0\nmid\nzoom:z\n",
            SyncPolicy::Once,
        )],
    );
    sync(&c).await;
    let inst = c.data().instance(&c.find(None).await.unwrap().instance_id);
    let file = inst.join("minecraft/config/map.txt");
    std::fs::write(&file, "a\nsize:0\nmid\nzoom:c\n").unwrap();
    g.set_manifest(
        2,
        vec![g.file_item(
            "m",
            "config/map.txt",
            b"a\nsize:2\nmid\nzoom:z\n",
            SyncPolicy::Once,
        )],
    );
    sync(&c).await;

    let cs = c.conflicts(&key).await.unwrap();
    assert_eq!(cs.len(), 1);
    assert_eq!(cs[0].path, "config/map.txt");
    assert!(!cs[0].binary);
    assert_eq!(cs[0].hunks.len(), 2);

    c.resolve(
        &key,
        &cs[0].item_id,
        Resolution::Hunks(vec![Side::Theirs, Side::Mine]),
    )
    .await
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "a\nsize:2\nmid\nzoom:c\n"
    );
    assert!(c.conflicts(&key).await.unwrap().is_empty());
    // 解決後は、サーバが変わらない限りそのまま
    sync(&c).await;
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "a\nsize:2\nmid\nzoom:c\n"
    );
}

#[tokio::test]
async fn binary_conflicts_are_resolved_as_a_whole() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    g.set_manifest(
        1,
        vec![g.file_item("p", "resourcepacks/p.zip", b"PK1", SyncPolicy::Once)],
    );
    sync(&c).await;
    let inst = c.data().instance(&c.find(None).await.unwrap().instance_id);
    std::fs::write(inst.join("minecraft/resourcepacks/p.zip"), b"PKmine").unwrap();
    g.set_manifest(
        2,
        vec![g.file_item("p", "resourcepacks/p.zip", b"PK2", SyncPolicy::Once)],
    );
    sync(&c).await;
    let cs = c.conflicts(&key).await.unwrap();
    assert!(cs[0].binary && cs[0].hunks.is_empty());
    c.resolve(&key, &cs[0].item_id, Resolution::All(Side::Theirs))
        .await
        .unwrap();
    assert_eq!(
        std::fs::read(inst.join("minecraft/resourcepacks/p.zip")).unwrap(),
        b"PK2"
    );
}
