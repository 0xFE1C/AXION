//! Cross-platform OS Accessibility Tree inspection & VLM Vision Grounding fallback (`T024`, `ADR-008`).

use serde::{Deserialize, Serialize};

/// Native OS Accessibility backend selected per desktop platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yBackend {
    WindowsUia,
    MacOsAxUi,
    LinuxAtSpi2,
}

impl A11yBackend {
    /// Returns the compile-time OS Accessibility backend for this host.
    #[must_use]
    pub const fn host_default() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::WindowsUia
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOsAxUi
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            Self::LinuxAtSpi2
        }
    }
}

/// Bounding rectangle in desktop screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Top-level desktop window descriptor (`api.yaml` `DesktopWindowInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopWindowInfo {
    pub window_id: String,
    pub pid: u32,
    pub title: String,
    pub process_name: String,
    pub bounds: WindowBounds,
}

/// Structured OS Accessibility Tree node (`api.yaml` `A11yNode`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct A11yNode {
    pub node_id: String,
    pub role: String,
    pub name: String,
    pub value: Option<String>,
    pub bounds: WindowBounds,
    pub actions: Vec<String>,
    pub children: Vec<A11yNode>,
}

impl A11yNode {
    /// Depth-first search for a widget matching semantic `role` and `name` substring.
    #[must_use]
    pub fn find_by_role_and_name(&self, role: &str, name_substr: &str) -> Option<&Self> {
        let needle = name_substr.to_ascii_lowercase();
        if self.role.eq_ignore_ascii_case(role) && self.name.to_ascii_lowercase().contains(&needle)
        {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_by_role_and_name(role, name_substr) {
                return Some(found);
            }
        }
        None
    }
}

/// VLM coordinate grounding fallback for opaque GPU canvases (Slint/Skia/OpenGL).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisionGroundingResult {
    pub x: i32,
    pub y: i32,
    pub confidence: f32,
    pub screenshot_path: String,
}
