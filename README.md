<div align="center">

![LIGHTNING Browser Banner](docs/images/lightning-banner.jpg)

# LIGHTNING Browser

**Less RAM. Less Noise. More Web.**

An ultra-lightweight, privacy-first Linux desktop web browser built in **Rust**, **GTK3**, and **WebKit2GTK 4.1** — engineered to make modern web browsing fast and practical on older dual-core laptops.

![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)
![GTK3](https://img.shields.io/badge/UI-GTK3-4A90D9?logo=gnome)
![WebKit2GTK](https://img.shields.io/badge/Engine-WebKit2GTK%204.1-2ea44f)
![Binary Size](https://img.shields.io/badge/Release%20Binary-958%20KB-brightgreen)
![Tests](https://img.shields.io/badge/Tests-36%20passing-success)
![Unsafe](https://img.shields.io/badge/unsafe%20Rust-denied-blue)
![License](https://img.shields.io/badge/License-MIT-lightgrey)

</div>

---

## Why LIGHTNING?

Modern browsers keep dozens of heavy renderer processes alive even on low-end laptops. **LIGHTNING Browser** takes the opposite approach:

| Feature | What It Does |
|---|---|
| **Ultra-Light Tab Engine** | Keeps **1 live WebView** active in Ultra-Light Mode. Inactive tabs stay `Unloaded` (`💤`) with compact metadata and restore cleanly on click. |
| **LIGHTNING Shields (`🛡`)** | Brave-inspired per-site privacy control: cycles `Standard` → `Aggressive` → `Off`, **auto-upgrades `http://` → `https://`** (keeps `localhost` HTTP), **strips tracking query params** (`utm_*`, `fbclid`, `gclid`, `msclkid`, `igshid`, `yclid`, etc.), and injects cosmetic ad-hiding CSS via WebKit `UserStyleSheet`. |
| **Speedreader Mode (`📖`)** | One-click distraction-free reading layout (Light & Dark aware) that strips sidebars, banners, and clutter. |
| **Native Light & Dark Themes (`◐`)** | Instant cycling across `System (XFCE)`, `Light`, and `Dark` CSS themes tuned for `1366×768`. |
| **Honest PSS Memory Monitor** | Native Rust `/proc/<pid>/smaps_rollup` reader aggregating the main process **and** all child WebKit helper processes every 20 seconds. |
| **Local Data Only** | Bookmarks (`Ctrl+D`), history, and crash-safe session restore saved atomically under XDG directories. Zero telemetry, zero plaintext passwords. |
| **Security Defaults** | `unsafe_code = "deny"`, strict URL scheme guard (blocks `javascript:`, `vbscript:`, `data:`, `file:`), default-deny permissions (camera/mic/location), TLS verification always enabled, safe download filename sanitization. |

---

## Visual Showcase (12 Previews)

> Concept previews of LIGHTNING Browser's native GTK3 interface, `⋮` main menu, History, Bookmarks, Downloads, Cookies & Clear Data, Music/Media Controls, Private Window, Speedreader, Themes, Settings, and Ultra-Light sleeping-tab engine.

<table>
  <tr>
    <td width="50%" align="center">
      <b>Home / New Tab Page (with <code>+</code> Tab Button)</b><br/>
      <img src="docs/images/home-page.jpg" alt="LIGHTNING Browser Home Page" width="100%"/>
    </td>
    <td width="50%" align="center">
      <b>Three-Dots (<code>⋮</code>) Main Menu</b><br/>
      <img src="docs/images/menu-popover.jpg" alt="LIGHTNING Browser Three-Dots Menu" width="100%"/>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <b>Music / Media Controls (<code>🎵</code> — YouTube, PiP, Speed)</b><br/>
      <img src="docs/images/media-controls.jpg" alt="LIGHTNING Browser Music and Media Controls" width="100%"/>
    </td>
    <td width="50%" align="center">
      <b>History &amp; Bookmarks Manager</b><br/>
      <img src="docs/images/history-bookmarks.jpg" alt="LIGHTNING Browser History and Bookmarks" width="100%"/>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <b>Downloads Manager</b><br/>
      <img src="docs/images/downloads-manager.jpg" alt="LIGHTNING Browser Downloads Manager" width="100%"/>
    </td>
    <td width="50%" align="center">
      <b>Cookies &amp; Clear Browsing Data</b><br/>
      <img src="docs/images/cookies-clear-data.jpg" alt="LIGHTNING Browser Cookies and Clear Data" width="100%"/>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <b>Settings &amp; Privacy Shields</b><br/>
      <img src="docs/images/settings-page.jpg" alt="LIGHTNING Browser Settings & Privacy Shields" width="100%"/>
    </td>
    <td width="50%" align="center">
      <b>Private / Incognito Window</b><br/>
      <img src="docs/images/private-mode.jpg" alt="LIGHTNING Browser Private Window" width="100%"/>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <b>Speedreader Mode</b><br/>
      <img src="docs/images/speedreader-mode.jpg" alt="LIGHTNING Browser Speedreader Mode" width="100%"/>
    </td>
    <td width="50%" align="center">
      <b>Light &amp; Dark Theme Comparison</b><br/>
      <img src="docs/images/themes-preview.jpg" alt="LIGHTNING Browser Light and Dark Themes" width="100%"/>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <b>Ultra-Light Sleeping Tabs &amp; PSS Engine</b><br/>
      <img src="docs/images/sleeping-tabs.jpg" alt="LIGHTNING Browser Sleeping Tabs Architecture" width="75%"/>
    </td>
  </tr>
</table>

---

## Architecture

```mermaid
flowchart TD
    UI["GTK3 Native UI (TabBar, Toolbar, AddressBar, FindBar, Themes)"]
    Core["Browser Core (TabManager, Navigation Guard, Shields, Speedreader)"]
    Privacy["Privacy Engine (Domain Blocker, Allowlist, HTTPS Upgrade, Param Strip)"]
    Perf["Performance Engine (/proc PSS Reader, Sleeping Tabs, Cache Policy)"]
    Store["Local Storage (History, Bookmarks, Atomic Session Restore)"]
    WebKit["WebKit2GTK 4.1 (Single Active Sandboxed WebView)"]

    UI --> Core
    Core --> Privacy
    Core --> Perf
    Core --> Store
    Core --> WebKit
```

---

## Quick Start

### Dependencies (Ubuntu 24.04 / Linux Mint 22.3)

```bash
sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev
```

### Build & Run

```bash
git clone https://github.com/JAHYNGROUPOFTRADERS/lightning-browser.git
cd lightning-browser
cargo build --release --features gui
./target/release/lightning-browser
```

### Install as a Desktop App (no `sudo` required)

Installs the binary to `~/.local/bin/`, SVG icon to `~/.local/share/icons/`, and `.desktop` launcher to `~/.local/share/applications/` so it appears in your app menu:

```bash
./scripts/install.sh target/release/lightning-browser
```

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+L` | Focus address & search bar |
| `Ctrl+T` | Open new tab (`about:home`) |
| `Ctrl+Shift+T` | Reopen recently closed tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+Tab` | Switch to next tab |
| `Ctrl+R` / `F5` | Reload active tab |
| `Ctrl+D` | Toggle bookmark |
| `Ctrl+H` | Open History manager |
| `Ctrl+Shift+B` | Open Bookmarks manager |
| `Ctrl+J` | Open Downloads manager |
| `Ctrl+Shift+Del` | Cookies & Clear Browsing Data |
| `Ctrl+Shift+N` | Open Private / Incognito window |
| `Ctrl+F` | Find in page (`Esc` to close) |
| `Ctrl+P` | Print / Save page as PDF |
| `F11` | Toggle Fullscreen |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset |

---

## Verification & Benchmarking

```bash
cargo fmt --check
cargo clippy --all-targets --features gui -- -D warnings
cargo test --features gui
./scripts/benchmark.sh ./target/release/lightning-browser
```

The benchmark script measures both **RSS** and **PSS** across the main `lightning-browser` process and all child WebKit processes, saving timestamped reports under `docs/benchmarks/`.

---

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Hardware audit & stack design
- [docs/BUILD.md](docs/BUILD.md) — Build instructions & release profile
- [docs/PERFORMANCE.md](docs/PERFORMANCE.md) — Memory strategy & PSS methodology
- [docs/SECURITY.md](docs/SECURITY.md) — Security model & defaults
- [docs/ROADMAP.md](docs/ROADMAP.md) — Future milestones

## License

MIT — see [LICENSE](LICENSE).
