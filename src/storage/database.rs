//! Atomic file storage helper shared by history, bookmarks, and sessions.

use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{LightningError, Result};

/// Loads a TOML document from `path`, returning `T::default()` if missing.
pub fn load_toml_or_default<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let raw = fs::read_to_string(path)?;
    toml_edit::de::from_str(&raw).map_err(|e| LightningError::Storage(e.to_string()))
}

/// Saves a TOML document atomically via temp file + rename.
pub fn save_toml_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let encoded = toml_edit::ser::to_string_pretty(value)
        .map_err(|e| LightningError::Storage(e.to_string()))?;
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, encoded)?;
    fs::rename(&tmp, path)?;
    Ok(())
}
