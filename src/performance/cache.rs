//! Cache policy aligned with the active operating mode.

use crate::config::OperatingMode;

/// Recommended cache behavior for WebKit's `WebContext`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePolicy {
    /// Minimal in-memory cache; lowest RAM footprint.
    DocumentViewer,
    /// Balanced web browsing cache.
    WebBrowser,
}

impl CachePolicy {
    pub fn for_mode(mode: OperatingMode) -> Self {
        match mode {
            OperatingMode::UltraLight => Self::DocumentViewer,
            OperatingMode::Balanced | OperatingMode::Performance => Self::WebBrowser,
        }
    }
}
