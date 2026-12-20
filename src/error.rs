//! Typed error definitions for LIGHTNING Browser core modules.

use thiserror::Error;

/// Top-level error type for browser core operations.
#[derive(Debug, Error)]
pub enum LightningError {
    #[error("unsafe or unsupported URL scheme: {0}")]
    DisallowedScheme(String),

    #[error("invalid URL or navigation input: {0}")]
    InvalidUrl(String),

    #[error("tab not found: id={0}")]
    TabNotFound(u64),

    #[error("invalid filename: {0}")]
    InvalidFilename(String),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("privacy filter error: {0}")]
    Privacy(String),

    #[error("storage error: {0}")]
    Storage(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, LightningError>;
