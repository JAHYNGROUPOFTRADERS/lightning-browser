//! Compact address & search bar.

use gtk::prelude::*;
use gtk::Entry;

pub fn build_address_bar() -> Entry {
    let entry = Entry::new();
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some("Enter URL or search with DuckDuckGo..."));
    entry.set_tooltip_text(Some("Address and search bar (Ctrl+L)"));
    entry
}
