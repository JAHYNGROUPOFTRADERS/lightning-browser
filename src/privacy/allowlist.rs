//! Per-domain allowlist for privacy/adblock exceptions.

use std::collections::BTreeSet;

/// Stores normalized hostnames where content blocking is disabled by the user.
#[derive(Debug, Clone, Default)]
pub struct Allowlist {
    domains: BTreeSet<String>,
}

impl Allowlist {
    pub fn from_domains<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut set = BTreeSet::new();
        for item in items {
            if let Some(norm) = normalize_domain(item.as_ref()) {
                set.insert(norm);
            }
        }
        Self { domains: set }
    }

    pub fn add(&mut self, domain: &str) -> bool {
        if let Some(norm) = normalize_domain(domain) {
            self.domains.insert(norm)
        } else {
            false
        }
    }

    pub fn remove(&mut self, domain: &str) -> bool {
        if let Some(norm) = normalize_domain(domain) {
            self.domains.remove(&norm)
        } else {
            false
        }
    }

    pub fn toggle(&mut self, domain: &str) -> bool {
        if self.is_allowed(domain) {
            self.remove(domain);
            false
        } else {
            self.add(domain);
            true
        }
    }

    /// Returns true if `host` or any parent domain is allowlisted.
    pub fn is_allowed(&self, host: &str) -> bool {
        let Some(norm) = normalize_domain(host) else {
            return false;
        };
        if self.domains.contains(&norm) {
            return true;
        }
        let mut remaining = norm.as_str();
        while let Some(dot) = remaining.find('.') {
            remaining = &remaining[dot + 1..];
            if self.domains.contains(remaining) {
                return true;
            }
        }
        false
    }

    pub fn domains(&self) -> Vec<String> {
        self.domains.iter().cloned().collect()
    }
}

fn normalize_domain(raw: &str) -> Option<String> {
    let d = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    if d.is_empty() || d.contains(char::is_whitespace) {
        None
    } else {
        Some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_exact_and_subdomain() {
        let list = Allowlist::from_domains(["Example.com"]);
        assert!(list.is_allowed("example.com"));
        assert!(list.is_allowed("news.example.com"));
        assert!(!list.is_allowed("notexample.com"));
    }
}
