//! Gateway の token（gateway-api-and-auth 4.2）
use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub fn generate() -> String {
    let mut b = [0u8; 32];
    rand::rng().fill_bytes(&mut b);
    format!(
        "es_{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
    )
}

/// SHA-256 の hex。保存するのはこれだけ。
pub fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// 一致したハッシュの位置。すべてのハッシュと定数時間で比べる。
pub fn verify(token: &str, hashes: &[String]) -> Option<usize> {
    let h = hash(token);
    let mut found = None;
    for (i, cand) in hashes.iter().enumerate() {
        if bool::from(h.as_bytes().ct_eq(cand.as_bytes())) {
            found = Some(i);
        }
    }
    found
}

/// `^[a-z0-9][a-z0-9-]{0,31}$`
pub fn valid_gateway_id(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
