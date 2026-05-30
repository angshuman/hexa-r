use thiserror::Error;

#[derive(Error, Debug)]
pub enum HexaError {
    #[error("store error: {0}")]
    Store(String),

    #[error("invalid json: {0}")]
    InvalidJson(#[from] serde_json::Error),

    #[error("sled error: {0}")]
    Sled(#[from] sled::Error),

    #[error("object must have an id")]
    MustHaveId,

    #[error("invalid input")]
    InvalidInput,

    #[error("unknown comparator: {0}")]
    UnknownComparator(String),

    #[error("path cannot be empty")]
    PathEmpty,

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("not found: {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, HexaError>;
