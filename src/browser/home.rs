//! Built-in zero-network local Start Page (`about:home`).
//! Renders instantly with zero external assets, honoring Light/Dark theme.

use crate::config::{OperatingMode, SearchProvider};
use crate::storage::bookmarks::Bookmark;

/// Renders the lightweight local `about:home` HTML page.
pub fn render_home_html(
    provider: SearchProvider,
    mode: OperatingMode,
    bookmarks: &[Bookmark],
    dark: bool,
) -> String {
    let (bg, card, fg, muted, border, accent) = if dark {
        (
            "#181a1f", "#21252b", "#e6edf3", "#9da5b4", "#30363d", "#38bdf8",
        )
    } else {
        (
            "#f4f5f7", "#ffffff", "#1f2328", "#4b5563", "#d0d7de", "#0284c7",
        )
    };

    let search_action = match provider {
        SearchProvider::DuckDuckGo => "https://duckduckgo.com/",
        SearchProvider::Startpage => "https://www.startpage.com/do/search",
        SearchProvider::BraveSearch => "https://search.brave.com/search",
    };
    let search_param = match provider {
        SearchProvider::Startpage => "query",
        _ => "q",
    };

    let mut bmark_html = String::new();
    for bm in bookmarks.iter().take(8) {
        let label = if bm.title.is_empty() {
            &bm.url
        } else {
            &bm.title
        };
        bmark_html.push_str(&format!(
            r#"<a class="chip" href="{}">{}</a>"#,
            esc(&bm.url),
            esc(&truncate(label, 24))
        ));
    }

    let bmark_section = if bmark_html.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="chips">{bmark_html}</div>"#)
    };

    format!(
        r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<title>New Tab — LIGHTNING Browser</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; min-height: 100vh; display: flex; align-items: center; justify-content: center;
    font-family: system-ui, -apple-system, sans-serif;
    background: {bg}; color: {fg}; padding: 24px;
  }}
  .wrap {{ width: 100%; max-width: 580px; text-align: center; }}
  .bolt {{ font-size: 46px; line-height: 1; margin-bottom: 10px; }}
  h1 {{ margin: 0; font-size: 28px; font-weight: 700; letter-spacing: -0.02em; }}
  .sub {{ margin: 6px 0 22px; color: {muted}; font-size: 14px; }}
  form {{
    display: flex; background: {card}; border: 1px solid {border}; border-radius: 10px;
    padding: 4px; gap: 6px;
  }}
  input {{
    flex: 1; border: none; outline: none; background: transparent; color: {fg};
    font-size: 15px; padding: 10px 12px;
  }}
  button {{
    border: none; border-radius: 7px; padding: 0 16px; background: {accent};
    color: #0b1220; font-weight: 600; cursor: pointer;
  }}
  .chips {{ margin-top: 18px; display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; }}
  .chip {{
    text-decoration: none; color: {fg}; background: {card}; border: 1px solid {border};
    border-radius: 999px; padding: 6px 14px; font-size: 12px;
  }}
  .chip:hover {{ border-color: {accent}; }}
  .pill {{
    margin-top: 24px; display: inline-block; font-size: 11px; color: {muted};
    border: 1px solid {border}; border-radius: 999px; padding: 4px 12px;
  }}
</style>
</head>
<body>
  <div class="wrap">
    <div class="bolt">⚡</div>
    <h1>LIGHTNING Browser</h1>
    <p class="sub">Less RAM. Less Noise. More Web.</p>
    <form method="GET" action="{search_action}">
      <input name="{search_param}" type="search" placeholder="Search with {provider_name}..." autofocus>
      <button type="submit">Go</button>
    </form>
    {bmark_section}
    <div class="pill">{mode_name} Mode • 1 Live WebView • Privacy Shields On</div>
  </div>
</body>
</html>"#,
        provider_name = esc(provider.display_name()),
        mode_name = esc(mode.display_name()),
    )
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_offline_home_page_with_bookmarks() {
        let bmarks = vec![Bookmark {
            url: "https://rust-lang.org/".into(),
            title: "Rust".into(),
        }];
        let html = render_home_html(
            SearchProvider::DuckDuckGo,
            OperatingMode::UltraLight,
            &bmarks,
            true,
        );
        assert!(html.contains("LIGHTNING Browser"));
        assert!(html.contains("https://rust-lang.org/"));
        assert!(html.contains("#181a1f"));
    }
}
