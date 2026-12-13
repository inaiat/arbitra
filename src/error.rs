use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ArbitraError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("failed to parse trait at {path}: {message}")]
    TraitParse { path: PathBuf, message: String },

    #[error(
        "invalid trait name '{0}': must be kebab-case without a 'trait-' prefix (max 80 chars)"
    )]
    InvalidTraitName(String),

    #[error("trait not found: {0}")]
    TraitNotFound(String),

    #[error("trait already exists or collides with a reserved name: {0}")]
    TraitAlreadyExists(String),

    #[error("trait store changed concurrently: {0}")]
    StoreConflict(String),

    #[error(
        "source chunk and trait '{trait_name}' exceed request budget ({bytes} bytes > {max_bytes} bytes); split the file or shorten the trait"
    )]
    AssessmentTooLarge {
        trait_name: String,
        bytes: usize,
        max_bytes: usize,
    },

    #[error("endpoint host '{host}' is blocked by allowed_hosts policy ({allowed:?})")]
    SecurityBlockedHost { host: String, allowed: Vec<String> },

    #[error("check incomplete for {path}: {source}")]
    CheckIncomplete {
        path: PathBuf,
        source: Box<ArbitraError>,
    },

    #[error("model error: {0}")]
    Model(String),

    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("glob pattern error: {0}")]
    Glob(#[from] globset::Error),
}

pub type Result<T> = std::result::Result<T, ArbitraError>;
