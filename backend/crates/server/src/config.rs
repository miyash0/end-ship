use std::net::SocketAddr;

use serde::{Deserialize, Serialize};

use es_core::Locale;

use crate::paths::DataDir;

pub const DEFAULT_LISTEN: &str = "127.0.0.1:25590";
pub const DEFAULT_ADMIN_LISTEN: &str = "127.0.0.1:25591";

/// `config.toml`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// 公開 API（End Ship 向け）の待ち受け
    pub listen: SocketAddr,
    /// 管理 API と管理画面の待ち受け
    pub admin_listen: SocketAddr,
    /// 外部から見た公開 URL（リバースプロキシのサブパスを含められる）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    /// CLI と管理画面の言語
    #[serde(default)]
    pub locale: Locale,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            listen: DEFAULT_LISTEN.parse().unwrap(),
            admin_listen: DEFAULT_ADMIN_LISTEN.parse().unwrap(),
            public_url: None,
            locale: Locale::Auto,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read or write config: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid config.toml: {0}")]
    Parse(String),
    #[error("unknown config key: {0} (listen, admin_listen, public_url, locale)")]
    UnknownKey(String),
    #[error("invalid value for {key}: {reason}")]
    InvalidValue { key: String, reason: String },
}

impl Config {
    /// 無ければ既定値で作る。
    pub fn load(data: &DataDir) -> Result<Config, ConfigError> {
        let path = data.config();
        if !path.exists() {
            let c = Config::default();
            c.save(data)?;
            return Ok(c);
        }
        let s = std::fs::read_to_string(&path)?;
        toml::from_str(&s).map_err(|e| ConfigError::Parse(e.to_string()))
    }

    /// 設定ファイルを作らずに言語の設定だけを読む（CLI の引数を解釈する前に言語を決めるため）。
    /// 読めないときは Auto
    pub fn read_locale(data: &DataDir) -> Locale {
        #[derive(Deserialize)]
        struct Partial {
            #[serde(default)]
            locale: Locale,
        }
        std::fs::read_to_string(data.config())
            .ok()
            .and_then(|s| toml::from_str::<Partial>(&s).ok())
            .map(|p| p.locale)
            .unwrap_or_default()
    }

    pub fn save(&self, data: &DataDir) -> Result<(), ConfigError> {
        let s = toml::to_string_pretty(self).map_err(|e| ConfigError::Parse(e.to_string()))?;
        let tmp = data.config().with_extension("toml.tmp");
        std::fs::write(&tmp, s)?;
        std::fs::rename(tmp, data.config())?;
        Ok(())
    }

    /// 公開 URL が未設定で、待ち受けアドレスが外から使えない（ループバック・全アドレス）ため、
    /// 接続コードに使えないアドレスが入るか
    pub fn needs_public_url(&self, listen: std::net::SocketAddr) -> bool {
        self.public_url.is_none() && (listen.ip().is_loopback() || listen.ip().is_unspecified())
    }

    /// 接続コードとマニフェストの URL に使う。末尾の `/` は付けない。
    pub fn public_base_url(&self) -> String {
        match &self.public_url {
            Some(u) => u.trim_end_matches('/').to_string(),
            None => format!("http://{}", self.listen),
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        let invalid = |reason: String| ConfigError::InvalidValue {
            key: key.into(),
            reason,
        };
        match key {
            "listen" => {
                self.listen = value
                    .parse()
                    .map_err(|e: std::net::AddrParseError| invalid(e.to_string()))?
            }
            "admin_listen" => {
                self.admin_listen = value
                    .parse()
                    .map_err(|e: std::net::AddrParseError| invalid(e.to_string()))?
            }
            "public_url" => {
                if value.is_empty() {
                    self.public_url = None;
                } else if value.starts_with("http://") || value.starts_with("https://") {
                    self.public_url = Some(value.trim_end_matches('/').to_string());
                } else {
                    return Err(invalid("must start with http:// or https://".into()));
                }
            }
            "locale" => {
                self.locale = value
                    .parse()
                    .map_err(|e: es_core::UnknownLocale| invalid(e.to_string()))?
            }
            _ => return Err(ConfigError::UnknownKey(key.into())),
        }
        Ok(())
    }
}
