//! token の保存先（gateway-api-and-auth 4.4）。OS の資格情報ストア、使えなければ 0600 のファイル。
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::paths::DataDir;

pub const SERVICE: &str = "end-ship";
pub const ENV_TOKEN_STORE: &str = "END_SHIP_TOKEN_STORE";

#[derive(Debug, thiserror::Error)]
#[error("token store: {0}")]
pub struct SecretError(pub String);

pub trait TokenStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, key: &str, token: &str) -> Result<(), SecretError>;
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

pub struct KeyringStore;

impl KeyringStore {
    fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(SERVICE, key).map_err(|e| SecretError(e.to_string()))
    }
    /// 実際に書いて読めるかを確かめる
    pub fn available() -> bool {
        let probe = "end-ship-probe";
        let Ok(e) = Self::entry(probe) else {
            return false;
        };
        let ok = e.set_password("probe").is_ok() && e.get_password().is_ok();
        let _ = e.delete_credential();
        ok
    }
}

impl TokenStore for KeyringStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        match Self::entry(key)?.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
    fn set(&self, key: &str, token: &str) -> Result<(), SecretError> {
        Self::entry(key)?
            .set_password(token)
            .map_err(|e| SecretError(e.to_string()))
    }
    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
}

/// `tokens.json`（所有者のみ読める）
pub struct FileStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl FileStore {
    pub fn new(data: &DataDir) -> FileStore {
        FileStore {
            path: data.tokens(),
            lock: Mutex::new(()),
        }
    }
    fn read(&self) -> Result<BTreeMap<String, String>, SecretError> {
        match std::fs::read_to_string(&self.path) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| SecretError(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
    fn write(&self, m: &BTreeMap<String, String>) -> Result<(), SecretError> {
        let err = |e: std::io::Error| SecretError(e.to_string());
        let tmp = self.path.with_extension("json.tmp");
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(err)?;
        f.write_all(serde_json::to_string_pretty(m).unwrap().as_bytes())
            .map_err(err)?;
        drop(f);
        std::fs::rename(&tmp, &self.path).map_err(err)
    }
}

impl TokenStore for FileStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        let _g = self.lock.lock().unwrap();
        Ok(self.read()?.get(key).cloned())
    }
    fn set(&self, key: &str, token: &str) -> Result<(), SecretError> {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read()?;
        m.insert(key.into(), token.into());
        self.write(&m)
    }
    fn delete(&self, key: &str) -> Result<(), SecretError> {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read()?;
        if m.remove(key).is_some() {
            self.write(&m)?;
        }
        Ok(())
    }
}

/// 資格情報ストアが使えればそれを、使えなければファイルを使う。2 つめは「ファイルに保存している」かどうか。
pub fn open(data: &DataDir) -> (Box<dyn TokenStore>, bool) {
    let forced = std::env::var(ENV_TOKEN_STORE).is_ok_and(|v| v == "file");
    if !forced && KeyringStore::available() {
        (Box::new(KeyringStore), false)
    } else {
        (Box::new(FileStore::new(data)), true)
    }
}
