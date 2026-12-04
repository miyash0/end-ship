use std::io::ErrorKind;
use std::path::PathBuf;

use es_api::admin::JvmArgsResponse;
use es_core::jvm_args::{self, MAX_LEN};

use crate::error::{Error, Result};

pub fn path(server_dir: &str) -> PathBuf {
    PathBuf::from(server_dir)
        .join("end-gateway")
        .join("jvm-args.txt")
}

pub async fn read(server_dir: &str) -> JvmArgsResponse {
    let raw = match tokio::fs::read(path(server_dir)).await {
        Ok(b) => String::from_utf8(b).map_err(|_| "the file is not valid UTF-8".to_string()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("cannot read jvm-args.txt: {e}")),
    };
    let raw = match raw {
        Ok(r) => r,
        Err(warning) => {
            return JvmArgsResponse {
                raw: String::new(),
                effective: None,
                warning: Some(warning),
            };
        }
    };
    let effective = jvm_args::from_file(&raw);
    if effective
        .as_ref()
        .is_some_and(|e| e.chars().count() > MAX_LEN)
    {
        return JvmArgsResponse {
            raw,
            effective: None,
            warning: Some(format!(
                "jvm-args.txt is longer than {MAX_LEN} characters, so it is ignored"
            )),
        };
    }
    JvmArgsResponse {
        raw,
        effective,
        warning: None,
    }
}

pub async fn write(server_dir: &str, raw: &str) -> Result<()> {
    if jvm_args::from_file(raw).is_some_and(|e| e.chars().count() > MAX_LEN) {
        return Err(Error::bad_request(
            "invalid_jvm_args",
            format!("the Java arguments must be at most {MAX_LEN} characters"),
        ));
    }
    let p = path(server_dir);
    if let Some(dir) = p.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    tokio::fs::write(&p, raw).await?;
    Ok(())
}
