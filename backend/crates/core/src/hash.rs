use serde::{Deserialize, Serialize};
use sha1::Digest;

/// 小文字 hex のハッシュ。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Hashes {
    pub sha1: String,
    pub sha512: String,
}

impl Hashes {
    pub fn of(bytes: &[u8]) -> Self {
        Hashes {
            sha1: hex::encode(sha1::Sha1::digest(bytes)),
            sha512: hex::encode(sha2::Sha512::digest(bytes)),
        }
    }
}

/// ストリームで受け取りながらハッシュを計算する。
#[derive(Default)]
pub struct Hasher {
    sha1: sha1::Sha1,
    sha512: sha2::Sha512,
    size: u64,
}

impl Hasher {
    pub fn update(&mut self, chunk: &[u8]) {
        self.sha1.update(chunk);
        self.sha512.update(chunk);
        self.size += chunk.len() as u64;
    }
    pub fn finish(self) -> (Hashes, u64) {
        (
            Hashes {
                sha1: hex::encode(self.sha1.finalize()),
                sha512: hex::encode(self.sha512.finalize()),
            },
            self.size,
        )
    }
}
