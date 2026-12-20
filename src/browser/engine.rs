//! WebKit2GTK 4.1 engine helper (sandboxed WebContext, cache policy,
//! privacy cosmetic filter injection, exported content-rule JSON, and safe error page HTML).

use std::rc::Rc;

use webkit2gtk::{
    CacheModel, PermissionRequestExt, UserContentInjectedFrames, UserContentManager,
    UserContentManagerExt, UserStyleLevel, UserStyleSheet, WebContext, WebContextExt, WebView,
    WebViewExt,
};

use crate::config::{Config, OperatingMode};
use crate::performance::cache::CachePolicy;
use crate::privacy::blocker::PrivacyBlocker;
use crate::privacy::webkit_rules::compile_webkit_content_rules;

/// Cosmetic CSS injected into pages when Shields are enabled to hide common
/// ad slots, sticky banners, and tracker overlays with zero runtime JS cost.
const COSMETIC_AD_CSS: &str = r#"
[id*="google_ads"], [class*="adsbygoogle"], [class*="ad-banner"],
[class*="ad-container"], [class*="advertisement"], [class*="sponsored-content"],
iframe[src*="doubleclick.net"], iframe[src*="googlesyndication.com"],
iframe[src*="adnxs.com"], iframe[src*="criteo."], iframe[src*="taboola.com"],
iframe[src*="outbrain.com"] {
    display: none !important;
    visibility: hidden !important;
}
"#;

/// Builds a configured WebKit `WebContext` honoring the operating mode cache policy.
pub fn build_web_context(mode: OperatingMode) -> WebContext {
    let ctx = match WebContext::default() {
        Some(c) => c,
        None => WebContext::new(),
    };
    let cache_model = match CachePolicy::for_mode(mode) {
        CachePolicy::DocumentViewer => CacheModel::DocumentViewer,
        CachePolicy::WebBrowser => CacheModel::WebBrowser,
    };
    ctx.set_cache_model(cache_model);
    ctx
}

/// Syncs cosmetic ad-hiding stylesheet into the WebKit `UserContentManager`
/// and writes the compiled WebKit Content Rule List JSON to disk cache.
pub fn sync_content_filters(ucm: &UserContentManager, blocker: &PrivacyBlocker) {
    let dir = Config::cache_dir().join("webkit-filters");
    if std::fs::create_dir_all(&dir).is_ok() {
        let json = compile_webkit_content_rules(blocker);
        let _ = std::fs::write(dir.join("lightning-privacy-rules.json"), json);
    }

    ucm.remove_all_style_sheets();
    if blocker.is_enabled() {
        let sheet = UserStyleSheet::new(
            COSMETIC_AD_CSS,
            UserContentInjectedFrames::AllFrames,
            UserStyleLevel::User,
            &[],
            &[],
        );
        ucm.add_style_sheet(&sheet);
    }
}

/// Creates a lightweight single WebView attached to the shared context & content manager.
pub fn create_webview(ctx: &WebContext, ucm: &UserContentManager, zoom_level: f64) -> WebView {
    let webview = WebView::builder()
        .web_context(ctx)
        .user_content_manager(ucm)
        .build();
    webview.set_zoom_level(zoom_level.clamp(0.5, 3.0));

    // Security defaults: keep TLS verification strictly enabled and deny media by default.
    webview.connect_permission_request(|_wv, req| {
        req.deny();
        true
    });

    webview
}

/// Renders a minimal local HTML error page without external assets.
pub fn error_page_html(url: &str, message: &str, dark: bool) -> String {
    let (bg, fg, muted) = if dark {
        ("#181a1f", "#e6edf3", "#9da5b4")
    } else {
        ("#f4f5f7", "#1f2328", "#4b5563")
    };
    let esc_url = html_escape(url);
    let esc_msg = html_escape(message);
    format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Could not load page</title>
<style>body{{font-family:sans-serif;background:{bg};color:{fg};padding:48px 24px;max-width:640px;margin:0 auto}}
h1{{font-size:20px;margin:0 0 8px}}p{{color:{muted};line-height:1.5;word-break:break-word}}</style></head>
<body><h1>Page could not be loaded</h1><p><strong>{esc_url}</strong></p><p>{esc_msg}</p></body></html>"#
    )
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Shared wrapper to keep the current WebView replaceable during tab sleep/restore.
pub type SharedWebView = Rc<std::cell::RefCell<Option<WebView>>>;
