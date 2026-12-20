//! Compact navigation toolbar with Brave-inspired Shields, Speedreader,
//! Bookmark toggle, Light/Dark/System theme switcher, and `⋮` main menu.

use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Entry, MenuButton, Orientation};

pub struct ToolbarWidgets {
    pub container: GtkBox,
    pub back_btn: Button,
    pub forward_btn: Button,
    pub reload_btn: Button,
    pub home_btn: Button,
    pub address_bar: Entry,
    pub media_btn: MenuButton,
    pub reader_btn: Button,
    pub bookmark_btn: Button,
    pub shield_btn: Button,
    pub theme_btn: Button,
    pub menu_btn: MenuButton,
}

pub fn build_toolbar(address_bar: Entry) -> ToolbarWidgets {
    let container = GtkBox::new(Orientation::Horizontal, 4);
    container.style_context().add_class("lightning-toolbar");

    let back_btn = Button::with_label("←");
    back_btn.set_tooltip_text(Some("Back"));
    let forward_btn = Button::with_label("→");
    forward_btn.set_tooltip_text(Some("Forward"));
    let reload_btn = Button::with_label("↻");
    reload_btn.set_tooltip_text(Some("Reload (Ctrl+R / F5)"));
    let home_btn = Button::with_label("⌂");
    home_btn.set_tooltip_text(Some("Home (about:home)"));

    let media_btn = MenuButton::new();
    media_btn.set_label("🎵");
    media_btn.set_tooltip_text(Some("Music / Media Controls (YouTube, Audio, PiP, Speed)"));
    let reader_btn = Button::with_label("📖");
    reader_btn.set_tooltip_text(Some("Toggle Speedreader Mode"));
    let bookmark_btn = Button::with_label("☆");
    bookmark_btn.set_tooltip_text(Some("Toggle Bookmark (Ctrl+D)"));
    let shield_btn = Button::with_label("🛡 Standard");
    shield_btn.set_tooltip_text(Some("LIGHTNING Shields: Standard / Aggressive / Off"));
    shield_btn.style_context().add_class("lightning-shield-on");
    let theme_btn = Button::with_label("◐");
    theme_btn.set_tooltip_text(Some("Cycle Theme: System / Light / Dark"));
    let menu_btn = MenuButton::new();
    menu_btn.set_label("⋮");
    menu_btn.set_tooltip_text(Some(
        "Menu (History, Bookmarks, Downloads, Cookies, Settings)",
    ));

    container.pack_start(&back_btn, false, false, 0);
    container.pack_start(&forward_btn, false, false, 0);
    container.pack_start(&reload_btn, false, false, 0);
    container.pack_start(&home_btn, false, false, 0);
    container.pack_start(&address_bar, true, true, 4);
    container.pack_start(&media_btn, false, false, 0);
    container.pack_start(&reader_btn, false, false, 0);
    container.pack_start(&bookmark_btn, false, false, 0);
    container.pack_start(&shield_btn, false, false, 0);
    container.pack_start(&theme_btn, false, false, 0);
    container.pack_start(&menu_btn, false, false, 0);

    ToolbarWidgets {
        container,
        back_btn,
        forward_btn,
        reload_btn,
        home_btn,
        address_bar,
        media_btn,
        reader_btn,
        bookmark_btn,
        shield_btn,
        theme_btn,
        menu_btn,
    }
}
