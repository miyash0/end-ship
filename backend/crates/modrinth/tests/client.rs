use es_core::*;
use es_modrinth::{FakeModrinth, ModrinthClient, fake};

#[tokio::test]
async fn client_talks_to_fake_server() {
    let mut f = FakeModrinth::new();
    f.add_project(fake::project(
        "AAA",
        "sodium",
        EnvSupport::Required,
        EnvSupport::Unsupported,
    ));
    let v1 = fake::version("v1", "AAA", "0.6.0", &["fabric"], &["1.21.1"]);
    let v2 = fake::version("v2", "AAA", "0.6.0-neo", &["neoforge"], &["1.21.1"]);
    let jar1 = b"jar-one".to_vec();
    f.add_version(v1, jar1.clone());
    f.add_version(v2, b"jar-two".to_vec());
    f.add_raw_project("BBB", serde_json::json!({"id":"BBB","slug":"odd","title":"Odd","client_side":"unknown","server_side":"something"}));
    let h = f.start().await;
    let c = ModrinthClient::new(&h.base_url());

    let p = c.project("sodium").await.unwrap();
    assert_eq!(p.id, "AAA");
    assert_eq!(p.server_side, EnvSupport::Unsupported);

    let vs = c.versions("AAA", &["fabric"], "1.21.1").await.unwrap();
    assert_eq!(vs.len(), 1);
    assert_eq!(vs[0].id, "v1");
    let file = vs[0].primary_file().unwrap();
    assert_eq!(file.hashes, Hashes::of(&jar1));
    assert_eq!(file.size, jar1.len() as u64);
    let body = reqwest::get(&file.url)
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(body.as_ref(), jar1.as_slice());

    assert_eq!(c.version("v2").await.unwrap().loaders, vec!["neoforge"]);

    let sha = Hashes::of(&jar1).sha512;
    let found = c
        .versions_by_sha512(&[sha.clone(), "nope".into()])
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[&sha].id, "v1");

    assert!(matches!(
        c.project("missing").await,
        Err(SourceError::NotFound(_))
    ));
    assert!(matches!(
        c.version("missing").await,
        Err(SourceError::NotFound(_))
    ));

    let odd = c.project("BBB").await.unwrap();
    assert_eq!(odd.client_side, EnvSupport::Optional);
    assert_eq!(odd.server_side, EnvSupport::Optional);
}
