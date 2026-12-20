//! Local bookmarks store.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::storage::database::{load_toml_or_default, save_toml_atomic};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BookmarkStore {
    pub items: Vec<Bookmark>,
}

impl BookmarkStore {
    pub fn load(path: &Path) -> Result<Self> {
        load_toml_or_default(path)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        save_toml_atomic(path, self)
    }

    pub fn contains(&self, url: &str) -> bool {
        self.items.iter().any(|b| b.url == url)
    }

    pub fn toggle(&mut self, url: String, title: String) -> bool {
        if let Some(pos) = self.items.iter().position(|b| b.url == url) {
            self.items.remove(pos);
            false
        } else {
            self.items.push(Bookmark { url, title });
            true
        }
    }
}
