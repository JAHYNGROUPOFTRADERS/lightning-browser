# Roadmap

- [x] Phase 0: Hardware/OS audit & architecture plan
- [x] Phase 1 Core: Config, safe navigation guard, error types
- [x] Phase 2 Core: Logical tab manager (`Active`/`Loading`/`Unloaded`/`Error`) & session snapshots
- [x] Phase 3 Core: Privacy blocker, EasyList/hosts parser, allowlist, WebKit `UserContentFilterStore` compiler
- [x] Phase 4 Core: Native `/proc/<pid>/smaps_rollup` PSS reader, resource budget, sleeping-tab sweep
- [x] Phase 5 Core: Atomic local history, bookmarks, session persistence
- [x] Phase 6 GUI Code: GTK3 + WebKit2GTK 4.1 window, tab bar, Light/Dark/System themes, shortcuts
- [ ] GUI Build Verification: Install `libgtk-3-dev libwebkit2gtk-4.1-dev` and run `cargo build --release --features gui`
- [ ] Next: Full SQLite backend (`rusqlite`), Brave `adblock-rust` crate integration, downloads UI, history/bookmarks drawer, find-in-page (`Ctrl+F`), private browsing window, and full benchmark report in `docs/benchmarks/`.
