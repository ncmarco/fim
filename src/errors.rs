use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum FimError {
    #[error("I/O Error on path {path:?}: {source}")]
    IoError {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Hashing error for path {path:?}: {msg}")]
    HashingError {
        path: PathBuf,
        msg: String,
    },

    #[error("Configuration error: {0}")]
    ConfigError(String),
    
    #[error("Malformed snapshot data: {0}")]
    MalformedSnapshot(String),

    #[error("Unsupported schema version: found {found}, expected {expected}")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },
}
