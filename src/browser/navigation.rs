//! Safe URL parsing, scheme validation, and search-query routing.

use crate::config::SearchProvider;
use crate::error::{LightningError, Result};

/// Schemes allowed for direct navigation inside the browser.
const ALLOWED_SCHEMES: &[&str] = &["http", "https", "about"];

/// Schemes explicitly blocked for security reasons.
const DANGEROUS_SCHEMES: &[&str] = &[
    "javascript",
    "vbscript",
    "data",
    "file",
    "shell",
    "cmd",
    "powershell",
];

/// Resolves user input from the address bar into a safe navigable URL.
///
/// Rules:
/// - Empty input returns an error.
/// - Dangerous schemes (`javascript:`, `vbscript:`, `data:`, `file:`, etc.) are rejected.
/// - Explicit `http://`, `https://`, and `about:` URLs are accepted after basic checks.
/// - Bare domains (e.g. `example.com`, `docs.rs/tokio`, `localhost:8080`) normalize to `https://`
///   (or `http://` for `localhost` / loopback IPv4).
/// - Plain text queries route to the configured search provider with percent-encoding.
pub fn resolve_input(input: &str, provider: SearchProvider) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(LightningError::InvalidUrl("empty address input".into()));
    }

    if let Some((scheme, rest)) = split_scheme(trimmed) {
        let lower = scheme.to_ascii_lowercase();
        if DANGEROUS_SCHEMES.contains(&lower.as_str()) {
            return Err(LightningError::DisallowedScheme(lower));
        }
        if ALLOWED_SCHEMES.contains(&lower.as_str()) {
            if lower == "about" {
                return Ok(format!("about:{rest}"));
            }
            if rest.starts_with("//") && rest.len() > 2 {
                return Ok(format!("{lower}:{rest}"));
            }
            return Err(LightningError::InvalidUrl(trimmed.to_string()));
        }
        // Treat `host:port` (e.g. `localhost:8080`) as a host rather than a scheme.
        if looks_like_host_port(&lower, rest) {
            let prefix = if is_loopback_host(&lower) {
                "http"
            } else {
                "https"
            };
            return Ok(format!("{prefix}://{trimmed}"));
        }
        return Err(LightningError::DisallowedScheme(lower));
    }

    if looks_like_domain(trimmed) {
        let host = trimmed.split('/').next().unwrap_or(trimmed);
        let prefix = if is_loopback_host(host) {
            "http"
        } else {
            "https"
        };
        return Ok(format!("{prefix}://{trimmed}"));
    }

    Ok(build_search_url(trimmed, provider))
}

/// Validates whether a target URL is safe to load during link/redirect navigation.
pub fn validate_navigation_url(url: &str) -> Result<()> {
    let trimmed = url.trim();
    let Some((scheme, _)) = split_scheme(trimmed) else {
        return Err(LightningError::InvalidUrl(trimmed.to_string()));
    };
    let lower = scheme.to_ascii_lowercase();
    if DANGEROUS_SCHEMES.contains(&lower.as_str()) || !ALLOWED_SCHEMES.contains(&lower.as_str()) {
        return Err(LightningError::DisallowedScheme(lower));
    }
    Ok(())
}

/// Extracts the lowercased hostname from an `http(s)://` URL if present.
pub fn extract_host(url: &str) -> Option<String> {
    let (_, rest) = split_scheme(url)?;
    let without_slashes = rest.strip_prefix("//")?;
    let authority = without_slashes.split('/').next()?;
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port.split(']').next()?.trim_start_matches('[')
    } else {
        host_port.split(':').next()?
    };
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

/// Builds a percent-encoded search URL using the configured provider.
pub fn build_search_url(query: &str, provider: SearchProvider) -> String {
    let encoded = urlencoding::encode(query.trim());
    provider.url_template().replace("{query}", &encoded)
}

fn split_scheme(input: &str) -> Option<(&str, &str)> {
    let colon = input.find(':')?;
    let scheme = &input[..colon];
    if scheme.is_empty() {
        return None;
    }
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    Some((scheme, &input[colon + 1..]))
}

fn looks_like_host_port(host: &str, rest: &str) -> bool {
    let port_part = rest.split('/').next().unwrap_or(rest);
    !port_part.is_empty()
        && port_part.chars().all(|c| c.is_ascii_digit())
        && (is_loopback_host(host) || host.contains('.'))
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "localhost" || h == "127.0.0.1" || h == "::1" || h == "[::1]"
}

fn looks_like_domain(input: &str) -> bool {
    if input.contains(char::is_whitespace) {
        return false;
    }
    let host = input.split('/').next().unwrap_or(input);
    if is_loopback_host(host) {
        return true;
    }
    if !host.contains('.') || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    let tld = host.rsplit('.').next().unwrap_or("");
    tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_bare_domain_to_https() {
        let out = resolve_input("example.com", SearchProvider::DuckDuckGo).expect("ok");
        assert_eq!(out, "https://example.com");
    }

    #[test]
    fn resolves_localhost_with_port_to_http() {
        let out = resolve_input("localhost:8080/test", SearchProvider::DuckDuckGo).expect("ok");
        assert_eq!(out, "http://localhost:8080/test");
    }

    #[test]
    fn resolves_plain_text_to_encoded_search() {
        let out = resolve_input("rust gtk browser", SearchProvider::DuckDuckGo).expect("ok");
        assert_eq!(out, "https://duckduckgo.com/?q=rust%20gtk%20browser");
    }

    #[test]
    fn blocks_dangerous_schemes() {
        for bad in [
            "javascript:alert(1)",
            "vbscript:msgbox(1)",
            "data:text/html,<script>alert(1)</script>",
            "file:///etc/passwd",
            "ftp://example.com/a",
        ] {
            let res = resolve_input(bad, SearchProvider::DuckDuckGo);
            assert!(matches!(res, Err(LightningError::DisallowedScheme(_))));
        }
    }

    #[test]
    fn extracts_host_safely() {
        assert_eq!(
            extract_host("https://Example.ORG:8443/path"),
            Some("example.org".into())
        );
        assert_eq!(extract_host("about:blank"), None);
    }
}
