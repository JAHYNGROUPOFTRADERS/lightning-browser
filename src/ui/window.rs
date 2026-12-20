//! Main browser window wiring GTK3 UI, single-live-WebView tab lifecycle,
//! `⋮` three-dots menu (History, Bookmarks, Downloads, Cookies & Clear Data,
//! Settings, Private Window, Print, Zoom, Fullscreen, About & PSS),
//! Brave-inspired Shields, Speedreader, `about:home`, and power shortcuts.

use std::cell::RefCell;
use std::rc::Rc;

use gdk::keys::constants as keys;
use gdk::ModifierType;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Entry, Label,
    Menu as GtkMenu, MenuItem, Orientation, ProgressBar, SeparatorMenuItem,
};
use webkit2gtk::{
    DownloadExt, FindControllerExt, PrintOperation, PrintOperationExt, URIRequestExt,
    UserContentManager, WebContext, WebContextExt, WebViewExt,
};

use crate::browser::downloads::unique_download_path;
use crate::browser::engine::{
    build_web_context, create_webview, error_page_html, sync_content_filters, SharedWebView,
};
use crate::browser::home::render_home_html;
use crate::browser::media::{
    seek_relative_js, set_speed_js, toggle_mute_js, toggle_pip_js, toggle_play_pause_js,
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
use crate::ui::dialogs::{
    show_about_memory_dialog, show_bookmarks_dialog, show_clear_data_dialog, show_downloads_dialog,
    show_history_dialog, show_settings_dialog, DownloadItem,
};
use crate::ui::tab_bar::refresh_tab_bar;
use crate::ui::theme::apply_theme;
use crate::ui::toolbar::build_toolbar;

type RedrawCallback = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

pub struct BrowserWindow;

impl BrowserWindow {
    pub fn build_and_present(app: &Application, initial_config: Config) {
        Self::build_window(app, initial_config, false);
    }

    pub fn build_private(app: &Application, initial_config: Config) {
        Self::build_window(app, initial_config, true);
    }

    fn build_window(app: &Application, initial_config: Config, is_private: bool) {
        let title = if is_private {
            "LIGHTNING Browser (Private)"
        } else {
            "LIGHTNING Browser"
        };
        let window = ApplicationWindow::builder()
            .application(app)
            .title(title)
            .default_width(1200)
            .default_height(700)
            .build();

        let css_provider = CssProvider::new();
        apply_theme(initial_config.theme, &css_provider);

        let web_context = if is_private {
            WebContext::new_ephemeral()
        } else {
            build_web_context(initial_config.operating_mode)
        };
        let ucm = UserContentManager::new();

        let blocker = Rc::new(RefCell::new(PrivacyBlocker::new(
            initial_config.adblock_enabled,
            initial_config.block_third_party_trackers,
            Allowlist::from_domains(&initial_config.allowlist),
        )));
        sync_content_filters(&ucm, &blocker.borrow());

        let shields = Rc::new(RefCell::new(ShieldsManager::new(
            if is_private {
                ShieldMode::Aggressive
            } else if initial_config.adblock_enabled {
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

        let history = Rc::new(RefCell::new(if is_private {
            HistoryStore::default()
        } else {
            HistoryStore::load(&history_path).unwrap_or_default()
        }));
        let bookmarks = Rc::new(RefCell::new(
            BookmarkStore::load(&bookmarks_path).unwrap_or_default(),
        ));
        let downloads: Rc<RefCell<Vec<DownloadItem>>> = Rc::new(RefCell::new(Vec::new()));
        let closed_urls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let is_fullscreen = Rc::new(RefCell::new(false));

        // Wire real WebKit download handling with sanitized filenames.
        {
            let downloads_list = downloads.clone();
            web_context.connect_download_started(move |_, dl| {
                let dl_dir = dirs::download_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
                let _ = std::fs::create_dir_all(&dl_dir);
                let raw_name = dl
                    .request()
                    .and_then(|r| r.uri())
                    .map(|u| u.rsplit('/').next().unwrap_or("download").to_string())
                    .unwrap_or_else(|| "download".to_string());
                let target = unique_download_path(&dl_dir, &raw_name);
                let fname = target
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "download".to_string());
                dl.set_destination(&format!("file://{}", target.display()));
                let idx = downloads_list.borrow().len();
                downloads_list.borrow_mut().push(DownloadItem {
                    filename: fname,
                    path: target,
                    status: "Downloading…".to_string(),
                });
                let dl_done = downloads_list.clone();
                dl.connect_finished(move |_| {
                    if let Some(item) = dl_done.borrow_mut().get_mut(idx) {
                        item.status = "Complete".to_string();
                    }
                });
                let dl_fail = downloads_list.clone();
                dl.connect_failed(move |_, _| {
                    if let Some(item) = dl_fail.borrow_mut().get_mut(idx) {
                        item.status = "Failed".to_string();
                    }
                });
            });
        }

        let tabs = Rc::new(RefCell::new(TabManager::new(
            initial_config.operating_mode,
            initial_config.default_zoom,
        )));

        if !is_private && initial_config.restore_session {
            if let Ok(snap) = load_session(&session_path) {
                if !snap.tabs.is_empty() {
                    tabs.borrow_mut().restore_snapshot(snap);
                }
            }
        }
        if tabs.borrow().is_empty() {
            let start = if is_private {
                "about:home".to_string()
            } else {
                initial_config.home_url.clone()
            };
            tabs.borrow_mut().open_tab(start, true);
        }

        let config = Rc::new(RefCell::new(initial_config));
        let webview_slot: SharedWebView = Rc::new(RefCell::new(None));

        let root = GtkBox::new(Orientation::Vertical, 0);
        let tab_bar = GtkBox::new(Orientation::Horizontal, 2);
        tab_bar.style_context().add_class("lightning-tabbar");

        let address_bar = build_address_bar();
        let toolbar = build_toolbar(address_bar.clone());
        if is_private {
            toolbar.shield_btn.set_label("🛡 Aggressive");
        }

        let progress = ProgressBar::new();
        progress.set_visible(false);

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

        let init_status = if is_private {
            "Private Mode • Zero History / Cookies • Ready"
        } else {
            "Ultra-Light Mode • Shields On • Ready"
        };
        let status_label = Label::new(Some(init_status));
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

        let load_url_into = {
            let cfg = config.clone();
            let bmarks = bookmarks.clone();
            let shields = shields.clone();
            Rc::new(move |wv: &webkit2gtk::WebView, url: &str| {
                if url == "about:home" || url == "about:blank" {
                    let c = cfg.borrow();
                    let html = render_home_html(
                        c.search_provider,
                        c.operating_mode,
                        &bmarks.borrow().items,
                        c.theme == Theme::Dark,
                    );
                    wv.load_html(&html, Some("about:home"));
                } else {
                    let cleaned = shields.borrow().clean_url(url);
                    wv.load_uri(&cleaned);
                }
            })
        };

        // Mount single live WebView for the active tab.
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
            let load_url_into = load_url_into.clone();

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
                        if !is_private {
                            let t = view.title().map(|t| t.to_string()).unwrap_or_default();
                            hist_t.borrow_mut().record(s.clone(), t);
                        }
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

                load_url_into(&wv, &url);
                web_container.pack_start(&wv, true, true, 0);
                wv.show();
                *webview_slot.borrow_mut() = Some(wv);
            })
        };

        // Tab bar redraw helper with `+` button.
        {
            let redraw_slot = redraw_tabs.clone();
            let tabs_c = tabs.clone();
            let tab_bar_c = tab_bar.clone();
            let mount_c = mount_active.clone();
            let closed_c = closed_urls.clone();
            let drawer: Rc<dyn Fn()> = Rc::new(move || {
                let r1 = redraw_slot.clone();
                let r2 = redraw_slot.clone();
                let r3 = redraw_slot.clone();
                let t_sel = tabs_c.clone();
                let m_sel = mount_c.clone();
                let t_cls = tabs_c.clone();
                let m_cls = mount_c.clone();
                let closed_cls = closed_c.clone();
                let t_new = tabs_c.clone();
                let m_new = mount_c.clone();

                refresh_tab_bar(
                    &tab_bar_c,
                    &tabs_c.borrow(),
                    move |id| {
                        let _ = t_sel.borrow_mut().switch_to(id);
                        m_sel();
                        if let Some(f) = r1.borrow().as_ref() {
                            f();
                        }
                    },
                    move |id| {
                        if let Some(u) = t_cls.borrow().get(id).map(|t| t.url.clone()) {
                            closed_cls.borrow_mut().push(u);
                        }
                        let _ = t_cls.borrow_mut().close_tab(id, "about:home");
                        m_cls();
                        if let Some(f) = r2.borrow().as_ref() {
                            f();
                        }
                    },
                    move || {
                        let _ = t_new.borrow_mut().open_tab("about:home".to_string(), true);
                        m_new();
                        if let Some(f) = r3.borrow().as_ref() {
                            f();
                        }
                    },
                );
            });
            *redraw_tabs.borrow_mut() = Some(drawer);
        }

        // Address bar navigation.
        {
            let slot = webview_slot.clone();
            let cfg = config.clone();
            let load = load_url_into.clone();
            toolbar.address_bar.connect_activate(move |entry| {
                let raw = entry.text().to_string();
                let provider = cfg.borrow().search_provider;
                if let Ok(resolved) = resolve_input(&raw, provider) {
                    if let Some(wv) = slot.borrow().as_ref() {
                        load(wv, &resolved);
                    }
                }
            });
        }

        // Navigation buttons.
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
            let load = load_url_into.clone();
            toolbar.home_btn.connect_clicked(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    load(wv, "about:home");
                }
            });
        }

        // 🎵 Music / Media Controls menu (YouTube, audio, PiP, speed, Keep-Awake).
        {
            let media_menu = GtkMenu::new();
            let mm_play = MenuItem::with_label("⏯  Play / Pause");
            let mm_back = MenuItem::with_label("⏪  Back 10s");
            let mm_fwd = MenuItem::with_label("⏩  Forward 10s");
            let mm_mute = MenuItem::with_label("🔇  Mute / Unmute");
            let mm_pip = MenuItem::with_label("🗗  Picture-in-Picture");
            let mm_s1 = MenuItem::with_label("Speed: 1.0× (Normal)");
            let mm_s125 = MenuItem::with_label("Speed: 1.25×");
            let mm_s15 = MenuItem::with_label("Speed: 1.5×");
            let mm_s2 = MenuItem::with_label("Speed: 2.0×");
            let mm_awake = MenuItem::with_label("📌  Keep Current Tab Awake (for music)");

            media_menu.append(&mm_play);
            media_menu.append(&mm_back);
            media_menu.append(&mm_fwd);
            media_menu.append(&mm_mute);
            media_menu.append(&mm_pip);
            media_menu.append(&SeparatorMenuItem::new());
            media_menu.append(&mm_s1);
            media_menu.append(&mm_s125);
            media_menu.append(&mm_s15);
            media_menu.append(&mm_s2);
            media_menu.append(&SeparatorMenuItem::new());
            media_menu.append(&mm_awake);
            media_menu.show_all();
            toolbar.media_btn.set_popup(Some(&media_menu));

            let run_js = {
                let slot = webview_slot.clone();
                Rc::new(move |js: &str| {
                    if let Some(wv) = slot.borrow().as_ref() {
                        wv.evaluate_javascript(js, None, None, None::<&gio::Cancellable>, |_| {});
                    }
                })
            };

            let r = run_js.clone();
            mm_play.connect_activate(move |_| r(toggle_play_pause_js()));
            let r = run_js.clone();
            mm_back.connect_activate(move |_| r(&seek_relative_js(-10)));
            let r = run_js.clone();
            mm_fwd.connect_activate(move |_| r(&seek_relative_js(10)));
            let r = run_js.clone();
            mm_mute.connect_activate(move |_| r(toggle_mute_js()));
            let r = run_js.clone();
            mm_pip.connect_activate(move |_| r(toggle_pip_js()));
            let r = run_js.clone();
            mm_s1.connect_activate(move |_| r(&set_speed_js(1.0)));
            let r = run_js.clone();
            mm_s125.connect_activate(move |_| r(&set_speed_js(1.25)));
            let r = run_js.clone();
            mm_s15.connect_activate(move |_| r(&set_speed_js(1.5)));
            let r = run_js.clone();
            mm_s2.connect_activate(move |_| r(&set_speed_js(2.0)));

            let tabs_aw = tabs.clone();
            let status_aw = status_label.clone();
            mm_awake.connect_activate(move |_| {
                if let Some(id) = tabs_aw.borrow().active_id() {
                    if let Ok(awake) = tabs_aw.borrow_mut().toggle_keep_awake(id) {
                        status_aw.set_text(if awake {
                            "Tab pinned awake — music won't auto-sleep"
                        } else {
                            "Auto-sleep re-enabled for current tab"
                        });
                    }
                }
            });
        }

        // Speedreader toggle.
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

        // Bookmark toggle.
        let toggle_bookmark = {
            let slot = webview_slot.clone();
            let bmarks = bookmarks.clone();
            let bpath = bookmarks_path.clone();
            let star = update_bookmark_star.clone();
            Rc::new(move || {
                if let Some(wv) = slot.borrow().as_ref() {
                    if let Some(uri) = wv.uri() {
                        let url = uri.to_string();
                        if url.starts_with("about:") {
                            return;
                        }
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

        // Shields cycle button.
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

        // Theme cycle button.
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

        // Build reusable dialog openers.
        let open_url_active = {
            let slot = webview_slot.clone();
            let load = load_url_into.clone();
            Rc::new(move |url: String| {
                if let Some(wv) = slot.borrow().as_ref() {
                    load(wv, &url);
                }
            })
        };

        // ⋮ Three-Dots Main Menu.
        let menu = GtkMenu::new();
        let m_new_tab = MenuItem::with_label("New Tab   (Ctrl+T)");
        let m_private = MenuItem::with_label("New Private Window   (Ctrl+Shift+N)");
        let m_history = MenuItem::with_label("History   (Ctrl+H)");
        let m_bookmarks = MenuItem::with_label("Bookmarks   (Ctrl+Shift+B)");
        let m_downloads = MenuItem::with_label("Downloads   (Ctrl+J)");
        let m_clear = MenuItem::with_label("Cookies & Clear Data…   (Ctrl+Shift+Del)");
        let m_zoom_in = MenuItem::with_label("Zoom In   (Ctrl++)");
        let m_zoom_reset = MenuItem::with_label("Zoom Reset 100%   (Ctrl+0)");
        let m_zoom_out = MenuItem::with_label("Zoom Out   (Ctrl+-)");
        let m_fullscreen = MenuItem::with_label("Fullscreen   (F11)");
        let m_find = MenuItem::with_label("Find in Page   (Ctrl+F)");
        let m_print = MenuItem::with_label("Print / Save as PDF   (Ctrl+P)");
        let m_settings = MenuItem::with_label("Settings…");
        let m_about = MenuItem::with_label("About & Memory (PSS)");

        menu.append(&m_new_tab);
        menu.append(&m_private);
        menu.append(&SeparatorMenuItem::new());
        menu.append(&m_history);
        menu.append(&m_bookmarks);
        menu.append(&m_downloads);
        menu.append(&m_clear);
        menu.append(&SeparatorMenuItem::new());
        menu.append(&m_zoom_in);
        menu.append(&m_zoom_reset);
        menu.append(&m_zoom_out);
        menu.append(&m_fullscreen);
        menu.append(&m_find);
        menu.append(&m_print);
        menu.append(&SeparatorMenuItem::new());
        menu.append(&m_settings);
        menu.append(&m_about);
        menu.show_all();
        toolbar.menu_btn.set_popup(Some(&menu));

        {
            let t = tabs.clone();
            let m = mount_active.clone();
            let r = redraw_tabs.clone();
            m_new_tab.connect_activate(move |_| {
                let _ = t.borrow_mut().open_tab("about:home".to_string(), true);
                m();
                if let Some(f) = r.borrow().as_ref() {
                    f();
                }
            });
        }
        {
            let app_ref = app.clone();
            let cfg_ref = config.clone();
            m_private.connect_activate(move |_| {
                Self::build_private(&app_ref, cfg_ref.borrow().clone());
            });
        }
        {
            let win = window.clone();
            let h = history.clone();
            let hp = history_path.clone();
            let open = open_url_active.clone();
            m_history.connect_activate(move |_| {
                let o = open.clone();
                show_history_dialog(&win, h.clone(), hp.clone(), move |u| o(u));
            });
        }
        {
            let win = window.clone();
            let b = bookmarks.clone();
            let bp = bookmarks_path.clone();
            let open = open_url_active.clone();
            m_bookmarks.connect_activate(move |_| {
                let o = open.clone();
                show_bookmarks_dialog(&win, b.clone(), bp.clone(), move |u| o(u));
            });
        }
        {
            let win = window.clone();
            let d = downloads.clone();
            m_downloads.connect_activate(move |_| {
                show_downloads_dialog(&win, d.clone());
            });
        }
        {
            let win = window.clone();
            let ctx = web_context.clone();
            let h = history.clone();
            let hp = history_path.clone();
            m_clear.connect_activate(move |_| {
                show_clear_data_dialog(&win, &ctx, h.clone(), hp.clone());
            });
        }
        {
            let slot = webview_slot.clone();
            m_zoom_in.connect_activate(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.set_zoom_level((wv.zoom_level() + 0.1).clamp(0.5, 3.0));
                }
            });
            let slot = webview_slot.clone();
            m_zoom_reset.connect_activate(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.set_zoom_level(1.0);
                }
            });
            let slot = webview_slot.clone();
            m_zoom_out.connect_activate(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    wv.set_zoom_level((wv.zoom_level() - 0.1).clamp(0.5, 3.0));
                }
            });
        }
        {
            let win = window.clone();
            let fs = is_fullscreen.clone();
            m_fullscreen.connect_activate(move |_| {
                let next = !*fs.borrow();
                *fs.borrow_mut() = next;
                if next {
                    win.fullscreen();
                } else {
                    win.unfullscreen();
                }
            });
        }
        {
            let fb = find_bar.clone();
            let fe = find_entry.clone();
            m_find.connect_activate(move |_| {
                fb.set_visible(true);
                fb.show_all();
                fe.grab_focus();
            });
        }
        {
            let slot = webview_slot.clone();
            let win = window.clone();
            m_print.connect_activate(move |_| {
                if let Some(wv) = slot.borrow().as_ref() {
                    let op = PrintOperation::new(wv);
                    op.run_dialog(Some(&win));
                }
            });
        }
        {
            let win = window.clone();
            let cfg = config.clone();
            let provider = css_provider.clone();
            let blocker = blocker.clone();
            let shields = shields.clone();
            let ucm = ucm.clone();
            let tabs = tabs.clone();
            let btn = toolbar.shield_btn.clone();
            m_settings.connect_activate(move |_| {
                show_settings_dialog(&win, cfg.clone(), |updated| {
                    apply_theme(updated.theme, &provider);
                    blocker.borrow_mut().set_enabled(updated.adblock_enabled);
                    shields.borrow_mut().global_https_upgrade = updated.https_upgrade;
                    shields.borrow_mut().global_strip_params = updated.strip_tracking_params;
                    sync_content_filters(&ucm, &blocker.borrow());
                    tabs.borrow_mut().set_mode(updated.operating_mode);
                    btn.set_label(if updated.adblock_enabled {
                        "🛡 Standard"
                    } else {
                        "🛡 Off"
                    });
                });
            });
        }
        {
            let win = window.clone();
            let tabs = tabs.clone();
            let blocker = blocker.clone();
            let cfg = config.clone();
            m_about.connect_activate(move |_| {
                let t = tabs.borrow();
                show_about_memory_dialog(
                    &win,
                    t.len(),
                    t.live_count(),
                    blocker.borrow().rule_count(),
                    cfg.borrow().operating_mode.display_name(),
                );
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

        // Power keyboard shortcuts.
        {
            let app_k = app.clone();
            let win_k = window.clone();
            let tabs_k = tabs.clone();
            let cfg_k = config.clone();
            let mount_k = mount_active.clone();
            let redraw_k = redraw_tabs.clone();
            let addr_k = address_bar.clone();
            let slot_k = webview_slot.clone();
            let fb_k = find_bar.clone();
            let fe_k = find_entry.clone();
            let tb_k = toggle_bookmark.clone();
            let closed_k = closed_urls.clone();
            let hist_k = history.clone();
            let hpath_k = history_path.clone();
            let bmark_k = bookmarks.clone();
            let bpath_k = bookmarks_path.clone();
            let dl_k = downloads.clone();
            let open_k = open_url_active.clone();
            let ctx_k = web_context.clone();
            let fs_k = is_fullscreen.clone();

            window.connect_key_press_event(move |_, ev| {
                let key = ev.keyval();
                let state = ev.state();
                let ctrl = state.contains(ModifierType::CONTROL_MASK);
                let shift = state.contains(ModifierType::SHIFT_MASK);

                if key == keys::F5 {
                    if let Some(wv) = slot_k.borrow().as_ref() {
                        wv.reload();
                    }
                    return glib::Propagation::Stop;
                }
                if key == keys::F11 {
                    let next = !*fs_k.borrow();
                    *fs_k.borrow_mut() = next;
                    if next {
                        win_k.fullscreen();
                    } else {
                        win_k.unfullscreen();
                    }
                    return glib::Propagation::Stop;
                }
                if key == keys::Escape && fb_k.is_visible() {
                    fb_k.set_visible(false);
                    if let Some(wv) = slot_k.borrow().as_ref() {
                        if let Some(fc) = wv.find_controller() {
                            fc.search_finish();
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if !ctrl {
                    return glib::Propagation::Proceed;
                }

                if shift {
                    match key {
                        keys::N | keys::n => {
                            Self::build_private(&app_k, cfg_k.borrow().clone());
                            return glib::Propagation::Stop;
                        }
                        keys::T | keys::t => {
                            if let Some(url) = closed_k.borrow_mut().pop() {
                                let _ = tabs_k.borrow_mut().open_tab(url, true);
                                mount_k();
                                if let Some(f) = redraw_k.borrow().as_ref() {
                                    f();
                                }
                            }
                            return glib::Propagation::Stop;
                        }
                        keys::B | keys::b => {
                            let o = open_k.clone();
                            show_bookmarks_dialog(
                                &win_k,
                                bmark_k.clone(),
                                bpath_k.clone(),
                                move |u| o(u),
                            );
                            return glib::Propagation::Stop;
                        }
                        keys::Delete => {
                            show_clear_data_dialog(&win_k, &ctx_k, hist_k.clone(), hpath_k.clone());
                            return glib::Propagation::Stop;
                        }
                        _ => {}
                    }
                }

                match key {
                    keys::l | keys::L => {
                        addr_k.grab_focus();
                        addr_k.select_region(0, -1);
                        glib::Propagation::Stop
                    }
                    keys::t | keys::T => {
                        let _ = tabs_k.borrow_mut().open_tab("about:home".to_string(), true);
                        mount_k();
                        if let Some(f) = redraw_k.borrow().as_ref() {
                            f();
                        }
                        glib::Propagation::Stop
                    }
                    keys::w | keys::W => {
                        if let Some(id) = tabs_k.borrow().active_id() {
                            if let Some(u) = tabs_k.borrow().get(id).map(|t| t.url.clone()) {
                                closed_k.borrow_mut().push(u);
                            }
                            let _ = tabs_k.borrow_mut().close_tab(id, "about:home");
                            mount_k();
                            if let Some(f) = redraw_k.borrow().as_ref() {
                                f();
                            }
                        }
                        glib::Propagation::Stop
                    }
                    keys::Tab => {
                        let next_id = {
                            let guard = tabs_k.borrow();
                            let list = guard.tabs();
                            if list.len() > 1 {
                                let cur = guard
                                    .active_id()
                                    .and_then(|aid| list.iter().position(|t| t.id == aid))
                                    .unwrap_or(0);
                                Some(list[(cur + 1) % list.len()].id)
                            } else {
                                None
                            }
                        };
                        if let Some(id) = next_id {
                            let _ = tabs_k.borrow_mut().switch_to(id);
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
                    keys::h | keys::H => {
                        let o = open_k.clone();
                        show_history_dialog(&win_k, hist_k.clone(), hpath_k.clone(), move |u| o(u));
                        glib::Propagation::Stop
                    }
                    keys::j | keys::J => {
                        show_downloads_dialog(&win_k, dl_k.clone());
                        glib::Propagation::Stop
                    }
                    keys::p | keys::P => {
                        if let Some(wv) = slot_k.borrow().as_ref() {
                            let op = PrintOperation::new(wv);
                            op.run_dialog(Some(&win_k));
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
                            wv.set_zoom_level((wv.zoom_level() + 0.1).clamp(0.5, 3.0));
                        }
                        glib::Propagation::Stop
                    }
                    keys::minus => {
                        if let Some(wv) = slot_k.borrow().as_ref() {
                            wv.set_zoom_level((wv.zoom_level() - 0.1).clamp(0.5, 3.0));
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

        // Save session and history cleanly on window close (non-private only).
        if !is_private {
            let tabs_s = tabs.clone();
            let hist_s = history.clone();
            let hpath_s = history_path.clone();
            window.connect_delete_event(move |_, _| {
                let _ = save_session(&session_path, &tabs_s.borrow().snapshot());
                let _ = hist_s.borrow().save(&hpath_s);
                glib::Propagation::Proceed
            });
        }

        // Low-frequency memory monitor + auto-sleep sweep (20s).
        {
            let status = status_label.clone();
            let tabs_m = tabs.clone();
            let cfg_m = config.clone();
            let redraw_m = redraw_tabs.clone();
            glib::timeout_add_seconds_local(MONITOR_INTERVAL_SECS, move || {
                let slept = {
                    let c = cfg_m.borrow();
                    sweep_idle_tabs(
                        &mut tabs_m.borrow_mut(),
                        c.operating_mode,
                        c.auto_sleep_enabled,
                    )
                };
                if !slept.is_empty() {
                    if let Some(f) = redraw_m.borrow().as_ref() {
                        f();
                    }
                }
                let mem = sample_self_tree();
                let t = tabs_m.borrow();
                let mode_tag = if is_private {
                    "Private".to_string()
                } else {
                    cfg_m.borrow().operating_mode.display_name().to_string()
                };
                status.set_text(&format!(
                    "{mode_tag} Mode • Tabs: {} ({} live) • PSS: {:.1} MiB ({} procs) • Theme: {}",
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
