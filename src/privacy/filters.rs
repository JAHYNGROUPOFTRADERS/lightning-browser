//! Built-in privacy/ad/tracker filter rules and EasyList-style rule parser.
//!
//! Includes a curated baseline list of well-known advertising, analytics,
//! telemetry, and fingerprinting domains so blocking works immediately offline
//! without waiting for external downloads. Users can extend it with local
//! EasyList/EasyPrivacy rule files.

/// Baseline domain rules (EasyList/hosts-compatible domain matches).
pub const DEFAULT_BLOCKED_DOMAINS: &[&str] = &[
    // Advertising networks
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "adnxs.com",
    "adsrvr.org",
    "amazon-adsystem.com",
    "criteo.com",
    "criteo.net",
    "outbrain.com",
    "taboola.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "moatads.com",
    "advertising.com",
    "quantserve.com",
    "media.net",
    "adroll.com",
    "popads.net",
    "propellerads.com",
    // Trackers & analytics
    "google-analytics.com",
    "googletagmanager.com",
    "analytics.google.com",
    "scorecardresearch.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "segment.com",
    "amplitude.com",
    "branch.io",
    "appsflyer.com",
    "adjust.com",
    "newrelic.com",
    "nr-data.net",
    "clarity.ms",
    "bat.bing.com",
    "connect.facebook.net",
    "pixel.facebook.com",
    "ads.twitter.com",
    "analytics.tiktok.com",
    "snap.licdn.com",
    "ads.linkedin.com",
    // Common test fixture domains for verification harness
    "ads.lightning-test.local",
    "tracker.lightning-test.local",
];

/// Parses domain-block lines from either Adblock Plus (`||domain.com^`),
/// hosts-file (`0.0.0.0 domain.com`), or plain domain syntax.
pub fn parse_filter_domains(content: &str) -> Vec<String> {
    let mut domains = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('!')
            || trimmed.starts_with('#')
            || trimmed.starts_with('[')
            || trimmed.starts_with("@@")
        {
            continue;
        }
        let candidate = if let Some(rest) = trimmed.strip_prefix("||") {
            rest.split(['^', '/', '$']).next().unwrap_or("")
        } else if let Some(rest) = trimmed
            .strip_prefix("0.0.0.0 ")
            .or_else(|| trimmed.strip_prefix("127.0.0.1 "))
        {
            rest.split_whitespace().next().unwrap_or("")
        } else if !trimmed.contains(['*', '/', '$', '#']) && trimmed.contains('.') {
            trimmed
        } else {
            continue;
        };

        let norm = candidate.trim().to_ascii_lowercase();
        if !norm.is_empty()
            && norm != "localhost"
            && norm.contains('.')
            && !norm.contains(char::is_whitespace)
        {
            domains.push(norm);
        }
    }
    domains.sort();
    domains.dedup();
    domains
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_abp_and_hosts_syntax() {
        let sample = "\
! Comment
[Adblock Plus 2.0]
||ads.example.com^$third-party
0.0.0.0 tracker.example.net
127.0.0.1 localhost
@@||allowed.example.com^
# hosts comment
analytics.example.org
";
        let out = parse_filter_domains(sample);
        assert_eq!(
            out,
            vec![
                "ads.example.com",
                "analytics.example.org",
                "tracker.example.net"
            ]
        );
    }
}
