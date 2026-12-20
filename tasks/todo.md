# LIGHTNING Browser — Task Checklist

Plan document: [tasks/plan.md](plan.md)

## Phase 1: Working Browser MVP

### Task 1: Project scaffold, git init & pure-Rust core types
- **Description:** Initialize git repository, `.gitignore`, `LICENSE`, `Cargo.toml` with lean deps and lint config, `src/config.rs`, and `src/error.rs`.
- **Acceptance criteria:**
  - [ ] `git init` done with `.gitignore` ignoring `target/`, local DBs, and filter caches
  - [ ] `Config` supports search provider, home URL, theme, operating mode, adblock toggle, and Intel GPU compositing flag
  - [ ] Config loads/saves atomically to XDG config directory with safe defaults
- **Verification:** `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- **Dependencies:** None
- **Files:** `Cargo.toml`, `.gitignore`, `LICENSE`, `src/lib.rs`, `src/config.rs`, `src/error.rs`
- **Size:** S (3-5 files)

### Task 2: Safe URL parsing & search fallback (`browser/navigation.rs`)
- **Description:** Implement URL normalization, search-query detection, and strict protocol allowlist (`http`, `https`, `about`, `file` optional/guarded) blocking dangerous schemes (`javascript:`, `data:` top-level, arbitrary external schemes).
- **Acceptance criteria:**
  - [ ] Bare domains (`example.com`) normalize to `https://example.com/`
  - [ ] Plain text queries route to configured search engine with proper percent-encoding
  - [ ] Dangerous schemes (`javascript:`, `vbscript:`, unknown shell schemes) are rejected with typed error
- **Verification:** `cargo test navigation`
- **Dependencies:** Task 1
- **Files:** `src/browser/mod.rs`, `src/browser/navigation.rs`
- **Size:** S

### Task 3: GTK3 + WebKit2GTK 4.1 minimal browser window
- **Description:** Build `src/main.rs`, `src/app.rs`, `src/ui/window.rs`, `src/ui/toolbar.rs`, `src/ui/address_bar.rs`, and `src/browser/engine.rs` behind verified GTK3 + WebKit2GTK 4.1 crates.
- **Acceptance criteria:**
  - [ ] Browser opens at a clean size fitting 1366×768
  - [ ] Address bar navigates to URLs and search queries
  - [ ] Back, Forward, Reload/Stop, Home buttons and loading progress bar work
  - [ ] Basic load errors render a clean local HTML error page
- **Verification:** `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo build`; manual launch against real websites
- **Dependencies:** Tasks 1–2, plus `libgtk-3-dev` & `libwebkit2gtk-4.1-dev` installed
- **Files:** `src/main.rs`, `src/app.rs`, `src/browser/engine.rs`, `src/ui/mod.rs`, `src/ui/window.rs`, `src/ui/toolbar.rs`, `src/ui/address_bar.rs`
- **Size:** M

### Checkpoint: Phase 1 MVP
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass
- [ ] Browser launches on XFCE X11 and loads real HTTPS websites
- [ ] Invalid TLS certificates are rejected (never bypassed)

---

## Phase 2: Intelligent Tab Management

### Task 4: Tab state machine & metadata manager (`browser/tabs.rs`)
- **Description:** Pure-Rust logical tab manager with states `ACTIVE`, `LOADING`, `UNLOADED`, `ERROR`, keep-awake flag, zoom, scroll Y, last-access timestamp, and configurable max live WebViews (default 1).
- **Acceptance criteria:**
  - [ ] Opening 5 tabs in Ultra-Light Mode keeps at most 1 tab live/active and 4 `UNLOADED`
  - [ ] Switching tabs transitions previous live tab to `UNLOADED` (unless pinned/keep-awake or higher mode)
  - [ ] Closing active tab selects a valid neighbor; closing last tab creates a clean home/new tab
- **Verification:** `cargo test tabs`
- **Dependencies:** Task 2
- **Files:** `src/browser/tabs.rs`, `tests/tabs_integration.rs`
- **Size:** S

### Task 5: Compact tab bar UI & single-WebView lifecycle swap
- **Description:** Add `src/ui/tab_bar.rs` with new/close tab buttons, visual sleeping badge (honest indicator), keep-awake context toggle, and destroy/recreate WebView wiring in `engine.rs`.
- **Acceptance criteria:**
  - [ ] 5 logical tabs fit cleanly at 1366×768 with titles/truncation
  - [ ] Inactive WebView is actually dropped/destroyed, not merely hidden
  - [ ] Switching back recreates WebView and restores saved URL, zoom, and scroll best-effort
- **Verification:** Manual check + RSS/PSS comparison before/after tab unload
- **Dependencies:** Tasks 3–4
- **Files:** `src/ui/tab_bar.rs`, `src/browser/engine.rs`, `src/ui/window.rs`
- **Size:** M

### Checkpoint: Phase 2 Tab Management
- [ ] 5 logical tabs managed with only 1 active WebView in Ultra-Light Mode
- [ ] Unload/restore verified with real memory drop

---

## Phase 3: Privacy & Adblock Engine

### Task 6: `adblock-rust` engine, allowlist & stats (`privacy/`)
- **Description:** Integrate Brave's `adblock` crate with filter list loading, user allowlist, per-site toggles, request classifier, and atomic block statistics.
- **Acceptance criteria:**
  - [ ] Correctly blocks known ad/tracker URLs and respects allowlist + per-site disable
  - [ ] Saves/loads compiled filter rules cleanly off the main thread
  - [ ] Unit tests cover EasyList-style rules, third-party checks, and exceptions
- **Verification:** `cargo test privacy`
- **Dependencies:** Task 1
- **Files:** `src/privacy/mod.rs`, `src/privacy/blocker.rs`, `src/privacy/filters.rs`, `src/privacy/allowlist.rs`, `src/privacy/tracking.rs`
- **Size:** M

### Task 7: WebKit subresource blocking & controlled verification harness
- **Description:** Wire WebKit `UserContentFilterStore` (compiled native content rule lists for near-zero IPC overhead) into `engine.rs` + adblock indicator button in toolbar + controlled local HTTP test page (`scripts/adblock_test_server.py`).
- **Acceptance criteria:**
  - [ ] Controlled test page verifies ad script / tracker pixel requests are actually prevented from loading
  - [ ] Per-site toggle disables/enables blocking for the current domain and reloads cleanly
  - [ ] Toolbar indicator reflects enabled/disabled state and filter status
- **Verification:** Run local test server and confirm blocked requests return 0 hits on ad/tracker endpoints
- **Dependencies:** Tasks 3, 6
- **Files:** `src/browser/engine.rs`, `src/ui/toolbar.rs`, `src/privacy/webkit_rules.rs`, `scripts/adblock_test_server.py`
- **Size:** M

### Checkpoint: Phase 3 Privacy Engine
- [ ] Controlled test proves real subresource blocking (not just top-level navigation)
- [ ] Allowlist and per-site toggle work reliably

---

## Phase 4: Performance Engine

### Task 8: Native PSS/RSS memory reader & operating modes (`performance/`)
- **Description:** Implement `/proc/<pid>/smaps_rollup` reader aggregating main process + descendant WebKit helper PIDs, CPU time delta, and `UltraLight` / `Balanced` / `Performance` mode policies.
- **Acceptance criteria:**
  - [ ] Accurately sums PSS & RSS across main process and child WebKit processes
  - [ ] Distinguishes browser-only overhead vs total process tree
  - [ ] Unit tests validate smaps_rollup parsing on sample fixtures
- **Verification:** `cargo test performance`
- **Dependencies:** Task 4
- **Files:** `src/performance/mod.rs`, `src/performance/memory.rs`, `src/performance/resource_manager.rs`, `src/performance/cache.rs`
- **Size:** M

### Task 9: Sleeping tabs scheduler, adaptive low-memory mode & cache controls
- **Description:** Add low-frequency event/timer scheduler (e.g., 15–30s intervals, zero busy polling) for auto-unloading idle tabs, adaptive low-memory trigger, WebKit cache mode selection, and Intel iGPU compositing toggle.
- **Acceptance criteria:**
  - [ ] Idle tabs unload automatically after configured timeout (respecting keep-awake)
  - [ ] Manual "Sleep Tab" action works from tab context menu
  - [ ] Cache clearing and low-memory mode take effect without crashing WebKit
- **Verification:** `cargo test` + manual idle unload test on XFCE
- **Dependencies:** Tasks 5, 8
- **Files:** `src/performance/sleeping_tabs.rs`, `src/browser/engine.rs`, `src/ui/settings.rs`
- **Size:** M

### Checkpoint: Phase 4 Performance Engine
- [ ] Mode switching and auto-sleep verified with zero UI stalls

---

## Phase 5: Storage & Browser Features

### Task 10: SQLite WAL database & migrations (`storage/`)
- **Description:** Implement schema versioning/migrations, history, bookmarks, downloads, session persistence, and site preferences using `rusqlite`.
- **Acceptance criteria:**
  - [ ] Fresh DB initializes cleanly with WAL mode and proper indexes
  - [ ] Re-running init is idempotent; crash-safe transactions used
  - [ ] No plaintext passwords stored anywhere
- **Verification:** `cargo test storage`
- **Dependencies:** Task 1
- **Files:** `src/storage/mod.rs`, `src/storage/database.rs`, `src/storage/history.rs`, `src/storage/bookmarks.rs`, `src/storage/sessions.rs`
- **Size:** M

### Task 11: Downloads, permissions, private mode, find-in-page & zoom
- **Description:** Wire safe download handling (sanitized filenames, no auto-exec), default-deny permission prompts (camera/mic/location), ephemeral private browsing context, Ctrl+F find bar, Ctrl+±/0 zoom, and clear browsing data.
- **Acceptance criteria:**
  - [ ] Dangerous download filenames cannot path-traverse outside download dir
  - [ ] Camera/mic/location requests denied by default until explicit user allow
  - [ ] Private mode uses ephemeral WebKit data manager and writes zero history
- **Verification:** `cargo test` + manual verification of each flow
- **Dependencies:** Tasks 5, 10
- **Files:** `src/browser/downloads.rs`, `src/browser/permissions.rs`, `src/ui/downloads.rs`, `src/ui/settings.rs`, `src/browser/engine.rs`
- **Size:** M

### Checkpoint: Phase 5 Data & Features
- [ ] Session survives restart; history/bookmarks/downloads/settings persist cleanly

---

## Phase 6: UI Polish

### Task 12: Light/Dark themes, shortcuts, error states & accessibility
- **Description:** Compact CSS styling tuned for 1366×768, light/dark toggle, keyboard shortcuts (`Ctrl+T`, `Ctrl+W`, `Ctrl+L`, `Ctrl+Tab`, `Ctrl+R`, `Ctrl+F`, `Ctrl+H`, `Ctrl+Shift+P`), clean empty/sleeping/error pages, and accessible labels.
- **Acceptance criteria:**
  - [ ] Comfortable layout at 1366×768 with zero clipped controls
  - [ ] All core shortcuts work without focus traps
  - [ ] Both Light and Dark themes have readable contrast
- **Verification:** Manual visual & keyboard audit on XFCE X11
- **Dependencies:** Tasks 5, 7, 11
- **Files:** `src/ui/theme.rs`, `src/ui/window.rs`, `src/ui/toolbar.rs`, `src/ui/tab_bar.rs`
- **Size:** M

---

## Phase 7: Optimization, Benchmarking & Release

### Task 13: Benchmark script, release build, security audit & final docs
- **Description:** Create `scripts/benchmark.sh` measuring startup, idle, 1-tab, 3-tab, 5-tab, post-unload, and post-restore PSS/RSS/CPU, save baseline results to `docs/benchmarks/`, tune release profile, and finalize `README.md` + `docs/*.md`.
- **Acceptance criteria:**
  - [ ] `cargo build --release` succeeds cleanly with zero warnings
  - [ ] Benchmark report distinguishes browser-only vs browser+WebKit+page PSS
  - [ ] `README.md`, `ARCHITECTURE.md`, `PERFORMANCE.md`, `SECURITY.md`, `BUILD.md`, `ROADMAP.md` match actual code
- **Verification:** `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo build --release`
- **Dependencies:** Tasks 1–12
- **Files:** `scripts/benchmark.sh`, `docs/benchmarks/`, `README.md`, `docs/*.md`
- **Size:** M
