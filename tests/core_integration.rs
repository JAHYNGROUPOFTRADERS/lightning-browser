//! Integration tests exercising LIGHTNING Browser's core subsystems together.

use lightning_browser::browser::downloads::{sanitize_filename, unique_download_path};
use lightning_browser::browser::navigation::resolve_input;
use lightning_browser::browser::tabs::{TabManager, TabState};
use lightning_browser::config::{OperatingMode, SearchProvider};
use lightning_browser::performance::memory::{sample_self_tree, SystemMemory};
use lightning_browser::privacy::allowlist::Allowlist;
use lightning_browser::privacy::blocker::{FilterDecision, PrivacyBlocker};
use lightning_browser::privacy::shields::{ShieldMode, ShieldsManager};
use lightning_browser::privacy::webkit_rules::compile_webkit_content_rules;
use lightning_browser::storage::bookmarks::BookmarkStore;
use lightning_browser::storage::history::HistoryStore;
use lightning_browser::storage::sessions::{load_session, save_session};
use tempfile::tempdir;

#[test]
fn end_to_end_navigation_and_brave_shields_cleaning() {
    let shields = ShieldsManager::new(ShieldMode::Standard, true, true);
    let raw = "http://example.com/article?id=7&utm_source=feed&fbclid=xyz#top";
    let resolved = resolve_input(raw, SearchProvider::DuckDuckGo).expect("resolve");
    let cleaned = shields.clean_url(&resolved);
    assert_eq!(cleaned, "https://example.com/article?id=7#top");

    // Localhost must remain HTTP for dev/test servers.
    let local = resolve_input("localhost:8765/", SearchProvider::DuckDuckGo).expect("local");
    assert_eq!(shields.clean_url(&local), "http://localhost:8765/");
}

#[test]
fn five_tabs_ultra_light_lifecycle_and_session_restore() {
    let dir = tempdir().expect("tempdir");
    let session_path = dir.path().join("session.toml");

    let mut mgr = TabManager::new(OperatingMode::UltraLight, 1.0);
    for i in 0..5 {
        let (id, _) = mgr.open_tab(format!("https://site{i}.example/"), true);
        mgr.mark_loaded(id, None, Some(format!("Site {i}")));
    }
    assert_eq!(mgr.len(), 5);
    assert_eq!(mgr.live_count(), 1);

    let first_id = mgr.tabs()[0].id;
    let evicted = mgr.switch_to(first_id).expect("switch");
    assert_eq!(evicted.len(), 1);
    assert_eq!(mgr.get(first_id).expect("first").state, TabState::Loading);

    save_session(&session_path, &mgr.snapshot()).expect("save session");
    let loaded = load_session(&session_path).expect("load session");
    let mut restored = TabManager::new(OperatingMode::UltraLight, 1.0);
    restored.restore_snapshot(loaded);
    assert_eq!(restored.len(), 5);
    assert_eq!(restored.live_count(), 1);
    assert_eq!(
        restored.active_tab().expect("active").url,
        "https://site0.example/"
    );
}

#[test]
fn privacy_blocker_and_webkit_rules_stay_in_sync() {
    let allow = Allowlist::from_domains(["safe.example"]);
    let blocker = PrivacyBlocker::new(true, true, allow);
    assert!(matches!(
        blocker.check_request(
            "https://ads.lightning-test.local/ad.js",
            "http://127.0.0.1:8765/"
        ),
        FilterDecision::Block { .. }
    ));
    let rules_json = compile_webkit_content_rules(&blocker);
    assert!(rules_json.contains("ads\\\\.lightning-test\\\\.local"));
    assert!(rules_json.contains("safe\\\\.example"));
}

#[test]
fn storage_bookmarks_history_and_safe_downloads() {
    let dir = tempdir().expect("tempdir");

    let mut hist = HistoryStore::default();
    hist.record("https://rust-lang.org/".into(), "Rust".into());
    hist.record("https://rust-lang.org/".into(), "Rust Lang".into());
    assert_eq!(hist.entries.len(), 1);
    assert_eq!(hist.entries[0].title, "Rust Lang");

    let hpath = dir.path().join("history.toml");
    hist.save(&hpath).expect("save history");
    assert_eq!(HistoryStore::load(&hpath).expect("load").entries.len(), 1);

    let mut bmarks = BookmarkStore::default();
    assert!(bmarks.toggle("https://duckduckgo.com/".into(), "DDG".into()));
    assert!(bmarks.contains("https://duckduckgo.com/"));
    assert!(!bmarks.toggle("https://duckduckgo.com/".into(), "DDG".into()));

    assert_eq!(sanitize_filename("../../evil.sh"), "evil.sh");
    let target = unique_download_path(dir.path(), "../../evil.sh");
    assert!(target.starts_with(dir.path()));
}

#[test]
fn native_pss_reader_returns_real_self_metrics() {
    let sample = sample_self_tree();
    assert!(sample.total_rss_kib() > 0);
    assert!(sample.process_count >= 1);
    let _sys = SystemMemory::read();
}
