//! jar のダウンロードとキャッシュ（`cache/jars/<sha512>`）。
use std::path::PathBuf;

use es_core::{Hasher, Hashes};
use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::error::{Error, Result};
use crate::paths::DataDir;

/// キャッシュに無ければ取得し、ハッシュを確かめてから置く。キャッシュのパスを返す。
pub async fn fetch_jar(
    http: &reqwest::Client,
    data: &DataDir,
    url: &str,
    hashes: &Hashes,
) -> Result<PathBuf> {
    let dest = data.cached_jar(&hashes.sha512);
    if dest.exists() {
        return Ok(dest);
    }
    let fail = |m: String| Error::new(502, "download_failed", m);
    let resp = http
        .get(url)
        .send()
        .await
        .map_err(|e| fail(format!("{url}: {e}")))?;
    if !resp.status().is_success() {
        return Err(fail(format!("{url}: HTTP {}", resp.status())));
    }
    let tmp = dest.with_extension(format!("tmp-{}", ulid::Ulid::new()));
    let mut f = tokio::fs::File::create(&tmp).await?;
    let mut h = Hasher::default();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| fail(format!("{url}: {e}")))?;
        h.update(&chunk);
        f.write_all(&chunk).await?;
    }
    f.flush().await?;
    drop(f);
    let (got, _) = h.finish();
    if got.sha512 != hashes.sha512 || (!hashes.sha1.is_empty() && got.sha1 != hashes.sha1) {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(fail(format!("{url}: hash mismatch")));
    }
    tokio::fs::rename(&tmp, &dest).await?;
    Ok(dest)
}

pub fn sha512_of_file(path: &std::path::Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Hasher::default();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finish().0.sha512)
}
