//! Error types for `ecu-core`.

use std::path::PathBuf;

/// Result alias using [`CoreError`].
pub type Result<T, E = CoreError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("config file {path} is not valid TOML: {message}")]
    ConfigParse { path: PathBuf, message: String },

    #[error("unknown setting `{0}` (run `ecu settings show` to list settings)")]
    UnknownSetting(String),

    #[error("invalid value `{value}` for `{key}` — expected {expected}")]
    InvalidValue {
        key: String,
        value: String,
        expected: String,
    },

    #[error("running in ephemeral mode: no portable home, so nothing can be saved")]
    Ephemeral,
}

impl CoreError {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
