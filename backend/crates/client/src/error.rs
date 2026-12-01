use crate::gateway::GatewayError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Gateway(#[from] GatewayError),
    #[error("invalid connection code: {0}")]
    InvalidCode(String),
    #[error("invalid address: {0}")]
    InvalidUrl(String),
    #[error("the gateway at this address is {got}, not {expected}")]
    GatewayIdMismatch { expected: String, got: String },
    #[error("this gateway is already added")]
    AlreadyAdded,
    #[error("no gateway matches {0}")]
    ProfileNotFound(String),
    #[error("several gateways match {0}; use the gateway id")]
    Ambiguous(String),
    #[error("no gateway has been added yet")]
    NoProfiles,
    #[error("the token for this gateway is missing; set it again")]
    NoToken,
    #[error("the game is running for this gateway")]
    GameRunning,
    #[error("this gateway has never been synced")]
    NeverSynced,
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),
    #[error("Prism Launcher: {0}")]
    Prism(String),
    #[error("io error: {0}")]
    Io(String),
    #[error("{0}")]
    Db(#[from] crate::db::DbError),
    #[error("{0}")]
    Secret(#[from] crate::secrets::SecretError),
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
