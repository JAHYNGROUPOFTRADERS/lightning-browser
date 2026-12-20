//! Compiles domain block rules + allowlist exceptions into WebKit's native
//! Content Rule List JSON format (`WebKitUserContentFilterStore`).
//!
//! Because WebKit compiles this JSON directly into bytecode inside the
//! WebProcess, subresource blocking runs with near-zero IPC overhead.

use crate::privacy::blocker::PrivacyBlocker;

/// Renders a valid WebKit Content Rule List JSON string from the current
/// blocker state and allowlist.
pub fn compile_webkit_content_rules(blocker: &PrivacyBlocker) -> String {
    if !blocker.is_enabled() {
        return "[]".to_string();
    }

    let mut rules = Vec::new();
    for domain in blocker.blocked_domains_sorted() {
        let escaped = escape_regex_domain(&domain);
        rules.push(format!(
            r#"{{"trigger":{{"url-filter":"^https?://([a-z0-9-]+\\.)*{escaped}([/:?#]|$)","load-type":["third-party"]}},"action":{{"type":"block"}}}}"#
        ));
    }

    // Allowlist exceptions override previous blocking rules when top-level matches.
    for allowed in blocker.allowlist().domains() {
        let escaped = escape_regex_domain(&allowed);
        rules.push(format!(
            r#"{{"trigger":{{"url-filter":".*","if-top-url":["^https?://([a-z0-9-]+\\.)*{escaped}([/:?#]|$)"]}},"action":{{"type":"ignore-previous-rules"}}}}"#
        ));
    }

    format!("[{}]", rules.join(","))
}

fn escape_regex_domain(domain: &str) -> String {
    let mut out = String::with_capacity(domain.len() + 8);
    for ch in domain.chars() {
        match ch {
            '.' | '+' | '*' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '^' | '$' | '|' | '\\' => {
                out.push('\\');
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::allowlist::Allowlist;

    #[test]
    fn disabled_blocker_emits_empty_ruleset() {
        let blocker = PrivacyBlocker::new(false, true, Allowlist::default());
        assert_eq!(compile_webkit_content_rules(&blocker), "[]");
    }

    #[test]
    fn emits_block_and_allowlist_rules() {
        let allow = Allowlist::from_domains(["example.org"]);
        let blocker = PrivacyBlocker::new(true, true, allow);
        let json = compile_webkit_content_rules(&blocker);
        assert!(json.starts_with('[') && json.ends_with(']'));
        assert!(json.contains("doubleclick\\\\.net"));
        assert!(json.contains("ignore-previous-rules"));
        assert!(json.contains("example\\\\.org"));
    }
}
