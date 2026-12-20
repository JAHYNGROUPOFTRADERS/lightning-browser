//! Local browser data persistence (history, bookmarks, sessions).
//!
//! Uses atomic write-to-temp + rename persistence in the XDG data directory.
//! Never stores plaintext passwords or telemetry.

pub mod bookmarks;
pub mod database;
pub mod history;
pub mod sessions;
