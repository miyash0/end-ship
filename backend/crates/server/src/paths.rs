use std::io;
use std::path::{Path, PathBuf};

pub const ENV_DATA_DIR: &str = "END_SHIP_GATEWAY_DATA_DIR";

/// Gateway のデータディレクトリ（data-model 10.3）。
#[derive(Debug, Clone)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
    /// `--data-dir` ＞ 環境変数 ＞ OS の既定値。相対パスは絶対パスに直す。
    pub fn resolve(flag: Option<PathBuf>) -> DataDir {
        let root = flag
            .or_else(|| {
                std::env::var_os(ENV_DATA_DIR)
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
            })
            .unwrap_or_else(|| {
                directories::BaseDirs::new()
                    .map(|b| b.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("end-ship-gateway")
            });
        let root = std::path::absolute(&root).unwrap_or(root);
        DataDir { root }
    }

    pub fn at(root: &Path) -> DataDir {
        DataDir {
            root: root.to_path_buf(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn config(&self) -> PathBuf {
        self.root.join("config.toml")
    }
    pub fn db(&self) -> PathBuf {
        self.root.join("gateway.db")
    }
    pub fn admin_token(&self) -> PathBuf {
        self.root.join("admin.token")
    }
    pub fn files(&self) -> PathBuf {
        self.root.join("files")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    /// `files/<先頭 2 文字>/<sha512>`
    pub fn stored_file(&self, sha512: &str) -> PathBuf {
        self.files()
            .join(&sha512[..2.min(sha512.len())])
            .join(sha512)
    }
    /// ダウンロードした jar のキャッシュ: `cache/jars/<sha512>`
    pub fn cached_jar(&self, sha512: &str) -> PathBuf {
        self.cache().join("jars").join(sha512)
    }

    pub fn ensure(&self) -> io::Result<()> {
        for d in [
            self.root.clone(),
            self.files(),
            self.cache(),
            self.cache().join("jars"),
            self.logs(),
        ] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}
