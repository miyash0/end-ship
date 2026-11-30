//! 接続コード: `endship://<host>[:<port>][/<base path>]/<gateway_id>?token=<token>&tls=<0|1>`

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionCode {
    /// `http(s)://host[:port][/path]`（末尾 `/` なし）
    pub base_url: String,
    pub gateway_id: String,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid connection code: {0}")]
pub struct ConnectionError(pub &'static str);

const SCHEME: &str = "endship://";

impl ConnectionCode {
    pub fn format(&self) -> String {
        let (tls, rest) = match self.base_url.strip_prefix("https://") {
            Some(r) => ("1", r),
            None => (
                "0",
                self.base_url
                    .strip_prefix("http://")
                    .unwrap_or(&self.base_url),
            ),
        };
        let rest = rest.trim_end_matches('/');
        format!(
            "{SCHEME}{rest}/{}?token={}&tls={tls}",
            self.gateway_id, self.token
        )
    }

    pub fn parse(s: &str) -> Result<ConnectionCode, ConnectionError> {
        let s = s.trim();
        let rest = s
            .strip_prefix(SCHEME)
            .ok_or(ConnectionError("must start with endship://"))?;
        let (path, query) = rest
            .split_once('?')
            .ok_or(ConnectionError("missing token"))?;
        let (base, gateway_id) = path
            .rsplit_once('/')
            .ok_or(ConnectionError("missing gateway id"))?;
        if base.is_empty() || base.starts_with('/') {
            return Err(ConnectionError("missing host"));
        }
        if gateway_id.is_empty() {
            return Err(ConnectionError("missing gateway id"));
        }
        let mut token = None;
        let mut tls = None;
        for kv in query.split('&') {
            match kv.split_once('=') {
                Some(("token", v)) if !v.is_empty() => token = Some(v.to_string()),
                Some(("tls", "1")) => tls = Some(true),
                Some(("tls", "0")) => tls = Some(false),
                Some(("tls", _)) => return Err(ConnectionError("tls must be 0 or 1")),
                _ => {}
            }
        }
        let token = token.ok_or(ConnectionError("missing token"))?;
        let scheme = if tls.unwrap_or(false) {
            "https"
        } else {
            "http"
        };
        Ok(ConnectionCode {
            base_url: format!("{scheme}://{base}"),
            gateway_id: gateway_id.to_string(),
            token,
        })
    }
}
