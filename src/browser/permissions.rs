//! Default-deny site permission policy.

use serde::{Deserialize, Serialize};

/// Sensitive browser permissions requested by websites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
    Clipboard,
}

impl PermissionKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::Microphone => "Microphone",
            Self::Geolocation => "Location",
            Self::Notifications => "Notifications",
            Self::Clipboard => "Clipboard",
        }
    }
}

/// Decision for a site permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    #[default]
    Deny,
    Allow,
    Ask,
}
