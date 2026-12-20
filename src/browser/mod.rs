//! Core browser subsystems.

pub mod downloads;
pub mod home;
pub mod media;
pub mod navigation;
pub mod permissions;
pub mod tabs;

#[cfg(feature = "gui")]
pub mod engine;
