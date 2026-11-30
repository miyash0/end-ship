//! 管理用トークン（gateway-admin-ui 4.3）。データディレクトリに 0600 で保存する。
use std::io::{self, Write};

use base64::Engine;
use rand::RngCore;

use crate::paths::DataDir;

pub fn load_or_create(data: &DataDir) -> io::Result<String> {
    let path = data.admin_token();
    if let Ok(s) = std::fs::read_to_string(&path) {
        let s = s.trim().to_string();
        if !s.is_empty() {
            // 他のユーザが読める状態なら所有者のみに直す
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if std::fs::metadata(&path)?.permissions().mode() & 0o077 != 0 {
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
                }
            }
            return Ok(s);
        }
    }
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&path)?;
    f.write_all(token.as_bytes())?;
    Ok(token)
}

/// 既にあるトークンを読むだけ（CLI 用）。
pub fn read(data: &DataDir) -> io::Result<String> {
    Ok(std::fs::read_to_string(data.admin_token())?
        .trim()
        .to_string())
}
