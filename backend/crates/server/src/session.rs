//! 管理画面のログイン（gateway-admin-ui 4.3）: `gui` が出す一時トークンを cookie のセッションに交換する。
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use rand::RngCore;

pub const GUI_TOKEN_TTL: Duration = Duration::from_secs(300);
pub const COOKIE: &str = "es_admin";

#[derive(Default)]
pub struct Sessions {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// 一時トークン → 期限
    pending: HashMap<String, Instant>,
    live: HashSet<String>,
}

fn random() -> String {
    let mut b = [0u8; 32];
    rand::rng().fill_bytes(&mut b);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

impl Sessions {
    pub fn issue(&self, ttl: Duration) -> String {
        let t = random();
        let mut i = self.inner.lock().unwrap();
        let now = Instant::now();
        i.pending.retain(|_, exp| *exp > now);
        i.pending.insert(t.clone(), now + ttl);
        t
    }

    /// 1 回だけ使える。期限切れや 2 回目は None
    pub fn exchange(&self, token: &str) -> Option<String> {
        let mut i = self.inner.lock().unwrap();
        let exp = i.pending.remove(token)?;
        if exp <= Instant::now() {
            return None;
        }
        let s = random();
        i.live.insert(s.clone());
        Some(s)
    }

    pub fn valid(&self, session: &str) -> bool {
        self.inner.lock().unwrap().live.contains(session)
    }
}
