//! Compact tab bar rendering active vs sleeping (unloaded) logical tabs.

use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};

use crate::browser::tabs::TabManager;

/// Rebuilds the tab strip cleanly from the current `TabManager` metadata,
/// including a browser-style `+` New Tab button right after the tabs.
pub fn refresh_tab_bar<FSelect, FClose, FNew>(
    tab_bar: &GtkBox,
    tabs: &TabManager,
    on_select: FSelect,
    on_close: FClose,
    on_new_tab: FNew,
) where
    FSelect: Fn(u64) + Clone + 'static,
    FClose: Fn(u64) + Clone + 'static,
    FNew: Fn() + 'static,
{
    for child in tab_bar.children() {
        tab_bar.remove(&child);
    }

    let active_id = tabs.active_id();
    for tab in tabs.tabs() {
        let item = GtkBox::new(Orientation::Horizontal, 2);
        let ctx = item.style_context();
        ctx.add_class("lightning-tab");
        if Some(tab.id) == active_id {
            ctx.add_class("lightning-tab-active");
        }
        if tab.is_sleeping() {
            ctx.add_class("lightning-tab-sleeping");
        }

        let prefix = if tab.is_sleeping() { "💤 " } else { "" };
        let title_short = truncate_title(tab.display_title(), 22);
        let btn = Button::new();
        btn.set_relief(gtk::ReliefStyle::None);
        let lbl = Label::new(Some(&format!("{prefix}{title_short}")));
        btn.add(&lbl);
        let id = tab.id;
        let select_cb = on_select.clone();
        btn.connect_clicked(move |_| select_cb(id));

        let close_btn = Button::with_label("×");
        close_btn.set_relief(gtk::ReliefStyle::None);
        close_btn.set_tooltip_text(Some("Close tab"));
        let close_cb = on_close.clone();
        close_btn.connect_clicked(move |_| close_cb(id));

        item.pack_start(&btn, false, false, 0);
        item.pack_start(&close_btn, false, false, 0);
        tab_bar.pack_start(&item, false, false, 0);
    }

    let add_btn = Button::with_label("+");
    add_btn.set_relief(gtk::ReliefStyle::None);
    add_btn.set_tooltip_text(Some("New Tab (Ctrl+T)"));
    add_btn.style_context().add_class("lightning-tab-add");
    add_btn.connect_clicked(move |_| on_new_tab());
    tab_bar.pack_start(&add_btn, false, false, 2);

    tab_bar.show_all();
}

fn truncate_title(title: &str, max_chars: usize) -> String {
    let count = title.chars().count();
    if count <= max_chars {
        title.to_string()
    } else {
        let mut s: String = title.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}
