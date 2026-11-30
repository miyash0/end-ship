use std::io;
use std::path::{Path, PathBuf};

pub const ENV_DATA_DIR: &str = "END_SHIP_DATA_DIR";

/// End Ship のデータディレクトリ（data-model 10.2）
#[derive(Debug, Clone)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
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
                    .join("end-ship")
            });
        let root = std::path::absolute(&root).unwrap_or(root);
        DataDir { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn db(&self) -> PathBuf {
        self.root.join("end-ship.db")
    }
    pub fn tokens(&self) -> PathBuf {
        self.root.join("tokens.json")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn prism(&self) -> PathBuf {
        self.root.join("prism")
    }
    pub fn instances(&self) -> PathBuf {
        self.prism().join("instances")
    }
    pub fn instance(&self, id: &str) -> PathBuf {
        self.instances().join(id)
    }

    pub fn ensure(&self) -> io::Result<()> {
        for d in [
            self.root.clone(),
            self.cache(),
            self.logs(),
            self.instances(),
        ] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}
