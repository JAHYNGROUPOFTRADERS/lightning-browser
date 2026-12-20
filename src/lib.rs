//! LIGHTNING Browser — core library.
//!
//! "Less RAM. Less Noise. More Web."
//!
//! The pure-Rust core modules (`config`, `error`, `browser::navigation`,
//! `browser::tabs`, `browser::downloads`, `browser::permissions`, `privacy`,
//! `performance`, `storage`) compile and test without GTK/WebKit headers.
//! The native GTK3 + WebKit2GTK 4.1 frontend is enabled with `--features gui`.

pub mod browser;
pub mod config;
pub mod error;
pub mod performance;
pub mod privacy;
pub mod storage;

#[cfg(feature = "gui")]
pub mod app;
#[cfg(feature = "gui")]
pub mod ui;
