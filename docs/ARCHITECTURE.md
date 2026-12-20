# LIGHTNING Browser — Architecture & Phase 0 Audit

## 1. Machine & Environment Audit (Verified)

- **CPU:** Intel(R) Pentium(R) CPU B940 @ 2.00 GHz (2 cores, 2 threads, Sandy Bridge, **no AVX**, SSE4.2 supported)
- **Cache:** 64 KiB L1d (2×32K), 64 KiB L1i (2×32K), 512 KiB L2 (2×256K), 2 MiB L3
- **RAM:** 7.7 GiB total, ~5.0 GiB available, 2.0 GiB swap
- **Disk:** `/dev/sda3` 117 GiB total, ~59 GiB free
- **OS:** Linux Mint 22.3 (Zena), Ubuntu 24.04 (Noble) base, kernel `7.0.0-44-generic` x86_64
- **Display:** X11 (`XDG_SESSION_TYPE=x11`), Desktop: XFCE
- **Rust:** `rustc 1.100.1`, `cargo 1.100.1` (`clippy`, `rustfmt`, `rust-analyzer`, `rust-src` installed)
- **Build Tools:** `gcc 13.3.0`, `g++`, `pkg-config`, `cmake`, `git`

### Native Libraries Status

| Package | Status | Version |
|---|---|---|
| `libsqlite3-dev` | Installed | `3.45.1-1ubuntu2.12` |
| `libssl-dev` | Installed | `3.0.13-0ubuntu3.18` |
| `libglib2.0-dev` | Installed | `2.80.0-6ubuntu3.10` |
| `libgtk-3-0t64` (runtime) | Installed | `3.24.41-4ubuntu1.3` |
| `libwebkit2gtk-4.1-0` (runtime) | Installed | `2.52.6-0ubuntu0.24.04.2` |
| `libgtk-3-dev` | **Missing** | Candidate `3.24.41-4ubuntu1.3` |
| `libwebkit2gtk-4.1-dev` | **Missing** | Candidate `2.52.6-0ubuntu0.24.04.2` |

## 2. Stack Decision: GTK3 + WebKit2GTK 4.1

- **Why not Electron/Chromium?** Too heavy for a 2-core Pentium B940 and low-RAM target.
- **Why not GTK4 + WebKitGTK 6.0?** GTK4 defaults to GPU GSK rendering which adds overhead on older Intel Sandy Bridge integrated graphics under XFCE X11. GTK3 (`3.24`) + WebKit2GTK `4.1` (`2.52.6`) is lighter, battle-tested, and matches the system's existing XFCE desktop stack.
- **Why not a webview-based UI (Wry HTML UI)?** Adds a second WebProcess just to draw tabs and buttons. Native GTK3 widgets use only a few MB.

## 3. Core Subsystems

```
┌──────────────────────────────────────────────────────────┐
│                 GTK3 Native UI (ui/)                     │
│  TabBar  │  Toolbar / AddressBar  │  Settings / Downloads│
└────────────────────────────┬─────────────────────────────┘
                             │ events / commands
┌────────────────────────────▼─────────────────────────────┐
│              Browser Core (app.rs / browser/)            │
│  TabManager (1 live WebView default) │ Navigation Guard  │
│  Downloads (sanitized) │ Permissions (default-deny)      │
└───────┬──────────────────────────┬───────────────┬───────┘
        │                          │               │
┌───────▼──────────┐    ┌──────────▼──────┐  ┌─────▼──────────┐
│ Privacy Engine   │    │ Performance Eng │  │ Storage (SQLite)│
│ adblock-rust     │    │ /proc PSS reader│  │ WAL + Migrations│
│ UserContentFilter│    │ Sleeping tabs   │  │ History/Bmarks  │
│ Allowlist/Stats  │    │ Modes/Cache     │  │ Sessions/Prefs  │
└──────────────────┘    └─────────────────┘  └────────────────┘
        │
┌───────▼──────────────────────────────────────────────────┐
│            WebKit2GTK 4.1 (Single Active WebView)        │
│    WebKitWebProcess (sandboxed) + WebKitNetworkProcess   │
└──────────────────────────────────────────────────────────┘
```

## 4. Key Engineering Additions (Performance & Reliability)

1. **Pure-Rust Core Decoupling:** Core modules (`config`, `tabs`, `navigation`, `privacy`, `performance`, `storage`) compile and run unit tests without GTK/WebKit headers.
2. **Hybrid Adblock Path:** `adblock-rust` handles rule management, allowlists, per-site toggles, and unit-testable classification; WebKit's native `UserContentFilterStore` enforces subresource blocking inside the WebProcess with near-zero IPC overhead.
3. **In-Process PSS Accounting:** Reads `/proc/<pid>/smaps_rollup` across the entire process tree (`lightning-browser` + child WebKit helper processes) to report real PSS honestly.
4. **Sandy Bridge / XFCE Toggle:** Exposes a safe GPU compositing compatibility toggle (`WEBKIT_DISABLE_COMPOSITING_MODE=1`) for old Intel Gen6 iGPUs.
5. **Security Defaults:** Strict URL scheme filtering, TLS verification always enabled, default-deny permissions, sanitized download filenames, no plaintext passwords, zero telemetry.
