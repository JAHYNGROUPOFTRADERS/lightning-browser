//! Application configuration with safe defaults and atomic persistence.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{LightningError, Result};

/// Default home page URL (lightweight local-friendly landing page).
pub const DEFAULT_HOME_URL: &str = "https://duckduckgo.com/";

/// Default search engine query template (`{query}` is percent-encoded).
pub const DEFAULT_SEARCH_TEMPLATE: &str = "https://duckduckgo.com/?q={query}";

/// Supported built-in search providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SearchProvider {
    #[default]
    DuckDuckGo,
    Startpage,
    BraveSearch,
}

impl SearchProvider {
    /// Returns the human-readable display name.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Startpage => "Startpage",
            Self::BraveSearch => "Brave Search",
        }
    }

    /// Returns the search URL template containing `{query}`.
    pub fn url_template(self) -> &'static str {
        match self {
            Self::DuckDuckGo => DEFAULT_SEARCH_TEMPLATE,
            Self::Startpage => "https://www.startpage.com/do/search?query={query}",
            Self::BraveSearch => "https://search.brave.com/search?q={query}",
        }
    }
}

/// UI color theme preference. Both Light and Dark are fully supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::System => "System (XFCE)",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

/// Resource & tab lifecycle operating mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OperatingMode {
    /// One active WebView. Inactive tabs are unloaded immediately on switch.
    #[default]
    UltraLight,
    /// One active WebView by default, optional second live tab.
    Balanced,
    /// More live tabs allowed; relaxes automatic unloading.
    Performance,
}

impl OperatingMode {
    /// Default maximum number of concurrently live WebViews.
    pub fn max_live_webviews(self) -> usize {
        match self {
            Self::UltraLight => 1,
            Self::Balanced => 2,
            Self::Performance => 4,
        }
    }

    /// Idle seconds before an unfocused background tab is eligible to sleep.
    pub fn auto_sleep_seconds(self) -> u64 {
        match self {
            Self::UltraLight => 120,
            Self::Balanced => 300,
            Self::Performance => 900,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::UltraLight => "Ultra-Light",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
    }
}

/// Complete user configuration for LIGHTNING Browser.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub home_url: String,
    pub search_provider: SearchProvider,
    pub theme: Theme,
    pub operating_mode: OperatingMode,
    pub adblock_enabled: bool,
    pub block_third_party_trackers: bool,
    /// Brave-inspired HTTPS auto-upgrade for public `http://` URLs.
    pub https_upgrade: bool,
    /// Brave-inspired stripping of tracking query parameters (`utm_*`, `fbclid`, etc.).
    pub strip_tracking_params: bool,
    pub restore_session: bool,
    pub auto_sleep_enabled: bool,
    pub default_zoom: f64,
    /// Optional compatibility switch for older Intel Gen6 (Sandy Bridge) iGPUs.
    /// Sets `WEBKIT_DISABLE_COMPOSITING_MODE=1` when enabled.
    pub disable_gpu_compositing: bool,
    /// Maximum soft memory budget in MiB before aggressive tab sleeping activates.
    pub memory_budget_mib: u64,
    /// Per-domain adblock allowlist entries (lowercased hostnames).
    pub allowlist: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            home_url: DEFAULT_HOME_URL.to_string(),
            search_provider: SearchProvider::DuckDuckGo,
            theme: Theme::System,
            operating_mode: OperatingMode::UltraLight,
            adblock_enabled: true,
            block_third_party_trackers: true,
            https_upgrade: true,
            strip_tracking_params: true,
            restore_session: true,
            auto_sleep_enabled: true,
            default_zoom: 1.0,
            disable_gpu_compositing: false,
            memory_budget_mib: 350,
            allowlist: Vec::new(),
        }
    }
}

impl Config {
    /// Returns the XDG configuration directory for LIGHTNING Browser.
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lightning-browser")
    }

    /// Returns the default config file path.
    pub fn default_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    /// Returns the XDG data directory for SQLite and session storage.
    pub fn data_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lightning-browser")
    }

    /// Returns the XDG cache directory for WebKit cache and compiled filters.
    pub fn cache_dir() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lightning-browser")
    }

    /// Loads config from `path`, returning defaults if the file does not exist.
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let cfg: Self =
            toml_edit::de::from_str(&raw).map_err(|e| LightningError::Config(e.to_string()))?;
        Ok(cfg.sanitized())
    }

    /// Saves config atomically via write-to-temp + rename.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml_edit::ser::to_string_pretty(self)
            .map_err(|e| LightningError::Config(e.to_string()))?;
        let tmp_path = path.with_extension("toml.tmp");
        fs::write(&tmp_path, encoded)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }

    /// Clamps numeric fields to safe bounds.
    pub fn sanitized(mut self) -> Self {
        self.default_zoom = self.default_zoom.clamp(0.5, 3.0);
        self.memory_budget_mib = self.memory_budget_mib.clamp(128, 8192);
        self.allowlist.sort();
        self.allowlist.dedup();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn defaults_match_ultra_light_privacy_vision() {
        let cfg = Config::default();
        assert_eq!(cfg.search_provider, SearchProvider::DuckDuckGo);
        assert_eq!(cfg.operating_mode, OperatingMode::UltraLight);
        assert_eq!(cfg.operating_mode.max_live_webviews(), 1);
        assert_eq!(cfg.theme, Theme::System);
        assert!(cfg.adblock_enabled);
        assert!(cfg.block_third_party_trackers);
    }

    #[test]
    fn theme_cycles_system_light_dark() {
        assert_eq!(Theme::System.next(), Theme::Light);
        assert_eq!(Theme::Light.next(), Theme::Dark);
        assert_eq!(Theme::Dark.next(), Theme::System);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("config.toml");
        let cfg = Config {
            theme: Theme::Dark,
            default_zoom: 1.25,
            allowlist: vec!["example.org".into()],
            ..Default::default()
        };
        cfg.save_to(&path).expect("save");

        let loaded = Config::load_from(&path).expect("load");
        assert_eq!(loaded.theme, Theme::Dark);
        assert!((loaded.default_zoom - 1.25).abs() < f64::EPSILON);
        assert_eq!(loaded.allowlist, vec!["example.org".to_string()]);
    }

    #[test]
    fn sanitize_clamps_invalid_values() {
        let cfg = Config {
            default_zoom: 9.0,
            memory_budget_mib: 10,
            allowlist: vec!["b.com".into(), "a.com".into(), "b.com".into()],
            ..Default::default()
        };
        let s = cfg.sanitized();
        assert!((s.default_zoom - 3.0).abs() < f64::EPSILON);
        assert_eq!(s.memory_budget_mib, 128);
        assert_eq!(s.allowlist, vec!["a.com", "b.com"]);
    }
}
