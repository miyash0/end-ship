#[test]
fn info_serializes_as_snake_case() {
    let v = es_api::InfoResponse {
        gateway_version: "0.1.0".into(),
        api_version: 1,
        min_client_version: "0.1.0".into(),
    };
    assert_eq!(
        serde_json::to_value(&v).unwrap(),
        serde_json::json!({"gateway_version":"0.1.0","api_version":1,"min_client_version":"0.1.0"})
    );
}
