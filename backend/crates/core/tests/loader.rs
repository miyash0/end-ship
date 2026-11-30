use es_core::{Loader, query_loaders};

#[test]
fn query_loader_table() {
    assert_eq!(query_loaders(Loader::Fabric, "1.21.1"), vec!["fabric"]);
    assert_eq!(
        query_loaders(Loader::Quilt, "1.21.1"),
        vec!["quilt", "fabric"]
    );
    assert_eq!(query_loaders(Loader::Forge, "1.20.1"), vec!["forge"]);
    assert_eq!(query_loaders(Loader::NeoForge, "1.21.1"), vec!["neoforge"]);
    assert_eq!(
        query_loaders(Loader::NeoForge, "1.20.1"),
        vec!["neoforge", "forge"]
    );
}
