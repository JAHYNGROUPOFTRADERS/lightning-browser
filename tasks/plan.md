# Implementation Plan: LIGHTNING Browser

> "Less RAM. Less Noise. More Web."

## Overview

LIGHTNING Browser is an ultra-lightweight, privacy-first Linux desktop web browser built in **Rust** with **GTK3** + **WebKit2GTK 4.1**, **Brave `adblock-rust`**, and **SQLite (`rusqlite`)**, engineered specifically for older dual-core laptops (verified target: Intel Pentium B940 @ 2.00 GHz, 8 GB RAM, Linux Mint 22.3 XFCE X11). Its core differentiator is **one live WebView in Ultra-Light Mode** paired with lightweight unloaded tab metadata, zero-IPC/verified subresource adblocking, and real PSS memory accounting across the main process and all WebKit helper processes.

## Phase 0: Environment Audit Summary (Verified)

| Item | Verified Value | Implication |
|---|---|---|
| CPU | Intel Pentium B940 @ 2.00 GHz (2C/2T, Sandy Bridge, **no AVX**, SSE4.2) | Avoid AVX-assuming builds; keep IPC & compositor overhead minimal |
| RAM | 7.7 GiB total (~5.0 GiB available, 2.0 GiB swap) | Plenty to compile; runtime target stays lean (<200 MB experimental goal) |
| Disk | `/dev/sda3` 117G total, ~59G free | Lean `target/` hygiene; strip release binary |
| OS / DE | Linux Mint 22.3 (Ubuntu 24.04 Noble), kernel `7.0.0-44-generic`, XFCE, **X11** | GTK3 integrates natively and avoids GTK4 GPU overhead on old Intel iGPU |
| Rust | `rustc 1.100.1`, `cargo 1.100.1`, `clippy`, `rustfmt`, `rust-analyzer`, `rust-src` | Modern stable toolchain ready |
| Build Tools | `gcc 13.3.0`, `g++`, `pkg-config`, `cmake`, `git` | Ready for C/sys crate builds |
| SQLite / OpenSSL / GLib dev | `libsqlite3-dev 3.45.1`, `libssl-dev 3.0.13`, `libglib2.0-dev 2.80.0` | **Already installed** |
| GTK3 / WebKit2GTK 4.1 runtime | `libgtk-3-0t64 3.24.41`, `libwebkit2gtk-4.1-0 2.52.6`, `libsoup-3.0-0 3.4.4` | **Already installed** |
| GTK3 / WebKit2GTK 4.1 dev headers | `libgtk-3-dev`, `libwebkit2gtk-4.1-dev` | **MISSING — blocker for GUI compilation** |

> **Action needed before GUI build:** Install the two missing dev packages (requires `sudo`):
> ```bash
> sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev
> ```

## Key Architecture Decisions

1. **GTK3 + WebKit2GTK 4.1 over GTK4 / WebKitGTK 6.0 / Electron:**
   - Lower GPU/compositor overhead on Intel Sandy Bridge + XFCE X11.
   - Mature, stable Rust bindings (`gtk`, `webkit2gtk`) matching the system's installed `libwebkit2gtk-4.1-0 (2.52.6)`.
   - Zero extra browser UI webview overhead.
2. **Modular Pure-Rust Core + Feature-Gated GUI (`gui` feature or clean separation):**
   - Core modules (`config`, `tabs`, `privacy`, `performance`, `storage`) compile and pass `cargo test` immediately with **zero GUI system deps**, enabling fast TDD even before dev headers are installed.
3. **Hybrid Adblock Architecture (Value-Add):**
   - **Core Engine (`adblock-rust`):** Parses EasyList/EasyPrivacy/custom rules, evaluates allowlists and per-site toggles, tracks stats, unit-tested independently.
   - **WebKit Integration:** WebKit's `decide-policy` only sees frame navigations, *not* subresources. We will combine:
     - **WebKit `UserContentFilterStore`** (compiled native filter rules inside WebProcess — near-zero CPU/IPC cost on Pentium B940) for high-impact blocking, and
     - **Controlled local test harness** (+ optional WebKit web-process extension evaluated in Phase 3) to verify real network-level blocking accurately.
4. **Intelligent Tab Manager (One Live WebView Default):**
   - Tab states: `ACTIVE`, `LOADING`, `UNLOADED`, `ERROR`.
   - Metadata retained for unloaded tabs: URL, title, favicon cache key, last access time, zoom level, scroll Y (best-effort), keep-awake flag.
   - Explicit UI indicator distinguishing unloaded vs live tabs (honest about losing unsaved form/JS state).
5. **Real PSS Memory Engine (Value-Add):**
   - Native Rust `/proc/<pid>/smaps_rollup` reader aggregating the main PID **and** child `WebKitWebProcess` / `WebKitNetworkProcess` PIDs (no shelling out required at runtime).
   - Three operating modes: `UltraLight` (1 live WebView), `Balanced` (1 default, optional 2nd), `Performance` (configurable cap).
6. **Hardware-Specific Polish (Value-Add for Sandy Bridge / XFCE):**
   - Optional WebKit GPU compositing / DMA-BUF toggle in Settings for old Intel Gen6 iGPUs.
   - Optimized release profile (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`).
   - Strict security defaults: TLS verification always on, permissions (camera/mic/location) default-deny, dangerous external URL schemes blocked, safe download path sanitization.
   - No plaintext password storage, no telemetry, no cloud sync.
7. **Crash-Safe Atomic Persistence:**
   - SQLite WAL mode with schema versioning/migrations for history, bookmarks, downloads, settings, sessions, and site preferences.

## Dependency Graph

```
Foundation (Cargo.toml, config, error types, logging, git init)
    ├── storage/ (SQLite schema, migrations, history, bookmarks, sessions, site prefs)
    ├── browser/tabs.rs & navigation.rs (URL parsing, tab state machine, search engine)
    ├── privacy/ (adblock-rust engine, allowlist, filter manager, rule compiler, stats)
    └── performance/ (smaps_rollup PSS reader, memory budget, sleeping tabs, modes)
            │
            ▼
    ui/ + browser/engine.rs (GTK3 + WebKit2GTK 4.1 — requires libgtk-3-dev & libwebkit2gtk-4.1-dev)
            │
            ▼
    Integration Tests + Controlled Adblock Server + Benchmark Suite (docs/benchmarks/)
```

## Phase & Milestone Overview

- **Phase 0:** Environment Audit & Planning ✅ *(complete)*
- **Phase 1:** Working Browser MVP (Cargo scaffold, core URL/config/error, GTK3 window, WebKit2GTK 4.1 view, navigation, progress bar, error page)
- **Phase 2:** Intelligent Tab Management (tab state machine, single live WebView swap, unloaded tab placeholder UI, tab bar, session metadata)
- **Phase 3:** Privacy & Adblock Engine (`adblock-rust`, allowlist, per-site toggle, WebKit `UserContentFilterStore` integration, verified test page, stats indicator)
- **Phase 4:** Performance Engine (native PSS reader, `UltraLight`/`Balanced`/`Performance` modes, auto-sleep timer, cache controls, Intel iGPU toggle)
- **Phase 5:** Storage & Browser Features (SQLite WAL migrations, history, bookmarks, downloads manager, private browsing, permissions dialog, find-in-page, zoom, clear data)
- **Phase 6:** UI Polish (light/dark themes, compact 1366×768 layout, keyboard shortcuts, empty/error states, accessibility)
- **Phase 7:** Optimization, Security Review & Release (release build, PSS/RSS/CPU benchmark suite in `docs/benchmarks/`, 30-min soak test script, full docs & packaging)

Detailed task breakdown with acceptance criteria and checkpoints is in [tasks/todo.md](../tasks/todo.md).

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| `libgtk-3-dev` / `libwebkit2gtk-4.1-dev` not installed | High (blocks GUI build) | Pure-Rust core compiles/tests immediately; ask user to run single `sudo apt install` |
| WebKit2GTK `decide-policy` does not block subresources | High (fake adblocking) | Use `UserContentFilterStore` compiled rules (+ evaluate web extension) and verify via controlled HTTP test page |
| Intel Sandy Bridge GPU compositing glitches / high RAM | Medium | Provide runtime setting/env toggle (`WEBKIT_DISABLE_COMPOSITING_MODE=1` / DMA-BUF) and test on XFCE |
| Old dual-core CPU slow compile times | Low | Thin LTO only in release; modular workspace/features; fast incremental dev checks |
| 200 MB target unrealistic on heavy JS sites | Medium | Report honest PSS (browser-only vs browser+WebKit+page) using real measurements; never claim false benchmarks |
| Unloaded tabs lose unsaved form data | Medium | Show clear "Sleeping" badge, add "Keep Awake" toggle per tab, and pause auto-sleep for pinned/active tabs |
| `adblock-rust` crate filter compilation time | Low | Cache compiled filter bytes / JSON on disk with timestamp and lazy-load off the GTK main thread |

## Open Questions

1. Permission to run `sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev` (or run it manually in your terminal) so Phase 1 GUI builds can compile?
2. Default search engine preference: DuckDuckGo (privacy-first default), Startpage, or Brave Search?
3. Default theme: System/XFCE-following, Dark, or Light?
