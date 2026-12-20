//! Core privacy & adblock request classifier with allowlist and statistics.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::browser::navigation::extract_host;
use crate::error::Result;
use crate::privacy::allowlist::Allowlist;
use crate::privacy::filters::{parse_filter_domains, DEFAULT_BLOCKED_DOMAINS};
use crate::privacy::tracking::is_third_party;

/// Decision produced by the filter engine for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterDecision {
    Allow,
    Block { reason: String },
}

/// Aggregated blocking statistics for the current session.
#[derive(Debug, Default)]
pub struct BlockStats {
    ads_and_trackers_blocked: AtomicU64,
    requests_checked: AtomicU64,
}

impl BlockStats {
    pub fn record_checked(&self) {
        self.requests_checked.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_blocked(&self) {
        self.ads_and_trackers_blocked
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn blocked_count(&self) -> u64 {
        self.ads_and_trackers_blocked.load(Ordering::Relaxed)
    }

    pub fn checked_count(&self) -> u64 {
        self.requests_checked.load(Ordering::Relaxed)
    }

    pub fn reset(&self) {
        self.ads_and_trackers_blocked.store(0, Ordering::Relaxed);
        self.requests_checked.store(0, Ordering::Relaxed);
    }
}

/// Fast domain-suffix content blocker with per-site allowlist and stats.
///
/// Designed to pair with WebKit's native `UserContentFilterStore` (compiled
/// content-rule list) so real subresource blocking runs inside the WebProcess
/// with zero IPC overhead on low-end CPUs.
pub struct PrivacyBlocker {
    enabled: bool,
    block_third_party_trackers: bool,
    blocked_domains: HashSet<String>,
    allowlist: Allowlist,
    stats: BlockStats,
}

impl PrivacyBlocker {
    pub fn new(enabled: bool, block_third_party_trackers: bool, allowlist: Allowlist) -> Self {
        let mut blocked_domains = HashSet::with_capacity(DEFAULT_BLOCKED_DOMAINS.len());
        for d in DEFAULT_BLOCKED_DOMAINS {
            blocked_domains.insert((*d).to_string());
        }
        Self {
            enabled,
            block_third_party_trackers,
            blocked_domains,
            allowlist,
            stats: BlockStats::default(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_block_third_party(&mut self, enabled: bool) {
        self.block_third_party_trackers = enabled;
    }

    pub fn allowlist(&self) -> &Allowlist {
        &self.allowlist
    }

    pub fn allowlist_mut(&mut self) -> &mut Allowlist {
        &mut self.allowlist
    }

    pub fn stats(&self) -> &BlockStats {
        &self.stats
    }

    pub fn rule_count(&self) -> usize {
        self.blocked_domains.len()
    }

    pub fn blocked_domains_sorted(&self) -> Vec<String> {
        let mut out: Vec<String> = self.blocked_domains.iter().cloned().collect();
        out.sort();
        out
    }

    /// Loads additional rules from a local EasyList / hosts filter file.
    pub fn load_filter_file(&mut self, path: &Path) -> Result<usize> {
        let content = fs::read_to_string(path)?;
        let before = self.blocked_domains.len();
        for domain in parse_filter_domains(&content) {
            self.blocked_domains.insert(domain);
        }
        Ok(self.blocked_domains.len().saturating_sub(before))
    }

    /// Evaluates whether a network request should be allowed or blocked.
    pub fn check_request(&self, request_url: &str, page_url: &str) -> FilterDecision {
        self.stats.record_checked();
        if !self.enabled {
            return FilterDecision::Allow;
        }
        if let Some(page_host) = extract_host(page_url) {
            if self.allowlist.is_allowed(&page_host) {
                return FilterDecision::Allow;
            }
        }
        let Some(req_host) = extract_host(request_url) else {
            return FilterDecision::Allow;
        };

        if let Some(matched) = self.match_domain(&req_host) {
            let third_party = is_third_party(request_url, page_url);
            if third_party || !self.block_third_party_trackers || matched == req_host {
                self.stats.record_blocked();
                return FilterDecision::Block {
                    reason: format!("matched filter domain: {matched}"),
                };
            }
        }
        FilterDecision::Allow
    }

    fn match_domain(&self, host: &str) -> Option<&str> {
        if let Some(found) = self.blocked_domains.get(host) {
            return Some(found.as_str());
        }
        let mut remaining = host;
        while let Some(dot) = remaining.find('.') {
            remaining = &remaining[dot + 1..];
            if let Some(found) = self.blocked_domains.get(remaining) {
                return Some(found.as_str());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_known_ad_and_tracker_subdomains() {
        let blocker = PrivacyBlocker::new(true, true, Allowlist::default());
        assert!(matches!(
            blocker.check_request(
                "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                "https://example.com/"
            ),
            FilterDecision::Block { .. }
        ));
        assert_eq!(blocker.stats().blocked_count(), 1);
    }

    #[test]
    fn respects_allowlist_and_disable_toggle() {
        let allow = Allowlist::from_domains(["trusted.example"]);
        let mut blocker = PrivacyBlocker::new(true, true, allow);
        assert_eq!(
            blocker.check_request(
                "https://doubleclick.net/ad.js",
                "https://www.trusted.example/page"
            ),
            FilterDecision::Allow
        );

        blocker.set_enabled(false);
        assert_eq!(
            blocker.check_request("https://doubleclick.net/ad.js", "https://other.example/"),
            FilterDecision::Allow
        );
    }
}
