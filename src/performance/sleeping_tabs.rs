//! Sleeping-tab scheduler helpers.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::browser::tabs::TabManager;
use crate::config::OperatingMode;

/// Recommended low-frequency check interval (seconds) so monitoring never burns CPU.
pub const MONITOR_INTERVAL_SECS: u32 = 20;

/// Runs a single sleeping-tab sweep using the mode's idle threshold.
pub fn sweep_idle_tabs(tabs: &mut TabManager, mode: OperatingMode, enabled: bool) -> Vec<u64> {
    if !enabled {
        return Vec::new();
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    tabs.sleep_idle_tabs(mode.auto_sleep_seconds(), now)
}
