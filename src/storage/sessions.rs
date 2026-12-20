//! Crash-safe session snapshot storage.

use std::path::Path;

use crate::browser::tabs::SessionSnapshot;
use crate::error::Result;
use crate::storage::database::{load_toml_or_default, save_toml_atomic};

pub fn load_session(path: &Path) -> Result<SessionSnapshot> {
    load_toml_or_default(path)
}

pub fn save_session(path: &Path, snapshot: &SessionSnapshot) -> Result<()> {
    save_toml_atomic(path, snapshot)
}
