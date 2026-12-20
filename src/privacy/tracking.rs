//! Third-party request classification utilities.

use crate::browser::navigation::extract_host;

/// Determines whether `request_url` is third-party relative to `page_url`.
pub fn is_third_party(request_url: &str, page_url: &str) -> bool {
    let (Some(req_host), Some(page_host)) = (extract_host(request_url), extract_host(page_url))
    else {
        return false;
    };
    base_domain(&req_host) != base_domain(&page_host)
}

/// Lightweight registrable-domain heuristic (last two labels).
pub fn base_domain(host: &str) -> &str {
    let trimmed = host.trim_end_matches('.');
    let mut parts = trimmed.rsplit('.');
    let Some(last) = parts.next() else {
        return trimmed;
    };
    let Some(second) = parts.next() else {
        return trimmed;
    };
    let offset = trimmed.len() - (second.len() + 1 + last.len());
    &trimmed[offset..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_same_and_third_party() {
        assert!(!is_third_party(
            "https://cdn.example.com/a.js",
            "https://www.example.com/index.html"
        ));
        assert!(is_third_party(
            "https://tracker.other.net/p.gif",
            "https://www.example.com/index.html"
        ));
    }
}
