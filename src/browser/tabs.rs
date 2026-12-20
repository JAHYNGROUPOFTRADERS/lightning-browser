//! Intelligent logical tab state machine and metadata manager.
//!
//! In Ultra-Light Mode only ONE tab holds a live WebView (`Active` or `Loading`).
//! Inactive tabs remain `Unloaded` with compact metadata (URL, title, zoom, scroll Y,
//! last-access time) so switching away frees the WebKit process/page memory immediately.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::OperatingMode;
use crate::error::{LightningError, Result};

/// Lifecycle state of a logical browser tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabState {
    Active,
    Loading,
    Unloaded,
    Error,
}

impl TabState {
    pub fn is_live(self) -> bool {
        matches!(self, Self::Active | Self::Loading)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Loading => "Loading",
            Self::Unloaded => "Sleeping",
            Self::Error => "Error",
        }
    }
}

/// Lightweight metadata stored for every logical tab.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabMeta {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub favicon_key: Option<String>,
    pub state: TabState,
    pub last_access_epoch_secs: u64,
    pub zoom_level: f64,
    pub scroll_y: f64,
    pub keep_awake: bool,
    pub pinned: bool,
    pub last_error: Option<String>,
}

impl TabMeta {
    pub fn new(id: u64, url: String, zoom_level: f64) -> Self {
        let title = if url.is_empty() || url == "about:blank" {
            "New Tab".to_string()
        } else {
            url.clone()
        };
        Self {
            id,
            url,
            title,
            favicon_key: None,
            state: TabState::Unloaded,
            last_access_epoch_secs: now_epoch_secs(),
            zoom_level: zoom_level.clamp(0.5, 3.0),
            scroll_y: 0.0,
            keep_awake: false,
            pinned: false,
            last_error: None,
        }
    }

    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            if self.url.is_empty() {
                "New Tab"
            } else {
                &self.url
            }
        } else {
            &self.title
        }
    }

    pub fn is_sleeping(&self) -> bool {
        self.state == TabState::Unloaded
    }
}

/// Serializable snapshot of tabs for crash-safe session restoration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionSnapshot {
    pub active_index: usize,
    pub tabs: Vec<TabMeta>,
}

/// Pure-Rust manager for logical tabs and live-WebView eviction policy.
#[derive(Debug, Clone)]
pub struct TabManager {
    tabs: Vec<TabMeta>,
    active_id: Option<u64>,
    next_id: u64,
    max_live_webviews: usize,
    default_zoom: f64,
}

impl TabManager {
    pub fn new(mode: OperatingMode, default_zoom: f64) -> Self {
        Self {
            tabs: Vec::new(),
            active_id: None,
            next_id: 1,
            max_live_webviews: mode.max_live_webviews(),
            default_zoom: default_zoom.clamp(0.5, 3.0),
        }
    }

    pub fn set_mode(&mut self, mode: OperatingMode) -> Vec<u64> {
        self.max_live_webviews = mode.max_live_webviews().max(1);
        self.enforce_live_limit()
    }

    pub fn max_live_webviews(&self) -> usize {
        self.max_live_webviews
    }

    pub fn tabs(&self) -> &[TabMeta] {
        &self.tabs
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_id(&self) -> Option<u64> {
        self.active_id
    }

    pub fn active_tab(&self) -> Option<&TabMeta> {
        let id = self.active_id?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get(&self, id: u64) -> Option<&TabMeta> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut TabMeta> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn live_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.state.is_live()).count()
    }

    /// Creates a new tab. If `activate` is true, switches to it and returns IDs
    /// of any previously live tabs that were evicted to `Unloaded`.
    pub fn open_tab(&mut self, url: String, activate: bool) -> (u64, Vec<u64>) {
        let id = self.next_id;
        self.next_id += 1;
        let meta = TabMeta::new(id, url, self.default_zoom);
        self.tabs.push(meta);
        if activate || self.active_id.is_none() {
            let evicted = self.switch_to(id).unwrap_or_default();
            (id, evicted)
        } else {
            (id, Vec::new())
        }
    }

    /// Switches active focus to `id`, marking it `Loading` if it was unloaded/errored.
    /// Returns the IDs of any tabs transitioned to `Unloaded` to respect `max_live_webviews`.
    pub fn switch_to(&mut self, id: u64) -> Result<Vec<u64>> {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return Err(LightningError::TabNotFound(id));
        };
        self.active_id = Some(id);
        let tab = &mut self.tabs[idx];
        tab.last_access_epoch_secs = now_epoch_secs();
        if matches!(tab.state, TabState::Unloaded | TabState::Error) {
            tab.state = TabState::Loading;
            tab.last_error = None;
        }
        Ok(self.enforce_live_limit())
    }

    /// Manually unloads a tab if it exists and is not keep-awake.
    /// Returns `true` if the tab transitioned to `Unloaded`.
    pub fn unload_tab(&mut self, id: u64) -> Result<bool> {
        let Some(tab) = self.get_mut(id) else {
            return Err(LightningError::TabNotFound(id));
        };
        if tab.keep_awake {
            return Ok(false);
        }
        if tab.state == TabState::Unloaded {
            return Ok(false);
        }
        tab.state = TabState::Unloaded;
        Ok(true)
    }

    /// Returns IDs of background tabs that exceeded `idle_secs` and were transitioned to `Unloaded`.
    pub fn sleep_idle_tabs(&mut self, idle_secs: u64, now_secs: u64) -> Vec<u64> {
        let active = self.active_id;
        let mut slept = Vec::new();
        for tab in &mut self.tabs {
            if Some(tab.id) == active || tab.keep_awake || tab.pinned || !tab.state.is_live() {
                continue;
            }
            if now_secs.saturating_sub(tab.last_access_epoch_secs) >= idle_secs {
                tab.state = TabState::Unloaded;
                slept.push(tab.id);
            }
        }
        slept
    }

    /// Closes a tab. Returns `(new_active_id, was_active)`.
    pub fn close_tab(&mut self, id: u64, fallback_url: &str) -> Result<Option<u64>> {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return Err(LightningError::TabNotFound(id));
        };
        let was_active = self.active_id == Some(id);
        self.tabs.remove(idx);

        if self.tabs.is_empty() {
            let (new_id, _) = self.open_tab(fallback_url.to_string(), true);
            return Ok(Some(new_id));
        }

        if was_active {
            let next_idx = idx.min(self.tabs.len() - 1);
            let next_id = self.tabs[next_idx].id;
            let _ = self.switch_to(next_id);
        }
        Ok(self.active_id)
    }

    /// Updates title, URL, or state after a WebKit event.
    pub fn mark_loaded(&mut self, id: u64, url: Option<String>, title: Option<String>) {
        if let Some(tab) = self.get_mut(id) {
            if let Some(u) = url {
                tab.url = u;
            }
            if let Some(t) = title {
                if !t.is_empty() {
                    tab.title = t;
                }
            }
            tab.state = TabState::Active;
            tab.last_error = None;
        }
    }

    pub fn mark_error(&mut self, id: u64, message: String) {
        if let Some(tab) = self.get_mut(id) {
            tab.state = TabState::Error;
            tab.last_error = Some(message);
        }
    }

    pub fn toggle_keep_awake(&mut self, id: u64) -> Result<bool> {
        let Some(tab) = self.get_mut(id) else {
            return Err(LightningError::TabNotFound(id));
        };
        tab.keep_awake = !tab.keep_awake;
        Ok(tab.keep_awake)
    }

    /// Captures a serializable session snapshot (all tabs saved as `Unloaded` on restore).
    pub fn snapshot(&self) -> SessionSnapshot {
        let active_index = self
            .active_id
            .and_then(|aid| self.tabs.iter().position(|t| t.id == aid))
            .unwrap_or(0);
        let tabs = self
            .tabs
            .iter()
            .cloned()
            .map(|mut t| {
                t.state = TabState::Unloaded;
                t
            })
            .collect();
        SessionSnapshot { active_index, tabs }
    }

    /// Restores a previously saved session snapshot.
    pub fn restore_snapshot(&mut self, snapshot: SessionSnapshot) {
        self.tabs.clear();
        let mut max_id = 0u64;
        for mut tab in snapshot.tabs {
            tab.state = TabState::Unloaded;
            max_id = max_id.max(tab.id);
            self.tabs.push(tab);
        }
        self.next_id = max_id + 1;
        if !self.tabs.is_empty() {
            let idx = snapshot.active_index.min(self.tabs.len() - 1);
            let aid = self.tabs[idx].id;
            let _ = self.switch_to(aid);
        }
    }

    /// Evicts oldest non-active live tabs until `live_count() <= max_live_webviews`.
    fn enforce_live_limit(&mut self) -> Vec<u64> {
        let mut evicted = Vec::new();
        let active = self.active_id;
        while self.live_count() > self.max_live_webviews {
            // Prefer evicting non-active, non-keep-awake tabs with oldest access time.
            let candidate = self
                .tabs
                .iter()
                .filter(|t| Some(t.id) != active && t.state.is_live() && !t.keep_awake)
                .min_by_key(|t| t.last_access_epoch_secs)
                .map(|t| t.id)
                // If every background tab is keep-awake, still obey strict memory cap.
                .or_else(|| {
                    self.tabs
                        .iter()
                        .filter(|t| Some(t.id) != active && t.state.is_live())
                        .min_by_key(|t| t.last_access_epoch_secs)
                        .map(|t| t.id)
                });
            let Some(cid) = candidate else {
                break;
            };
            if let Some(tab) = self.get_mut(cid) {
                tab.state = TabState::Unloaded;
                evicted.push(cid);
            }
        }
        evicted
    }
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ultra_light_mode_keeps_only_one_live_tab_among_five() {
        let mut mgr = TabManager::new(OperatingMode::UltraLight, 1.0);
        let mut ids = Vec::new();
        for i in 0..5 {
            let (id, _) = mgr.open_tab(format!("https://example.com/{i}"), true);
            ids.push(id);
        }
        assert_eq!(mgr.len(), 5);
        assert_eq!(mgr.live_count(), 1);
        assert_eq!(mgr.active_id(), Some(ids[4]));
        for id in &ids[..4] {
            assert_eq!(mgr.get(*id).expect("tab").state, TabState::Unloaded);
        }
    }

    #[test]
    fn switching_back_restores_loading_and_evicts_previous() {
        let mut mgr = TabManager::new(OperatingMode::UltraLight, 1.0);
        let (a, _) = mgr.open_tab("https://a.example".into(), true);
        let (b, _) = mgr.open_tab("https://b.example".into(), true);
        mgr.mark_loaded(b, None, Some("Site B".into()));

        let evicted = mgr.switch_to(a).expect("switch");
        assert_eq!(evicted, vec![b]);
        assert_eq!(mgr.get(a).expect("a").state, TabState::Loading);
        assert_eq!(mgr.get(b).expect("b").state, TabState::Unloaded);
    }

    #[test]
    fn closing_last_tab_opens_fallback_tab() {
        let mut mgr = TabManager::new(OperatingMode::UltraLight, 1.0);
        let (a, _) = mgr.open_tab("https://a.example".into(), true);
        let next = mgr.close_tab(a, "about:blank").expect("close");
        assert!(next.is_some());
        assert_eq!(mgr.len(), 1);
        assert_eq!(mgr.active_tab().expect("active").url, "about:blank");
    }

    #[test]
    fn snapshot_restore_preserves_metadata_and_active_tab() {
        let mut mgr = TabManager::new(OperatingMode::UltraLight, 1.0);
        let (a, _) = mgr.open_tab("https://a.example".into(), true);
        mgr.mark_loaded(a, None, Some("Alpha".into()));
        let (b, _) = mgr.open_tab("https://b.example".into(), true);
        mgr.mark_loaded(b, None, Some("Beta".into()));
        mgr.switch_to(a).expect("switch");

        let snap = mgr.snapshot();
        let mut restored = TabManager::new(OperatingMode::UltraLight, 1.0);
        restored.restore_snapshot(snap);
        assert_eq!(restored.len(), 2);
        assert_eq!(restored.active_tab().expect("active").title, "Alpha");
        assert_eq!(restored.live_count(), 1);
    }
}
