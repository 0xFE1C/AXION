//! Canonical Rust Core <-> Slint UI IPC commands and keyboard shortcut mapping
//! (`api.yaml` Section A, `04-uiux.md` Section 4).

use crate::{AppRoute, ApprovalStatus, ExecutionMode, IdBytes, PermissionTier, ReasoningEffort};
use serde::{Deserialize, Serialize};

/// Bounded command channel capacity from Slint UI -> `axion-core` (`api.yaml` Section A).
pub const UI_COMMAND_CHANNEL_CAPACITY: usize = 256;

/// Commands dispatched asynchronously from Slint UI callbacks into `axion-core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiCommand {
    SessionCreate {
        workspace_id: Option<IdBytes>,
        execution_mode: ExecutionMode,
        permission_tier: PermissionTier,
    },
    SessionSelect {
        session_id: IdBytes,
    },
    ComposerSubmit {
        session_id: IdBytes,
        prompt_text: String,
        execution_mode: ExecutionMode,
        permission_tier: PermissionTier,
        provider_id: String,
        model_id: String,
        reasoning_effort: ReasoningEffort,
    },
    ComposerCancelTurn {
        session_id: IdBytes,
    },
    ToggleSidebar,
    ToggleRightPane,
    OpenCommandPalette,
    NavigateRoute(AppRoute),
    ToggleBrowserPicker {
        session_id: IdBytes,
        enabled: bool,
    },
    ForceCompaction {
        session_id: IdBytes,
    },
    ApprovalDecide {
        approval_id: IdBytes,
        decision: ApprovalStatus,
    },
    HardwareKillSwitchTriggered,
}

/// Maps normalized keyboard shortcut tokens (`"Ctrl+N"`, `"Ctrl+K"`, `"Ctrl+B"`, `"Ctrl+,"`,
/// `"Ctrl+Shift+M"`, `"Ctrl+Shift+Esc"`, etc.) into canonical [`UiCommand`]s (`04-uiux.md` Section 4).
#[must_use]
pub fn resolve_shortcut_command(
    shortcut: &str,
    active_session: Option<IdBytes>,
    default_mode: ExecutionMode,
    default_tier: PermissionTier,
) -> Option<UiCommand> {
    match shortcut.trim() {
        "Ctrl+Shift+Esc" | "Cmd+Shift+." => Some(UiCommand::HardwareKillSwitchTriggered),
        "Ctrl+N" | "Cmd+N" => Some(UiCommand::SessionCreate {
            workspace_id: None,
            execution_mode: default_mode,
            permission_tier: default_tier,
        }),
        "Ctrl+K" | "Cmd+K" => Some(UiCommand::OpenCommandPalette),
        "Ctrl+B" | "Cmd+B" => Some(UiCommand::ToggleSidebar),
        "Ctrl+\\" | "Cmd+\\" => Some(UiCommand::ToggleRightPane),
        "Ctrl+Shift+M" | "Cmd+Shift+M" => Some(UiCommand::NavigateRoute(AppRoute::MissionControl)),
        "Ctrl+," | "Cmd+," => Some(UiCommand::NavigateRoute(AppRoute::Settings)),
        "Ctrl+Shift+C" | "Cmd+Shift+C" => {
            active_session.map(|session_id| UiCommand::ForceCompaction { session_id })
        }
        "Ctrl+Shift+P" | "Cmd+Shift+P" => {
            active_session.map(|session_id| UiCommand::ToggleBrowserPicker {
                session_id,
                enabled: true,
            })
        }
        _ => None,
    }
}

/// First-class Command Palette action descriptor (`REQ-001-04`, `AC-001-04`, `AC-001-07`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteAction {
    pub id: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub shortcut: &'static str,
    pub keywords: &'static str,
}

/// Complete catalog of user-facing actions reachable from Ctrl/Cmd+K Command Palette & keyboard.
#[must_use]
pub const fn command_palette_catalog() -> &'static [CommandPaletteAction] {
    &[
        CommandPaletteAction {
            id: "new_session",
            label: "New Session",
            category: "Session",
            shortcut: "Ctrl+N",
            keywords: "chat create tab start conversation",
        },
        CommandPaletteAction {
            id: "open_home",
            label: "Go to Home",
            category: "Navigation",
            shortcut: "Ctrl+Shift+H",
            keywords: "landing composer quick actions",
        },
        CommandPaletteAction {
            id: "open_workbench",
            label: "Open Workbench",
            category: "Navigation",
            shortcut: "Ctrl+Shift+W",
            keywords: "session split pane dock timeline",
        },
        CommandPaletteAction {
            id: "open_mission_control",
            label: "Open Mission Control",
            category: "Navigation",
            shortcut: "Ctrl+Shift+M",
            keywords: "approvals agent teams automations queue",
        },
        CommandPaletteAction {
            id: "open_settings",
            label: "Open Settings & Connection Center",
            category: "Navigation",
            shortcut: "Ctrl+,",
            keywords: "preferences theme language providers models telemetry updates",
        },
        CommandPaletteAction {
            id: "toggle_sidebar",
            label: "Toggle Sidebar",
            category: "Layout",
            shortcut: "Ctrl+B",
            keywords: "navigation rail workspace tree collapse",
        },
        CommandPaletteAction {
            id: "toggle_right_dock",
            label: "Toggle Right Dock",
            category: "Layout",
            shortcut: "Ctrl+\\",
            keywords: "inspector diff browser emulator artifacts codegraph",
        },
        CommandPaletteAction {
            id: "force_compaction",
            label: "Force Context Compaction",
            category: "Context",
            shortcut: "Ctrl+Shift+C",
            keywords: "memory l1 l2 l3 summarize token budget",
        },
        CommandPaletteAction {
            id: "toggle_browser_picker",
            label: "Toggle Browser Click-to-Edit Picker",
            category: "Runtimes",
            shortcut: "Ctrl+Shift+P",
            keywords: "dom inspector cdp webview highlight",
        },
        CommandPaletteAction {
            id: "toggle_voice_input",
            label: "Start / Stop Local Voice Dictation",
            category: "Voice",
            shortcut: "Alt+V",
            keywords: "microphone whisper local speech indonesian",
        },
        CommandPaletteAction {
            id: "hardware_kill_switch",
            label: "Emergency Hardware Kill Switch",
            category: "Safety",
            shortcut: "Ctrl+Shift+Esc",
            keywords: "abort stop cancel desktop computer use",
        },
    ]
}

/// Fuzzy-searches [`command_palette_catalog`] (exact substring first, then ordered subsequence).
#[must_use]
pub fn fuzzy_search_command_palette(query: &str) -> Vec<&'static CommandPaletteAction> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return command_palette_catalog().iter().collect();
    }
    let mut scored: Vec<(u8, &'static CommandPaletteAction)> = Vec::new();
    for action in command_palette_catalog() {
        let haystack = format!(
            "{} {} {} {}",
            action.label.to_ascii_lowercase(),
            action.category.to_ascii_lowercase(),
            action.shortcut.to_ascii_lowercase(),
            action.keywords.to_ascii_lowercase()
        );
        if haystack.contains(&q) {
            scored.push((0, action));
        } else if is_fuzzy_subsequence(&q, &haystack) {
            scored.push((1, action));
        }
    }
    scored.sort_by_key(|(rank, _)| *rank);
    scored.into_iter().map(|(_, a)| a).collect()
}

fn is_fuzzy_subsequence(needle: &str, haystack: &str) -> bool {
    let mut hay = haystack.chars();
    for ch in needle.chars().filter(|c| !c.is_whitespace()) {
        if !hay.any(|h| h == ch) {
            return false;
        }
    }
    true
}

/// Executes a selected Command Palette action ID into its canonical [`UiCommand`].
#[must_use]
pub fn execute_palette_action(
    action_id: &str,
    active_session: Option<IdBytes>,
    default_mode: ExecutionMode,
    default_tier: PermissionTier,
) -> Option<UiCommand> {
    match action_id {
        "new_session" => Some(UiCommand::SessionCreate {
            workspace_id: None,
            execution_mode: default_mode,
            permission_tier: default_tier,
        }),
        "open_home" => Some(UiCommand::NavigateRoute(AppRoute::Home)),
        "open_workbench" => Some(UiCommand::NavigateRoute(AppRoute::Workbench)),
        "open_mission_control" => Some(UiCommand::NavigateRoute(AppRoute::MissionControl)),
        "open_settings" => Some(UiCommand::NavigateRoute(AppRoute::Settings)),
        "toggle_sidebar" => Some(UiCommand::ToggleSidebar),
        "toggle_right_dock" => Some(UiCommand::ToggleRightPane),
        "force_compaction" => {
            active_session.map(|session_id| UiCommand::ForceCompaction { session_id })
        }
        "toggle_browser_picker" => {
            active_session.map(|session_id| UiCommand::ToggleBrowserPicker {
                session_id,
                enabled: true,
            })
        }
        "hardware_kill_switch" => Some(UiCommand::HardwareKillSwitchTriggered),
        _ => None,
    }
}

/// Authoritative contract for every disabled-capable UI control (`REQ-001-05`, `AC-001-05`, `AC-001-08`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisabledControlSpec {
    pub id: &'static str,
    pub surface: &'static str,
    pub reason: &'static str,
    pub next_action: &'static str,
}

/// Enumerates every disabled-capable UI control across the AXION shell so automated audits
/// guarantee zero dead-end disabled controls (`AC-001-08`).
#[must_use]
pub const fn disabled_control_catalog() -> &'static [DisabledControlSpec] {
    &[
        DisabledControlSpec {
            id: "composer.send",
            surface: "UnifiedComposer",
            reason: "Type a message or attach a file before sending.",
            next_action: "Focus the composer input box and enter a prompt.",
        },
        DisabledControlSpec {
            id: "composer.voice",
            surface: "UnifiedComposer",
            reason: "Microphone permission has not been granted for local voice dictation (Alt+V).",
            next_action: "Open Settings -> Voice & Privacy to grant microphone access.",
        },
        DisabledControlSpec {
            id: "settings.connection_oauth",
            surface: "ConnectionCenter",
            reason: "OAuth loopback sign-in is disabled for this provider or unavailable offline.",
            next_action: "Select the next Connection Ladder level (API key or local Ollama).",
        },
        DisabledControlSpec {
            id: "runtime.android_kvm_accel",
            surface: "MobileVirtualDevices",
            reason: "Hardware virtualization (KVM/WHPX/HVF) is unavailable on this host.",
            next_action: "Switch to software emulation or pair a physical Android device over ADB/Wi-Fi.",
        },
        DisabledControlSpec {
            id: "runtime.ios_local_sim",
            surface: "RemoteDevices",
            reason: "Local Xcode Simulator requires macOS; unavailable on Linux/Windows.",
            next_action: "Configure a Remote Mac SSH bridge in Settings -> Remote Devices.",
        },
        DisabledControlSpec {
            id: "release.public_publish",
            surface: "ReleasePackager",
            reason: "OS signing certificates (Authenticode / Apple Developer ID / Ed25519) are not configured.",
            next_action: "Configure signing secrets in CI or distribute the clearly marked UNSIGNED-INTERNAL-ONLY build internally.",
        },
        DisabledControlSpec {
            id: "crash.send_report",
            surface: "CrashDiagnostics",
            reason: "Crash reports stay local until reviewed and explicitly approved.",
            next_action: "Inspect the redacted local crash report and check 'Approve submission'.",
        },
    ]
}

/// Audits [`disabled_control_catalog`] and returns any control IDs missing a reason or next action.
#[must_use]
pub fn audit_disabled_controls() -> Vec<&'static str> {
    disabled_control_catalog()
        .iter()
        .filter(|spec| spec.reason.trim().is_empty() || spec.next_action.trim().is_empty())
        .map(|spec| spec.id)
        .collect()
}
