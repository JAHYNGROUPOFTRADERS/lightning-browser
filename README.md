# LIGHTNING Browser

> **"Less RAM. Less Noise. More Web."**

An ultra-lightweight, privacy-first Linux desktop web browser built in **Rust**, **GTK3**, and **WebKit2GTK 4.1**, engineered for older dual-core laptops (verified on Intel Pentium B940, Linux Mint 22.3 XFCE X11).

## Features

- **Ultra-Light Tab Architecture:** Keeps **1 live WebView** active in Ultra-Light Mode. Inactive tabs stay `Unloaded` (💤) with lightweight metadata and restore cleanly on click.
- **Brave-Inspired Shields (`🛡`):**
  - Cycles `Standard` → `Aggressive` → `Off`
  - **HTTPS Auto-Upgrade** for public `http://` URLs (keeps `localhost`/`127.0.0.1` HTTP)
  - **Tracking Query-Parameter Stripping** (`utm_*`, `fbclid`, `gclid`, `msclkid`, `igshid`, `yclid`, etc.)
  - Cosmetic ad-hiding stylesheet injected via WebKit `UserStyleSheet` + compiled content-rule JSON cache
- **Speedreader Mode (`📖`):** One-click distraction-free reader typography (Light & Dark aware).
- **Native Light & Dark Themes (`◐`):** `System (XFCE)`, `Light`, and `Dark` CSS themes.
- **Bookmarks (`☆`/`★`, `Ctrl+D`), Local History & Crash-Safe Session Restore.**
- **Find-in-Page (`Ctrl+F` / `Esc`) & Zoom (`Ctrl++`, `Ctrl+-`, `Ctrl+0`).**
- **Honest PSS Memory Monitor:** Native Rust `/proc/<pid>/smaps_rollup` reader aggregating the main process **and** all child WebKit helper processes every 20 seconds.
- **Security Defaults:** No `unsafe` Rust, strict URL scheme allowlist, default-deny permissions, TLS verification always enabled, safe download filename sanitization, zero telemetry.

## Run

```bash
cargo run --release --features gui
```

## Verify

```bash
cargo fmt --check
cargo clippy --all-targets --features gui -- -D warnings
cargo test --features gui
cargo build --release --features gui
```

## Keyboard Shortcuts

- `Ctrl+L` — Focus address / search bar
- `Ctrl+T` — New tab
- `Ctrl+W` — Close current tab
- `Ctrl+R` — Reload active tab
- `Ctrl+D` — Toggle bookmark
- `Ctrl+F` — Find in page (`Esc` to close)
- `Ctrl++` / `Ctrl+-` / `Ctrl+0` — Zoom in / out / reset

## License

MIT — see [LICENSE](LICENSE).
