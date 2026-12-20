//! Main browser window wiring GTK3 UI, single-live-WebView tab lifecycle,
//! Brave-inspired Shields (HTTPS upgrade + param strip + WebKit content rules),
//! Speedreader mode, Find-in-Page, Bookmarks, History, Zoom, PSS status bar,
//! and Light/Dark/System themes.

use std::cell::RefCell;
use std::rc::Rc;

use gdk::keys::constants as keys;
use gdk::ModifierType;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Entry, Label, Orientation,
    ProgressBar,
};
use webkit2gtk::{FindControllerExt, UserContentManager, WebViewExt};

use crate::browser::engine::{
    build_web_context, create_webview, error_page_html, sync_content_filters, SharedWebView,
};
use crate::browser::navigation::resolve_input;
use crate::browser::tabs::TabManager;
use crate::config::{Config, Theme};
use crate::performance::memory::sample_self_tree;
use crate::performance::sleeping_tabs::{sweep_idle_tabs, MONITOR_INTERVAL_SECS};
use crate::privacy::allowlist::Allowlist;
use crate::privacy::blocker::PrivacyBlocker;
use crate::privacy::shields::{ShieldMode, ShieldsManager};
use crate::privacy::speedreader::speedreader_toggle_script;
use crate::storage::bookmarks::BookmarkStore;
use crate::storage::history::HistoryStore;
use crate::storage::sessions::{load_session, save_session};
use crate::ui::address_bar::build_address_bar;
use crate::ui::tab_bar::refresh_tab_bar;
use crate::ui::theme::apply_theme;
use crate::ui::toolbar::build_toolbar;

type RedrawCallback = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

pub struct BrowserWindow;

impl BrowserWindow {
    pub fn build_and_present(app: &Application, initial_config: Config) {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("LIGHTNING Browser")
            .default_width(1200)
            .default_height(700)
            .build();

        let css_provider = CssProvider::new();
        apply_theme(initial_config.theme, &css_provider);

        let web_context = build_web_context(initial_config.operating_mode);
        let ucm = UserContentManager::new();

        let blocker = Rc::new(RefCell::new(PrivacyBlocker::new(
            initial_config.adblock_enabled,
            initial_config.block_third_party_trackers,
            Allowlist::from_domains(&initial_config.allowlist),
        )));
        sync_content_filters(&ucm, &blocker.borrow());

        let shields = Rc::new(RefCell::new(ShieldsManager::new(
            if initial_config.adblock_enabled {
                ShieldMode::Standard
            } else {
                ShieldMode::Off
            },
            initial_config.https_upgrade,
            initial_config.strip_tracking_params,
        )));

        let data_dir = Config::data_dir();
        let session_path = data_dir.join("session.toml");
        let history_path = data_dir.join("history.toml");
        let bookmarks_path = data_dir.join("bookmarks.toml");

        let history = Rc::new(RefCell::new(
            HistoryStore::load(&history_path).unwrap_or_default(),
        ));
        let bookmarks = Rc::new(RefCell::new(
            BookmarkStore::load(&bookmarks_path).unwrap_or_default(),
        ));

        let tabs = Rc::new(RefCell::new(TabManager::new(
            initial_config.operating_mode,
            initial_config.default_zoom,
        )));

        if initial_config.restore_session {
            if let Ok(snap) = load_session(&session_path) {
                if !snap.tabs.is_empty() {
                    tabs.borrow_mut().restore_snapshot(snap);
                }
            }
        }
        if tabs.borrow().is_empty() {
            tabs.borrow_mut()
                .open_tab(initial_config.home_url.clone(), true);
        }

        let config = Rc::new(RefCell::new(initial_config));
        let webview_slot: SharedWebView = Rc::new(RefCell::new(None));

        let root = GtkBox::new(Orientation::Vertical, 0);
        let tab_bar = GtkBox::new(Orientation::Horizontal, 2);
        tab_bar.style_context().add_class("lightning-tabbar");

        let address_bar = build_address_bar();
        let toolbar = build_toolbar(address_bar.clone());

        let progress = ProgressBar::new();
        progress.set_visible(false);

        // Compact Find-in-Page bar (hidden until Ctrl+F).
        let find_bar = GtkBox::new(Orientation::Horizontal, 4);
        find_bar.style_context().add_class("lightning-toolbar");
        let find_entry = Entry::new();
        find_entry.set_placeholder_text(Some("Find in page..."));
        find_entry.set_hexpand(true);
        let find_prev = Button::with_label("↑");
        let find_next = Button::with_label("↓");
        let find_close = Button::with_label("×");
        find_bar.pack_start(&find_entry, true, true, 2);
        find_bar.pack_start(&find_prev, false, false, 0);
        find_bar.pack_start(&find_next, false, false, 0);
        find_bar.pack_start(&find_close, false, false, 0);
        find_bar.set_no_show_all(true);
        find_bar.set_visible(false);

        let web_container = GtkBox::new(Orientation::Vertical, 0);
        web_container.set_vexpand(true);
        web_container.set_hexpand(true);

        let status_label = Label::new(Some("Ultra-Light Mode • Shields On • Ready"));
        status_label.set_halign(gtk::Align::Start);
        status_label.style_context().add_class("lightning-status");

        root.pack_start(&tab_bar, false, false, 0);
        root.pack_start(&toolbar.container, false, false, 0);
        root.pack_start(&progress, false, false, 0);
        root.pack_start(&find_bar, false, false, 0);
        root.pack_start(&web_container, true, true, 0);
        root.pack_start(&status_label, false, false, 0);
        window.add(&root);

        let redraw_tabs: RedrawCallback = Rc::new(RefCell::new(None));

        let bookmark_btn_ref = toolbar.bookmark_btn.clone();
        let bookmarks_ref = bookmarks.clone();
        let update_bookmark_star = Rc::new(move |url: &str| {
            let saved = bookmarks_ref.borrow().contains(url);
            bookmark_btn_ref.set_label(if saved { "★" } else { "☆" });
        });

        // Helper closure to destroy old WebView and mount a fresh one for the active tab.
        let mount_active = {
            let web_container = web_container.clone();
            let webview_slot = webview_slot.clone();
            let web_context = web_context.clone();
            let ucm = ucm.clone();
            let tabs = tabs.clone();
            let address_bar = address_bar.clone();
            let progress = progress.clone();
            let config = config.clone();
            let redraw_tabs = redraw_tabs.clone();
            let history = history.clone();
            let update_star = update_bookmark_star.clone();

            Rc::new(move || {
                for child in web_container.children() {
                    web_container.remove(&child);
                }
                *webview_slot.borrow_mut() = None;

                let (tab_id, url, zoom) = {
                    let guard = tabs.borrow();
                    let Some(active) = guard.active_tab() else {
                        return;
                    };
                    (active.id, active.url.clone(), active.zoom_level)
                };

                let wv = create_webview(&web_context, &ucm, zoom);
                address_bar.set_text(&url);
                update_star(&url);

                let tabs_t = tabs.clone();
                let addr_t = address_bar.clone();
                let hist_t = history.clone();
                let star_t = update_star.clone();
                wv.connect_uri_notify(move |view| {
                    if let Some(u) = view.uri() {
                        let s = u.to_string();
                        addr_t.set_text(&s);
                        star_t(&s);
                        let title = view.title().map(|t| t.to_string()).unwrap_or_default();
                        hist_t.borrow_mut().record(s.clone(), title);
                        if let Some(tab) = tabs_t.borrow_mut().get_mut(tab_id) {
                            tab.url = s;
                        }
                    }
                });

                let prog = progress.clone();
                wv.connect_estimated_load_progress_notify(move |view| {
                    let p = view.estimated_load_progress();
                    prog.set_fraction(p);
                    prog.set_visible(p < 1.0);
                });

                let tabs_err = tabs.clone();
                let cfg_err = config.clone();
                wv.connect_load_failed(move |view, _, failed_uri, err| {
                    let msg = err.message().to_string();
                    tabs_err.borrow_mut().mark_error(tab_id, msg.clone());
                    let dark = cfg_err.borrow().theme == Theme::Dark;
                    let html = error_page_html(failed_uri, &msg, dark);
                    view.load_html(&html, Some(failed_uri));
                    true
                });

                let tabs_ok = tabs.clone();
                let redraw_ok = redraw_tabs.clone();
                wv.connect_title_notify(move |view| {
                    if let Some(t) = view.title() {
                        tabs_ok
                            .borrow_mut()
                            .mark_loaded(tab_id, None, Some(t.to_string()));
                        if let Some(f) = redraw_ok.borrow().as_ref() {
                            f();
                        }
                    }
                });

                wv.load_uri(&url);
                web_container.pack_start(&wv, true, true, 0);
                wv.show();
                *webview_slot.borrow_mut() = Some(wv);
            })
        };

        // Tab bar redraw closure.
        {
            let redraw_slot = redraw_tabs.clone();
            let tabs_c = tabs.clone();
            let tab_bar_c = tab_bar.clone();
            let mount_c = mount_active.clone();
            let cfg_c = config.clone();
            let drawer: Rc<dyn Fn()> = Rc::new(move || {
                let redraw_inner = redraw_slot.clone();
                let tabs_sel = tabs_c.clone();
                let mount_sel = mount_c.clone();
                let tabs_cls = tabs_c.clone();
                let mount_cls = mount_c.clone();
                let cfg_cls = cfg_c.clone();
                let redraw_inner_2 = redraw_slot.clone();

                let tabs_new = tabs_c.clone();
                let mount_new = mount_c.clone();
                let cfg_new = cfg_c.clone();
                let redraw_inner_3 = redraw_slot.clone();

                refresh_tab_bar(
                    &tab_bar_c,
                    &tabs_c.borrow(),
                    move |id| {
                        let _ = tabs_sel.borrow_mut().switch_to(id);
                        mount_sel();
                        if let Some(f) = redraw_inner.borrow().as_ref() {
                            f();
                        }
                    },
                    move |id| {
                        let home = cfg_cls.borrow().home_url.clone();
                        let _ = tabs_cls.borrow_mut().close_tab(id, &home);
                        mount_cls();
                        if let Some(f) = redraw_inner_2.borrow().as_ref() {
                            f();
                        }
                    },
                    move || {
                        let home = cfg_new.borrow().home_url.clone();
                        let _ = tabs_new.borrow_mut().open_tab(home, true);
                        mount_new();
                        if let Some(f) = redraw_inner_3.borrow().as_ref() {
                            f();
                        }
                    },
                );
            });
            *redraw_tabs.borrow_mut() = Some(drawer);
        }

        // Address bar navigation with Brave-inspired HTTPS upgrade + tracking param stripping.
        {
            let webview_slot = webview_slot.clone();
            let config = config.clone();
            let shields = shields.clone();
            toolbar.address_bar.connect_activate(move |entry| {
                let raw = entry.text().to_string();
                let provider = config.borrow().search_provider;
                if let Ok(resolved) = resolve_input(&raw, provider) {
                    let cleaned = shields.borrow().clean_url(&resolved);
                    if let Some(wv) = webview_slot.borrow().as_ref() {
                        wv.load_uri(&cleaned);
                    }
                }
            });
        }

        // Back / Forward / Reload / Home.
        {
            let slot = webview_slot.clone();
            toolbar.back_btn.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.go_back();
                }
            });
            let slot = webview_slot.clone();
            toolbar.forward_btn.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.go_forward();
                }
            });
            let slot = webview_slot.clone();
            toolbar.reload_btn.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.reload();
                }
            });
            let slot = webview_slot.clone();
            let cfg = config.clone();
            toolbar.home_btn.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.load_uri(&cfg.borrow().home_url);
                }
            });
        }

        // Speedreader toggle button.
        {
            let slot = webview_slot.clone();
            let cfg = config.clone();
            toolbar.reader_btn.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    let dark = cfg.borrow().theme == Theme::Dark;
                    let js = speedreader_toggle_script(dark);
                    wv.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
                }
            });
        }

        // Bookmark toggle button.
        let toggle_bookmark = {
            let slot = webview_slot.clone();
            let bmarks = bookmarks.clone();
            let bpath = bookmarks_path.clone();
            let star = update_bookmark_star.clone();
            Rc::new(move || {
                if let Some(wv) = slot.borrow().as_ref() {
                    if let Some(uri) = wv.uri() {
                        let url = uri.to_string();
                        let title = wv.title().map(|t| t.to_string()).unwrap_or_default();
                        bmarks.borrow_mut().toggle(url.clone(), title);
                        let _ = bmarks.borrow().save(&bpath);
                        star(&url);
                    }
                }
            })
        };
        {
            let tb = toggle_bookmark.clone();
            toolbar.bookmark_btn.connect_clicked(move |_| tb());
        }

        // Brave-inspired Shields toggle.
        {
            let blocker = blocker.clone();
            let shields = shields.clone();
            let ucm = ucm.clone();
            let cfg = config.clone();
            let slot = webview_slot.clone();
            let btn = toolbar.shield_btn.clone();
            toolbar.shield_btn.connect_clicked(move |_| {
                let next_mode = shields.borrow().global_mode.next();
                shields.borrow_mut().global_mode = next_mode;
                let enabled = next_mode.blocks_content();
                blocker.borrow_mut().set_enabled(enabled);
                cfg.borrow_mut().adblock_enabled = enabled;
                let _ = cfg.borrow().save_to(&Config::default_path());
                sync_content_filters(&ucm, &blocker.borrow());
                btn.set_label(&format!("🛡 {}", next_mode.display_name()));
                let ctx = btn.style_context();
                if enabled {
                    ctx.remove_class("lightning-shield-off");
                    ctx.add_class("lightning-shield-on");
                } else {
                    ctx.remove_class("lightning-shield-on");
                    ctx.add_class("lightning-shield-off");
                }
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.reload();
                }
            });
        }

        // Theme cycle button (System -> Light -> Dark).
        {
            let cfg = config.clone();
            let provider = css_provider.clone();
            toolbar.theme_btn.connect_clicked(move |_| {
                let next = cfg.borrow().theme.next();
                cfg.borrow_mut().theme = next;
                let _ = cfg.borrow().save_to(&Config::default_path());
                apply_theme(next, &provider);
            });
        }

        // New tab button.
        {
            let tabs_n = tabs.clone();
            let cfg_n = config.clone();
            let mount_n = mount_active.clone();
            let redraw_n = redraw_tabs.clone();
            toolbar.new_tab_btn.connect_clicked(move |_| {
                let url = cfg_n.borrow().home_url.clone();
                let _ = tabs_n.borrow_mut().open_tab(url, true);
                mount_n();
                if let Some(f) = redraw_n.borrow().as_ref() {
                    f();
                }
            });
        }

        // Find-in-page wiring.
        {
            let slot = webview_slot.clone();
            find_entry.connect_changed(move |entry| {
                let text = entry.text().to_string();
                if let Some(wv) = slot.borrow().as_ref() {
                    if let Some(fc) = wv.find_controller() {
                        if text.is_empty() {
                            fc.search_finish();
                        } else {
                            fc.search(&text, 1, 100);
                        }
                    }
                }
            });
            let slot = webview_slot.clone();
            find_next.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    if let Some(fc) = wv.find_controller() {
                        fc.search_next();
                    }
                }
            });
            let slot = webview_slot.clone();
            find_prev.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    if let Some(fc) = wv.find_controller() {
                        fc.search_previous();
                    }
                }
            });
            let fb = find_bar.clone();
            let slot = webview_slot.clone();
            find_close.connect_clicked(move |_| {
                fb.set_visible(false);
                if let Some(wv) = slot.borrow().as_ref() {
                    if let Some(fc) = wv.find_controller() {
                        fc.search_finish();
                    }
                }
            });
        }

        // Keyboard shortcuts: Ctrl+T, Ctrl+W, Ctrl+L, Ctrl+R, Ctrl+D, Ctrl+F, Ctrl+±/0, Escape.
        {
            let tabs_k = tabs.clone();
            let cfg_k = config.clone();
            let mount_k = mount_active.clone();
            let redraw_k = redraw_tabs.clone();
            let addr_k = address_bar.clone();
            let slot_k = webview_slot.clone();
            let fb_k = find_bar.clone();
            let fe_k = find_entry.clone();
            let tb_k = toggle_bookmark.clone();
            window.connect_key_press_event(move |_, ev| {
                let key = ev.keyval();
                if key == keys::Escape && fb_k.is_visible() {
                    fb_k.set_visible(false);
                    if let Some(wv) = slot_k.borrow().as_ref() {
                        if let Some(fc) = wv.find_controller() {
                            fc.search_finish();
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if !ev.state().contains(ModifierType::CONTROL_MASK) {
                    return glib::Propagation::Proceed;
                }
                match key {
                    keys::l | keys::L => {
                        addr_k.grab_focus();
                        addr_k.select_region(0, -1);
                        glib::Propagation::Stop
                    }
                    keys::t | keys::T => {
                        let url = cfg_k.borrow().home_url.clone();
                        let _ = tabs_k.borrow_mut().open_tab(url, true);
                        mount_k();
                        if let Some(f) = redraw_k.borrow().as_ref() {
                            f();
                        }
                        glib::Propagation::Stop
                    }
                    keys::w | keys::W => {
                        if let Some(id) = tabs_k.borrow().active_id() {
                            let home = cfg_k.borrow().home_url.clone();
                            let _ = tabs_k.borrow_mut().close_tab(id, &home);
                            mount_k();
                            if let Some(f) = redraw_k.borrow().as_ref() {
                                f();
                            }
                        }
                        glib::Propagation::Stop
                    }
                    keys::r | keys::R => {
                        if let Some(wv) = slot_k.borrow().as_ref() {
                            wv.reload();
                        }
                        glib::Propagation::Stop
                    }
                    keys::d | keys::D => {
                        tb_k();
                        glib::Propagation::Stop
                    }
                    keys::f | keys::F => {
                        fb_k.set_visible(true);
                        fb_k.show_all();
                        fe_k.grab_focus();
                        glib::Propagation::Stop
                    }
                    keys::plus | keys::equal => {
                        if let Some(wv) = slot_k.borrow().as_ref() {
                            let z = (wv.zoom_level() + 0.1).clamp(0.5, 3.0);
                            wv.set_zoom_level(z);
                        }
                        glib::Propagation::Stop
                    }
                    keys::minus => {
                        if let Some(wv) = slot_k.borrow().as_ref() {
                            let z = (wv.zoom_level() - 0.1).clamp(0.5, 3.0);
                            wv.set_zoom_level(z);
                        }
                        glib::Propagation::Stop
                    }
                    keys::_0 => {
                        if let Some(wv) = slot_k.borrow().as_ref() {
                            wv.set_zoom_level(1.0);
                        }
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                }
            });
        }

        // Save session and history cleanly on window close.
        {
            let tabs_s = tabs.clone();
            let hist_s = history.clone();
            let hpath_s = history_path.clone();
            window.connect_delete_event(move |_, _| {
                let _ = save_session(&session_path, &tabs_s.borrow().snapshot());
                let _ = hist_s.borrow().save(&hpath_s);
                glib::Propagation::Proceed
            });
        }

        // Low-frequency memory monitor + automatic idle sleeping-tab sweep (20s).
        {
            let status = status_label.clone();
            let tabs_m = tabs.clone();
            let cfg_m = config.clone();
            let redraw_m = redraw_tabs.clone();
            glib::timeout_add_seconds_local(MONITOR_INTERVAL_SECS, move || {
                let slept = {
                    let cfg_ref = cfg_m.borrow();
                    sweep_idle_tabs(
                        &mut tabs_m.borrow_mut(),
                        cfg_ref.operating_mode,
                        cfg_ref.auto_sleep_enabled,
                    )
                };
                if !slept.is_empty() {
                    if let Some(f) = redraw_m.borrow().as_ref() {
                        f();
                    }
                }
                let mem = sample_self_tree();
                let t = tabs_m.borrow();
                status.set_text(&format!(
                    "{} Mode • Tabs: {} ({} live) • PSS: {:.1} MiB ({} procs) • Theme: {}",
                    cfg_m.borrow().operating_mode.display_name(),
                    t.len(),
                    t.live_count(),
                    mem.total_pss_mib(),
                    mem.process_count,
                    cfg_m.borrow().theme.display_name()
                ));
                glib::ControlFlow::Continue
            });
        }

        mount_active();
        if let Some(f) = redraw_tabs.borrow().as_ref() {
            f();
        }
        window.show_all();
    }
}
