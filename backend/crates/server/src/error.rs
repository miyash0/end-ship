use es_resolver::ResolveError;

use crate::db::DbError;

/// API のエラー。`code` は snake_case、`message` は英語。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct Error {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Error {
        Error {
            status,
            code,
            message: message.into(),
        }
    }
    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Error {
        Error::new(400, code, message)
    }
    pub fn not_found(code: &'static str, message: impl Into<String>) -> Error {
        Error::new(404, code, message)
    }
    pub fn conflict(code: &'static str, message: impl Into<String>) -> Error {
        Error::new(409, code, message)
    }
    pub fn internal(message: impl Into<String>) -> Error {
        Error::new(500, "internal", message)
    }
    pub fn gateway_not_found(id: &str) -> Error {
        Error::not_found(
            "gateway_not_found",
            format!("gateway {id} is not registered"),
        )
    }
}

impl From<DbError> for Error {
    fn from(e: DbError) -> Self {
        Error::internal(e.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::internal(format!("io error: {e}"))
    }
}

impl From<ResolveError> for Error {
    fn from(e: ResolveError) -> Self {
        let code = match &e {
            ResolveError::ProjectNotFound { .. } => "project_not_found",
            ResolveError::NoCompatibleVersion { .. } => "no_compatible_version",
            ResolveError::VersionConflict { .. } => "version_conflict",
            ResolveError::InvalidFile { .. } => "invalid_file",
            ResolveError::Conflicts(_) => "conflicts",
            ResolveError::Source(_) => "source_unavailable",
        };
        let status = if matches!(e, ResolveError::Source(_)) {
            502
        } else {
            422
        };
        Error::new(status, code, e.to_string())
    }
}
