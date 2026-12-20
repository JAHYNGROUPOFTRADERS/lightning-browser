//! Brave-inspired Shields: per-site privacy mode, HTTPS auto-upgrade,
//! and tracking query-parameter stripping.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::browser::navigation::extract_host;

/// Known tracking query parameters stripped automatically (Brave-style query filter).
const TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "msclkid",
    "yclid",
    "igshid",
    "mc_cid",
    "mc_eid",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "ref_src",
    "ref_url",
    "_hsenc",
    "_hsmi",
    "hsCtaTracking",
    "vero_id",
    "s_kwcid",
    "wickedid",
    "twclid",
    "ttclid",
    "li_fat_id",
];

/// Shield strictness level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShieldMode {
    Off,
    #[default]
    Standard,
    Aggressive,
}

impl ShieldMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Standard => "Standard",
            Self::Aggressive => "Aggressive",
        }
    }

    pub fn blocks_content(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn next(self) -> Self {
        match self {
            Self::Standard => Self::Aggressive,
            Self::Aggressive => Self::Off,
            Self::Off => Self::Standard,
        }
    }
}

/// Per-site Shields override settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteShield {
    pub mode: ShieldMode,
    pub https_upgrade: bool,
    pub strip_tracking_params: bool,
    pub block_scripts: bool,
}

impl Default for SiteShield {
    fn default() -> Self {
        Self {
            mode: ShieldMode::Standard,
            https_upgrade: true,
            strip_tracking_params: true,
            block_scripts: false,
        }
    }
}

/// Manages global defaults and per-site Shield overrides.
#[derive(Debug, Clone, Default)]
pub struct ShieldsManager {
    pub global_mode: ShieldMode,
    pub global_https_upgrade: bool,
    pub global_strip_params: bool,
    overrides: BTreeMap<String, SiteShield>,
}

impl ShieldsManager {
    pub fn new(global_mode: ShieldMode, https_upgrade: bool, strip_params: bool) -> Self {
        Self {
            global_mode,
            global_https_upgrade: https_upgrade,
            global_strip_params: strip_params,
            overrides: BTreeMap::new(),
        }
    }

    pub fn effective_for_url(&self, url: &str) -> SiteShield {
        if let Some(host) = extract_host(url) {
            if let Some(custom) = self.overrides.get(&host) {
                return custom.clone();
            }
        }
        SiteShield {
            mode: self.global_mode,
            https_upgrade: self.global_https_upgrade,
            strip_tracking_params: self.global_strip_params,
            block_scripts: false,
        }
    }

    pub fn set_site_override(&mut self, host: &str, shield: SiteShield) {
        self.overrides
            .insert(host.trim().to_ascii_lowercase(), shield);
    }

    pub fn clear_site_override(&mut self, host: &str) {
        self.overrides.remove(&host.trim().to_ascii_lowercase());
    }

    /// Applies HTTPS upgrade (non-loopback) and strips known tracking query params.
    pub fn clean_url(&self, url: &str) -> String {
        let shield = self.effective_for_url(url);
        let upgraded = if shield.https_upgrade {
            upgrade_to_https(url)
        } else {
            url.to_string()
        };
        if shield.strip_tracking_params {
            strip_tracking_params(&upgraded)
        } else {
            upgraded
        }
    }
}

/// Upgrades `http://` URLs to `https://` unless the host is local/loopback.
pub fn upgrade_to_https(url: &str) -> String {
    let Some(rest) = url.strip_prefix("http://") else {
        return url.to_string();
    };
    let Some(host) = extract_host(url) else {
        return url.to_string();
    };
    if is_local_host(&host) {
        return url.to_string();
    }
    format!("https://{rest}")
}

/// Removes known advertising/tracking query parameters while preserving
/// functional query parameters and URL fragments.
pub fn strip_tracking_params(url: &str) -> String {
    let (without_frag, frag) = match url.split_once('#') {
        Some((before, f)) => (before, Some(f)),
        None => (url, None),
    };
    let Some((base, query)) = without_frag.split_once('?') else {
        return url.to_string();
    };

    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            if pair.is_empty() {
                return false;
            }
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            if key.starts_with("utm_") {
                return false;
            }
            !TRACKING_PARAMS.iter().any(|p| p.eq_ignore_ascii_case(&key))
        })
        .collect();

    let mut out = if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    };
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn is_local_host(host: &str) -> bool {
    host == "localhost"
        || host == "127.0.0.1"
        || host == "::1"
        || host.ends_with(".local")
        || host.ends_with(".localhost")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_public_http_but_keeps_localhost_http() {
        assert_eq!(
            upgrade_to_https("http://example.com/a"),
            "https://example.com/a"
        );
        assert_eq!(
            upgrade_to_https("http://localhost:8080/test"),
            "http://localhost:8080/test"
        );
        assert_eq!(
            upgrade_to_https("http://127.0.0.1:8765/"),
            "http://127.0.0.1:8765/"
        );
    }

    #[test]
    fn strips_utm_and_click_ids_preserving_real_params_and_fragment() {
        let dirty = "https://example.com/post?id=42&utm_source=x&utm_medium=social&fbclid=abc&page=2#comments";
        let clean = strip_tracking_params(dirty);
        assert_eq!(clean, "https://example.com/post?id=42&page=2#comments");
    }

    #[test]
    fn drops_question_mark_when_all_params_are_trackers() {
        let dirty = "https://example.com/?gclid=123&utm_campaign=test";
        assert_eq!(strip_tracking_params(dirty), "https://example.com/");
    }

    #[test]
    fn shields_mode_cycles_correctly() {
        assert_eq!(ShieldMode::Standard.next(), ShieldMode::Aggressive);
        assert_eq!(ShieldMode::Aggressive.next(), ShieldMode::Off);
        assert_eq!(ShieldMode::Off.next(), ShieldMode::Standard);
    }
}
