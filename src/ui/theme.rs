//! Compact neutral Light & Dark themes tuned for 1366x768 XFCE displays.
//! Zero heavy shadows or unnecessary animations.

use gdk::Screen;
use gtk::prelude::*;
use gtk::{CssProvider, Settings, StyleContext};

use crate::config::Theme;

const LIGHT_CSS: &str = r#"
window {
    background-color: #f4f5f7;
    color: #1f2328;
}
.lightning-toolbar {
    background-color: #ffffff;
    border-bottom: 1px solid #d0d7de;
    padding: 3px 6px;
}
.lightning-tabbar {
    background-color: #e8ecf0;
    border-bottom: 1px solid #d0d7de;
    padding: 2px 4px;
}
.lightning-tab {
    background-color: #dfe4ea;
    color: #3d444d;
    border: 1px solid #c9d1d9;
    border-radius: 4px 4px 0 0;
    padding: 2px 6px;
}
.lightning-tab-active {
    background-color: #ffffff;
    color: #1f2328;
    font-weight: 600;
}
.lightning-tab-sleeping {
    opacity: 0.72;
}
.lightning-tab-add {
    font-weight: 700;
    font-size: 14px;
    padding: 0 8px;
    color: #1f2328;
    border-radius: 4px;
}
.lightning-tab-add:hover {
    background-color: #d0d7de;
}
.lightning-status {
    background-color: #eef1f4;
    border-top: 1px solid #d0d7de;
    color: #4b5563;
    font-size: 11px;
    padding: 2px 8px;
}
.lightning-shield-on {
    color: #0e7c3e;
    font-weight: 600;
}
.lightning-shield-off {
    color: #b45309;
}
"#;

const DARK_CSS: &str = r#"
window {
    background-color: #181a1f;
    color: #e6edf3;
}
.lightning-toolbar {
    background-color: #21252b;
    border-bottom: 1px solid #30363d;
    padding: 3px 6px;
}
.lightning-tabbar {
    background-color: #16181d;
    border-bottom: 1px solid #30363d;
    padding: 2px 4px;
}
.lightning-tab {
    background-color: #21252b;
    color: #9da5b4;
    border: 1px solid #30363d;
    border-radius: 4px 4px 0 0;
    padding: 2px 6px;
}
.lightning-tab-active {
    background-color: #2c313c;
    color: #f0f6fc;
    font-weight: 600;
}
.lightning-tab-sleeping {
    opacity: 0.68;
}
.lightning-tab-add {
    font-weight: 700;
    font-size: 14px;
    padding: 0 8px;
    color: #e6edf3;
    border-radius: 4px;
}
.lightning-tab-add:hover {
    background-color: #30363d;
}
.lightning-status {
    background-color: #1d2026;
    border-top: 1px solid #30363d;
    color: #9da5b4;
    font-size: 11px;
    padding: 2px 8px;
}
.lightning-shield-on {
    color: #3fb950;
    font-weight: 600;
}
.lightning-shield-off {
    color: #d29922;
}
"#;

/// Applies the requested Light, Dark, or System (XFCE) theme using a GTK CSS provider.
pub fn apply_theme(theme: Theme, provider: &CssProvider) {
    if let Some(settings) = Settings::default() {
        match theme {
            Theme::Dark => settings.set_gtk_application_prefer_dark_theme(true),
            Theme::Light => settings.set_gtk_application_prefer_dark_theme(false),
            Theme::System => {}
        }
    }

    let css = match theme {
        Theme::Dark => DARK_CSS,
        Theme::Light => LIGHT_CSS,
        Theme::System => {
            let prefer_dark = Settings::default()
                .map(|s| s.is_gtk_application_prefer_dark_theme())
                .unwrap_or(false);
            if prefer_dark {
                DARK_CSS
            } else {
                LIGHT_CSS
            }
        }
    };

    let _ = provider.load_from_data(css.as_bytes());
    if let Some(screen) = Screen::default() {
        StyleContext::add_provider_for_screen(
            &screen,
            provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
