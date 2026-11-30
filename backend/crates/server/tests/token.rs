use es_server::token;

#[test]
fn tokens_are_random_and_prefixed() {
    let a = token::generate();
    let b = token::generate();
    assert!(a.starts_with("es_") && a.len() >= 46, "{a}");
    assert_ne!(a, b);
}

#[test]
fn verify_matches_only_the_right_hash() {
    let a = token::generate();
    let b = token::generate();
    let hashes = vec![token::hash(&b), token::hash(&a)];
    assert_eq!(token::verify(&a, &hashes), Some(1));
    assert_eq!(token::verify("es_wrong", &hashes), None);
    assert_eq!(token::hash(&a).len(), 64);
}

#[test]
fn gateway_ids() {
    for ok in ["survival", "a", "mc-1", "0abc"] {
        assert!(token::valid_gateway_id(ok), "{ok}");
    }
    for bad in ["", "-a", "Survival", "a_b", "a/b", &"x".repeat(33)] {
        assert!(!token::valid_gateway_id(bad), "{bad}");
    }
}
