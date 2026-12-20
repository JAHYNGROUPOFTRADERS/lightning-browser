//! Local browsing history store with bounded retention.

use std::path::Path;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::storage::database::{load_toml_or_default, save_toml_atomic};

const MAX_HISTORY_ENTRIES: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visited_at_utc: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    pub fn load(path: &Path) -> Result<Self> {
        load_toml_or_default(path)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        save_toml_atomic(path, self)
    }

    pub fn record(&mut self, url: String, title: String) {
        if url.is_empty() || url.starts_with("about:") {
            return;
        }
        // Collapse immediate duplicate reloads.
        if let Some(last) = self.entries.first_mut() {
            if last.url == url {
                if !title.is_empty() {
                    last.title = title;
                }
                last.visited_at_utc = Utc::now().to_rfc3339();
                return;
            }
        }
        self.entries.insert(
            0,
            HistoryEntry {
                url,
                title,
                visited_at_utc: Utc::now().to_rfc3339(),
            },
        );
        self.entries.truncate(MAX_HISTORY_ENTRIES);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
