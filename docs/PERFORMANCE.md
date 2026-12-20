# Performance Strategy

## Memory Accounting (Honest PSS)

LIGHTNING measures **PSS (Proportional Set Size)** using Linux's `/proc/<pid>/smaps_rollup` across:
1. Main `lightning-browser` Rust/GTK3 process.
2. All descendant helper processes (`WebKitWebProcess`, `WebKitNetworkProcess`, etc.).

The 200 MB figure is an **experimental optimization target**, not an unconditional guarantee for heavy modern JavaScript applications.

## Operating Modes

| Mode | Max Live WebViews | Auto-Sleep Idle | Cache Policy |
|---|---|---|---|
| **Ultra-Light** (default) | 1 | 120 s | `DocumentViewer` |
| **Balanced** | 2 | 300 s | `WebBrowser` |
| **Performance** | 4 | 900 s | `WebBrowser` |

## Intel Sandy Bridge (Pentium B940) Tuning

- **No AVX assumed** in build flags.
- **GTK3 + WebKit2GTK 4.1** avoids GTK4 GPU GSK overhead on XFCE X11.
- **Optional compatibility flag:** set `disable_gpu_compositing = true` in `~/.config/lightning-browser/config.toml` to export `WEBKIT_DISABLE_COMPOSITING_MODE=1`.
- **Zero busy polling:** status monitor updates every 20 seconds.
