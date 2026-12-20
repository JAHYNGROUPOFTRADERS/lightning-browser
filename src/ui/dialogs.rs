//! Native GTK3 dialogs for the `⋮` Three-Dots Menu:
//! - History (`Ctrl+H`)
//! - Bookmarks (`Ctrl+Shift+B`)
//! - Downloads (`Ctrl+J`)
//! - Cookies & Clear Browsing Data (`Ctrl+Shift+Del`)
//! - Settings (Search, Home URL, Mode, Theme, Shields, Auto-Sleep, Intel GPU)
//! - About & Live PSS Memory Breakdown

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{
    ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Dialog, DialogFlags,
    Entry, Grid, Label, ListBox, Orientation, ResponseType, ScrolledWindow,
};
use webkit2gtk::{WebContext, WebContextExt, WebsiteDataManagerExtManual, WebsiteDataTypes};

use crate::config::{Config, OperatingMode, SearchProvider, Theme};
use crate::performance::memory::sample_self_tree;
use crate::storage::bookmarks::BookmarkStore;
use crate::storage::history::HistoryStore;

type RedrawCallback = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

/// Tracked in-session download entry.
#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub filename: String,
    pub path: PathBuf,
    pub status: String,
}

/// Opens the searchable History dialog.
pub fn show_history_dialog<FOpen>(
    parent: &ApplicationWindow,
    history: Rc<RefCell<HistoryStore>>,
    history_path: PathBuf,
    on_open: FOpen,
) where
    FOpen: Fn(String) + Clone + 'static,
{
    let dialog = Dialog::with_buttons(
        Some("History — LIGHTNING Browser"),
        Some(parent),
        DialogFlags::MODAL,
        &[("Close", ResponseType::Close)],
    );
    dialog.set_default_size(600, 420);

    let area = dialog.content_area();
    area.set_spacing(6);
    area.set_margin(10);

    let top = GtkBox::new(Orientation::Horizontal, 6);
    let search = Entry::new();
    search.set_placeholder_text(Some("Filter history..."));
    search.set_hexpand(true);
    let clear_btn = Button::with_label("Clear All History");
    top.pack_start(&search, true, true, 0);
    top.pack_start(&clear_btn, false, false, 0);
    area.pack_start(&top, false, false, 0);

    let list = ListBox::new();
    let scroller = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroller.set_vexpand(true);
    scroller.add(&list);
    area.pack_start(&scroller, true, true, 0);

    let populate = {
        let list = list.clone();
        let history = history.clone();
        let dialog_ref = dialog.clone();
        let on_open = on_open.clone();
        Rc::new(move |filter: &str| {
            for child in list.children() {
                list.remove(&child);
            }
            let f = filter.to_ascii_lowercase();
            let guard = history.borrow();
            if guard.entries.is_empty() {
                let empty = Label::new(Some("No browsing history yet."));
                empty.set_margin(16);
                list.add(&empty);
            } else {
                for entry in guard.entries.iter().take(120) {
                    if !f.is_empty()
                        && !entry.url.to_ascii_lowercase().contains(&f)
                        && !entry.title.to_ascii_lowercase().contains(&f)
                    {
                        continue;
                    }
                    let row = GtkBox::new(Orientation::Horizontal, 8);
                    row.set_margin(4);
                    let title = if entry.title.is_empty() {
                        &entry.url
                    } else {
                        &entry.title
                    };
                    let lbl = Label::new(Some(&format!("{title}\n{}", entry.url)));
                    lbl.set_xalign(0.0);
                    lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    lbl.set_hexpand(true);
                    let open_btn = Button::with_label("Open");
                    let url = entry.url.clone();
                    let cb = on_open.clone();
                    let dlg = dialog_ref.clone();
                    open_btn.connect_clicked(move |_| {
                        cb(url.clone());
                        dlg.close();
                    });
                    row.pack_start(&lbl, true, true, 0);
                    row.pack_start(&open_btn, false, false, 0);
                    list.add(&row);
                }
            }
            list.show_all();
        })
    };

    populate("");

    {
        let pop = populate.clone();
        search.connect_changed(move |e| pop(&e.text()));
    }
    {
        let hist = history.clone();
        let hpath = history_path.clone();
        let pop = populate.clone();
        clear_btn.connect_clicked(move |_| {
            hist.borrow_mut().clear();
            let _ = hist.borrow().save(&hpath);
            pop("");
        });
    }

    dialog.show_all();
    dialog.run();
    dialog.close();
}

/// Opens the Bookmarks Manager dialog.
pub fn show_bookmarks_dialog<FOpen>(
    parent: &ApplicationWindow,
    bookmarks: Rc<RefCell<BookmarkStore>>,
    bookmarks_path: PathBuf,
    on_open: FOpen,
) where
    FOpen: Fn(String) + Clone + 'static,
{
    let dialog = Dialog::with_buttons(
        Some("Bookmarks — LIGHTNING Browser"),
        Some(parent),
        DialogFlags::MODAL,
        &[("Close", ResponseType::Close)],
    );
    dialog.set_default_size(580, 380);

    let area = dialog.content_area();
    area.set_spacing(6);
    area.set_margin(10);

    let list = ListBox::new();
    let scroller = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroller.set_vexpand(true);
    scroller.add(&list);
    area.pack_start(&scroller, true, true, 0);

    let redraw: RedrawCallback = Rc::new(RefCell::new(None));
    let drawer: Rc<dyn Fn()> = {
        let list = list.clone();
        let bookmarks = bookmarks.clone();
        let bpath = bookmarks_path.clone();
        let dialog_ref = dialog.clone();
        let redraw_slot = redraw.clone();
        Rc::new(move || {
            for child in list.children() {
                list.remove(&child);
            }
            let guard = bookmarks.borrow();
            if guard.items.is_empty() {
                let empty = Label::new(Some("No bookmarks saved yet. Press Ctrl+D on any page."));
                empty.set_margin(16);
                list.add(&empty);
            } else {
                for bm in &guard.items {
                    let row = GtkBox::new(Orientation::Horizontal, 8);
                    row.set_margin(4);
                    let title = if bm.title.is_empty() {
                        &bm.url
                    } else {
                        &bm.title
                    };
                    let lbl = Label::new(Some(&format!("{title}\n{}", bm.url)));
                    lbl.set_xalign(0.0);
                    lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    lbl.set_hexpand(true);

                    let open_btn = Button::with_label("Open");
                    let url_open = bm.url.clone();
                    let cb = on_open.clone();
                    let dlg = dialog_ref.clone();
                    open_btn.connect_clicked(move |_| {
                        cb(url_open.clone());
                        dlg.close();
                    });

                    let del_btn = Button::with_label("Delete");
                    let url_del = bm.url.clone();
                    let bmarks_del = bookmarks.clone();
                    let bpath_del = bpath.clone();
                    let r_slot = redraw_slot.clone();
                    del_btn.connect_clicked(move |_| {
                        bmarks_del.borrow_mut().items.retain(|b| b.url != url_del);
                        let _ = bmarks_del.borrow().save(&bpath_del);
                        if let Some(f) = r_slot.borrow().as_ref() {
                            f();
                        }
                    });

                    row.pack_start(&lbl, true, true, 0);
                    row.pack_start(&open_btn, false, false, 0);
                    row.pack_start(&del_btn, false, false, 0);
                    list.add(&row);
                }
            }
            list.show_all();
        })
    };
    *redraw.borrow_mut() = Some(drawer.clone());
    drawer();

    dialog.show_all();
    dialog.run();
    dialog.close();
}

/// Opens the Downloads Manager dialog showing in-session tracked files.
pub fn show_downloads_dialog(
    parent: &ApplicationWindow,
    downloads: Rc<RefCell<Vec<DownloadItem>>>,
) {
    let dialog = Dialog::with_buttons(
        Some("Downloads — LIGHTNING Browser"),
        Some(parent),
        DialogFlags::MODAL,
        &[("Close", ResponseType::Close)],
    );
    dialog.set_default_size(540, 320);

    let area = dialog.content_area();
    area.set_spacing(6);
    area.set_margin(10);

    let open_dir_btn = Button::with_label("Open Downloads Folder");
    open_dir_btn.set_halign(gtk::Align::Start);
    open_dir_btn.connect_clicked(|_| {
        if let Some(dir) = dirs::download_dir() {
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    });
    area.pack_start(&open_dir_btn, false, false, 0);

    let list = ListBox::new();
    let scroller = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroller.set_vexpand(true);
    scroller.add(&list);
    area.pack_start(&scroller, true, true, 0);

    let guard = downloads.borrow();
    if guard.is_empty() {
        let empty = Label::new(Some("No downloads in this session yet."));
        empty.set_margin(16);
        list.add(&empty);
    } else {
        for item in guard.iter().rev() {
            let lbl = Label::new(Some(&format!(
                "{} — {}\n{}",
                item.filename,
                item.status,
                item.path.display()
            )));
            lbl.set_xalign(0.0);
            lbl.set_margin(6);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            list.add(&lbl);
        }
    }

    dialog.show_all();
    dialog.run();
    dialog.close();
}

/// Opens the Cookies & Clear Browsing Data dialog.
pub fn show_clear_data_dialog(
    parent: &ApplicationWindow,
    web_context: &WebContext,
    history: Rc<RefCell<HistoryStore>>,
    history_path: PathBuf,
) {
    let dialog = Dialog::with_buttons(
        Some("Cookies & Clear Browsing Data"),
        Some(parent),
        DialogFlags::MODAL,
        &[
            ("Cancel", ResponseType::Cancel),
            ("Clear Selected Data", ResponseType::Accept),
        ],
    );
    dialog.set_default_size(420, 240);

    let area = dialog.content_area();
    area.set_spacing(8);
    area.set_margin(12);

    let chk_cookies = CheckButton::with_label("Cookies & Site Data");
    chk_cookies.set_active(true);
    let chk_cache = CheckButton::with_label("Cached Images & Files");
    chk_cache.set_active(true);
    let chk_storage = CheckButton::with_label("Local Storage & IndexedDB");
    chk_storage.set_active(false);
    let chk_history = CheckButton::with_label("Browsing History");
    chk_history.set_active(true);

    area.pack_start(&chk_cookies, false, false, 0);
    area.pack_start(&chk_cache, false, false, 0);
    area.pack_start(&chk_storage, false, false, 0);
    area.pack_start(&chk_history, false, false, 0);

    dialog.show_all();
    if dialog.run() == ResponseType::Accept {
        let mut types = WebsiteDataTypes::empty();
        if chk_cookies.is_active() {
            types |= WebsiteDataTypes::COOKIES;
        }
        if chk_cache.is_active() {
            types |= WebsiteDataTypes::DISK_CACHE | WebsiteDataTypes::MEMORY_CACHE;
        }
        if chk_storage.is_active() {
            types |= WebsiteDataTypes::LOCAL_STORAGE | WebsiteDataTypes::INDEXEDDB_DATABASES;
        }
        if !types.is_empty() {
            if let Some(mgr) = web_context.website_data_manager() {
                mgr.clear(
                    types,
                    glib::TimeSpan::from_seconds(0),
                    None::<&gio::Cancellable>,
                    |_| {},
                );
            }
        }
        if chk_history.is_active() {
            history.borrow_mut().clear();
            let _ = history.borrow().save(&history_path);
        }
    }
    dialog.close();
}

/// Opens the Settings dialog and applies saved changes via `on_apply`.
pub fn show_settings_dialog<FApply>(
    parent: &ApplicationWindow,
    config: Rc<RefCell<Config>>,
    on_apply: FApply,
) where
    FApply: Fn(&Config),
{
    let dialog = Dialog::with_buttons(
        Some("Settings — LIGHTNING Browser"),
        Some(parent),
        DialogFlags::MODAL,
        &[
            ("Cancel", ResponseType::Cancel),
            ("Save & Apply", ResponseType::Accept),
        ],
    );
    dialog.set_default_size(500, 380);

    let area = dialog.content_area();
    area.set_margin(12);

    let grid = Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(12);

    let cfg = config.borrow().clone();

    let home_lbl = Label::new(Some("Home URL:"));
    home_lbl.set_xalign(0.0);
    let home_entry = Entry::new();
    home_entry.set_text(&cfg.home_url);
    home_entry.set_hexpand(true);
    grid.attach(&home_lbl, 0, 0, 1, 1);
    grid.attach(&home_entry, 1, 0, 1, 1);

    let search_lbl = Label::new(Some("Search Provider:"));
    search_lbl.set_xalign(0.0);
    let search_combo = ComboBoxText::new();
    search_combo.append(Some("ddg"), "DuckDuckGo");
    search_combo.append(Some("startpage"), "Startpage");
    search_combo.append(Some("brave"), "Brave Search");
    search_combo.set_active_id(Some(match cfg.search_provider {
        SearchProvider::DuckDuckGo => "ddg",
        SearchProvider::Startpage => "startpage",
        SearchProvider::BraveSearch => "brave",
    }));
    grid.attach(&search_lbl, 0, 1, 1, 1);
    grid.attach(&search_combo, 1, 1, 1, 1);

    let mode_lbl = Label::new(Some("Operating Mode:"));
    mode_lbl.set_xalign(0.0);
    let mode_combo = ComboBoxText::new();
    mode_combo.append(Some("ultra"), "Ultra-Light (1 Live WebView)");
    mode_combo.append(Some("balanced"), "Balanced (2 Live WebViews)");
    mode_combo.append(Some("perf"), "Performance (4 Live WebViews)");
    mode_combo.set_active_id(Some(match cfg.operating_mode {
        OperatingMode::UltraLight => "ultra",
        OperatingMode::Balanced => "balanced",
        OperatingMode::Performance => "perf",
    }));
    grid.attach(&mode_lbl, 0, 2, 1, 1);
    grid.attach(&mode_combo, 1, 2, 1, 1);

    let theme_lbl = Label::new(Some("Theme:"));
    theme_lbl.set_xalign(0.0);
    let theme_combo = ComboBoxText::new();
    theme_combo.append(Some("system"), "System (XFCE)");
    theme_combo.append(Some("light"), "Light");
    theme_combo.append(Some("dark"), "Dark");
    theme_combo.set_active_id(Some(match cfg.theme {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }));
    grid.attach(&theme_lbl, 0, 3, 1, 1);
    grid.attach(&theme_combo, 1, 3, 1, 1);

    let chk_adblock = CheckButton::with_label("Ad & Tracker Blocking (Shields)");
    chk_adblock.set_active(cfg.adblock_enabled);
    grid.attach(&chk_adblock, 0, 4, 2, 1);

    let chk_https = CheckButton::with_label("HTTPS Auto-Upgrade (public sites)");
    chk_https.set_active(cfg.https_upgrade);
    grid.attach(&chk_https, 0, 5, 2, 1);

    let chk_params = CheckButton::with_label("Strip Tracking Params (utm_*, fbclid, gclid)");
    chk_params.set_active(cfg.strip_tracking_params);
    grid.attach(&chk_params, 0, 6, 2, 1);

    let chk_sleep = CheckButton::with_label("Auto-Sleep Idle Background Tabs");
    chk_sleep.set_active(cfg.auto_sleep_enabled);
    grid.attach(&chk_sleep, 0, 7, 2, 1);

    let chk_gpu = CheckButton::with_label("Intel GPU Compatibility Mode (takes effect on restart)");
    chk_gpu.set_active(cfg.disable_gpu_compositing);
    grid.attach(&chk_gpu, 0, 8, 2, 1);

    area.add(&grid);
    dialog.show_all();

    if dialog.run() == ResponseType::Accept {
        let mut updated = config.borrow().clone();
        let home_text = home_entry.text().to_string();
        if !home_text.trim().is_empty() {
            updated.home_url = home_text.trim().to_string();
        }
        updated.search_provider = match search_combo.active_id().as_deref() {
            Some("startpage") => SearchProvider::Startpage,
            Some("brave") => SearchProvider::BraveSearch,
            _ => SearchProvider::DuckDuckGo,
        };
        updated.operating_mode = match mode_combo.active_id().as_deref() {
            Some("balanced") => OperatingMode::Balanced,
            Some("perf") => OperatingMode::Performance,
            _ => OperatingMode::UltraLight,
        };
        updated.theme = match theme_combo.active_id().as_deref() {
            Some("light") => Theme::Light,
            Some("dark") => Theme::Dark,
            _ => Theme::System,
        };
        updated.adblock_enabled = chk_adblock.is_active();
        updated.https_upgrade = chk_https.is_active();
        updated.strip_tracking_params = chk_params.is_active();
        updated.auto_sleep_enabled = chk_sleep.is_active();
        updated.disable_gpu_compositing = chk_gpu.is_active();
        let updated = updated.sanitized();
        let _ = updated.save_to(&Config::default_path());
        *config.borrow_mut() = updated.clone();
        on_apply(&updated);
    }

    dialog.close();
}

/// Opens the About & Live PSS Memory Breakdown dialog.
pub fn show_about_memory_dialog(
    parent: &ApplicationWindow,
    tab_count: usize,
    live_tabs: usize,
    rule_count: usize,
    mode_name: &str,
) {
    let mem = sample_self_tree();
    let dialog = Dialog::with_buttons(
        Some("About & Memory — LIGHTNING Browser"),
        Some(parent),
        DialogFlags::MODAL,
        &[("Close", ResponseType::Close)],
    );
    dialog.set_default_size(460, 260);

    let area = dialog.content_area();
    area.set_margin(16);
    area.set_spacing(8);

    let text = format!(
        "⚡ LIGHTNING Browser v{}\n\"Less RAM. Less Noise. More Web.\"\n\n\
         Operating Mode : {mode_name}\n\
         Tabs           : {tab_count} total ({live_tabs} live WebView)\n\
         Privacy Rules  : {rule_count} active domains\n\n\
         Process Memory (honest /proc/PID/smaps_rollup):\n\
         • Main Process PSS   : {:.2} MiB (RSS {:.2} MiB)\n\
         • WebKit Helpers PSS : {:.2} MiB (RSS {:.2} MiB)\n\
         • Total Process Tree : {:.2} MiB across {} process(es)",
        env!("CARGO_PKG_VERSION"),
        mem.main_pss_mib(),
        mem.main_rss_kib as f64 / 1024.0,
        mem.children_pss_kib as f64 / 1024.0,
        mem.children_rss_kib as f64 / 1024.0,
        mem.total_pss_mib(),
        mem.process_count
    );

    let lbl = Label::new(Some(&text));
    lbl.set_xalign(0.0);
    area.add(&lbl);

    dialog.show_all();
    dialog.run();
    dialog.close();
}
