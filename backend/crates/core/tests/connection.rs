use es_core::ConnectionCode;

#[test]
fn https_with_base_path_roundtrips() {
    let c = ConnectionCode {
        base_url: "https://mc.example.com/endship".into(),
        gateway_id: "survival".into(),
        token: "es_x".into(),
    };
    let s = c.format();
    assert_eq!(
        s,
        "endship://mc.example.com/endship/survival?token=es_x&tls=1"
    );
    assert_eq!(ConnectionCode::parse(&s).unwrap(), c);
}

#[test]
fn http_with_port() {
    let c =
        ConnectionCode::parse("endship://100.64.0.1:25590/survival?token=es_abc-_&tls=0").unwrap();
    assert_eq!(c.base_url, "http://100.64.0.1:25590");
    assert_eq!(c.gateway_id, "survival");
    assert_eq!(c.token, "es_abc-_");
    assert_eq!(
        c.format(),
        "endship://100.64.0.1:25590/survival?token=es_abc-_&tls=0"
    );
}

#[test]
fn trailing_slash_and_whitespace_are_tolerated() {
    let c = ConnectionCode {
        base_url: "https://h/".into(),
        gateway_id: "g".into(),
        token: "es_t".into(),
    };
    assert_eq!(c.format(), "endship://h/g?token=es_t&tls=1");
    assert!(ConnectionCode::parse("  endship://h/g?token=es_t&tls=1\n").is_ok());
}

#[test]
fn rejects_bad_codes() {
    for s in [
        "http://h/g?token=es_t&tls=1",
        "endship://h/g?tls=1",
        "endship://h/g?token=es_t&tls=2",
        "endship://h/?token=es_t&tls=1",
        "endship:///g?token=es_t&tls=1",
        "endship://h/g?token=&tls=1",
    ] {
        assert!(ConnectionCode::parse(s).is_err(), "{s}");
    }
}
