//! Zero-Android-Studio standalone SDK/AVD manager, hypervisor detector, gRPC/`scrcpy` frame
//! stream, UIAutomator & Logcat parsers (`T022`, `ADR-005`, `INV-014`).

use crate::{HostHypervisor, MobileError};
use axion_storage::schema::{RuntimeDeviceKind, RuntimeDeviceRecord};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Returns the canonical Zero-Android-Studio CLI toolchain path (`~/.axion/toolchains/android/`).
#[must_use]
pub fn default_android_toolchain_root() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".axion")
        .join("toolchains")
        .join("android")
}

/// Live preflight status returned by `mobile.android.toolchain_status` (`api.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidToolchainStatus {
    pub toolchain_root: PathBuf,
    pub installed: bool,
    pub hypervisor: HostHypervisor,
    pub hypervisor_remediation: Option<String>,
    pub installed_packages: Vec<String>,
}

/// Transport backing live frame streaming into Slint `SharedPixelBuffer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidStreamTransport {
    Grpc,
    Scrcpy,
}

/// Parsed emulator discovery metadata from `pid_<pid>.ini` (`PIT-011`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmulatorGrpcDiscovery {
    pub grpc_port: u16,
    pub grpc_token: Option<String>,
}

/// Bidirectional input event forwarded from Slint viewport to Android AVD / iOS simulator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MobileInputEvent {
    Tap {
        x: f32,
        y: f32,
    },
    Swipe {
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        duration_ms: u32,
    },
    KeyPress {
        key_code: String,
    },
    TextInput {
        text: String,
    },
    Rotate,
    Back,
    Home,
}

/// Double-buffered RGBA frame ready to blit into Slint GPU textures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobileRgbaFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Parsed Android UIAutomator hierarchy element for AI visual/structural testing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiAutomatorElement {
    pub resource_id: String,
    pub text: String,
    pub class_name: String,
    pub bounds: String,
    pub clickable: bool,
}

/// Filtered Logcat severity level (`api.yaml` `mobile.android.logcat_stream`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LogcatLevel {
    V = 1,
    D = 2,
    I = 3,
    W = 4,
    E = 5,
    F = 6,
}

/// Probes host hardware virtualization (`KVM` / `HVF` / `WHPX`) with actionable remediation (`PIT-010`).
#[must_use]
pub fn detect_host_hypervisor() -> (HostHypervisor, Option<String>) {
    #[cfg(target_os = "linux")]
    {
        let kvm = Path::new("/dev/kvm");
        if kvm.exists() {
            if std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(kvm)
                .is_ok()
            {
                return (HostHypervisor::Kvm, None);
            }
            return (
                HostHypervisor::Unavailable,
                Some(
                    "Linux /dev/kvm exists but lacks user R/W permission. Run: sudo usermod -aG kvm $USER && newgrp kvm"
                        .to_string(),
                ),
            );
        }
        (
            HostHypervisor::Unavailable,
            Some(
                "Enable CPU VT-x/AMD-V in BIOS and load kvm_intel/kvm_amd kernel module."
                    .to_string(),
            ),
        )
    }

    #[cfg(target_os = "macos")]
    {
        let ok = std::process::Command::new("sysctl")
            .args(["-n", "kern.hv_support"])
            .output()
            .ok()
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "1");
        if ok {
            (HostHypervisor::Hvf, None)
        } else {
            (
                HostHypervisor::Unavailable,
                Some(
                    "macOS Hypervisor.framework (kern.hv_support) is unavailable on this host."
                        .to_string(),
                ),
            )
        }
    }

    #[cfg(target_os = "windows")]
    {
        (
            HostHypervisor::Whpx,
            Some("Ensure Windows Hypervisor Platform (WHPX) or Android Emulator Hypervisor Driver (AEHD) is enabled in Windows Features.".to_string()),
        )
    }
}

/// Inspects standalone CLI SDK layout under `toolchain_root` (zero Android Studio required).
#[must_use]
pub fn inspect_android_toolchain(toolchain_root: &Path) -> AndroidToolchainStatus {
    let (hypervisor, hypervisor_remediation) = detect_host_hypervisor();
    let mut packages = Vec::new();

    for (subdir, pkg_name) in [
        ("cmdline-tools/latest/bin", "cmdline-tools;latest"),
        ("platform-tools", "platform-tools"),
        ("emulator", "emulator"),
        ("system-images", "system-images"),
    ] {
        if toolchain_root.join(subdir).exists() {
            packages.push(pkg_name.to_string());
        }
    }

    let installed = packages.iter().any(|p| p == "cmdline-tools;latest")
        && packages.iter().any(|p| p == "platform-tools");

    AndroidToolchainStatus {
        toolchain_root: toolchain_root.to_path_buf(),
        installed,
        hypervisor,
        hypervisor_remediation,
        installed_packages: packages,
    }
}

/// Scaffolds the standalone `~/.axion/toolchains/android/` directory structure and registers
/// an AVD profile in `redb` (`TABLE_RUNTIME_DEVICES`) strictly without Android Studio (`INV-014`).
pub fn provision_standalone_layout(
    store: &AxionStore,
    toolchain_root: &Path,
    avd_name: &str,
    api_level: u32,
    abi: &str,
) -> Result<RuntimeDeviceRecord, MobileError> {
    if toolchain_root
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("android studio")
    {
        return Err(MobileError::AndroidToolchain(
            "INV-014 violation: toolchain must stay isolated under ~/.axion/toolchains/android/"
                .to_string(),
        ));
    }

    for rel in [
        "cmdline-tools/latest/bin",
        "platform-tools",
        "emulator",
        "avds",
    ] {
        std::fs::create_dir_all(toolchain_root.join(rel))
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
    }

    let device_id = format!("android-avd:{avd_name}");
    let rec = RuntimeDeviceRecord {
        device_id: device_id.clone(),
        kind: RuntimeDeviceKind::AndroidAvd,
        display_name: format!("{avd_name} (API {api_level} · {abi})"),
        target_spec_json: serde_json::json!({
            "avd_name": avd_name,
            "api_level": api_level,
            "abi": abi,
            "toolchain_root": toolchain_root.display().to_string(),
            "zero_android_studio": true
        })
        .to_string(),
        last_status: "provisioned".to_string(),
        updated_at_ms: now_ms(),
    };
    store.upsert_runtime_device(&rec)?;
    Ok(rec)
}

/// Parses `pid_<pid>.ini` emulator runtime discovery file for gRPC port & bearer token (`PIT-011`).
pub fn parse_emulator_grpc_ini(ini: &str) -> Result<EmulatorGrpcDiscovery, MobileError> {
    let mut port = None;
    let mut token = None;
    for line in ini.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "grpc.port" => {
                    port = v.trim().parse::<u16>().ok();
                }
                "grpc.token" => {
                    let t = v.trim();
                    if !t.is_empty() {
                        token = Some(t.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    let grpc_port = port.ok_or_else(|| {
        MobileError::AndroidStream("missing grpc.port in emulator discovery ini".to_string())
    })?;
    Ok(EmulatorGrpcDiscovery {
        grpc_port,
        grpc_token: token,
    })
}

/// Converts a [`MobileInputEvent`] into deterministic ADB shell input arguments.
#[must_use]
pub fn input_event_to_adb_args(event: &MobileInputEvent) -> Vec<String> {
    match event {
        MobileInputEvent::Tap { x, y } => vec![
            "shell".into(),
            "input".into(),
            "tap".into(),
            format!("{}", x.round() as i32),
            format!("{}", y.round() as i32),
        ],
        MobileInputEvent::Swipe {
            x,
            y,
            x2,
            y2,
            duration_ms,
        } => vec![
            "shell".into(),
            "input".into(),
            "swipe".into(),
            format!("{}", x.round() as i32),
            format!("{}", y.round() as i32),
            format!("{}", x2.round() as i32),
            format!("{}", y2.round() as i32),
            duration_ms.to_string(),
        ],
        MobileInputEvent::KeyPress { key_code } => {
            vec![
                "shell".into(),
                "input".into(),
                "keyevent".into(),
                key_code.clone(),
            ]
        }
        MobileInputEvent::TextInput { text } => {
            vec!["shell".into(), "input".into(), "text".into(), text.clone()]
        }
        MobileInputEvent::Back => {
            vec![
                "shell".into(),
                "input".into(),
                "keyevent".into(),
                "KEYCODE_BACK".into(),
            ]
        }
        MobileInputEvent::Home => {
            vec![
                "shell".into(),
                "input".into(),
                "keyevent".into(),
                "KEYCODE_HOME".into(),
            ]
        }
        MobileInputEvent::Rotate => vec![
            "shell".into(),
            "settings".into(),
            "put".into(),
            "system".into(),
            "user_rotation".into(),
            "1".into(),
        ],
    }
}

/// Extracts interactive UI nodes from an Android `uiautomator dump` XML string.
#[must_use]
pub fn parse_uiautomator_nodes(xml: &str) -> Vec<UiAutomatorElement> {
    let mut nodes = Vec::new();
    for segment in xml.split("<node ").skip(1) {
        let header = segment.split('>').next().unwrap_or("");
        nodes.push(UiAutomatorElement {
            resource_id: extract_xml_attr(header, "resource-id"),
            text: extract_xml_attr(header, "text"),
            class_name: extract_xml_attr(header, "class"),
            bounds: extract_xml_attr(header, "bounds"),
            clickable: extract_xml_attr(header, "clickable") == "true",
        });
    }
    nodes
}

/// Filters `adb logcat` lines by severity threshold and optional package/tag filter.
#[must_use]
pub fn filter_logcat_lines(
    raw_logcat: &str,
    min_level: LogcatLevel,
    package_filter: Option<&str>,
) -> Vec<String> {
    raw_logcat
        .lines()
        .filter(|line| {
            let level = parse_logcat_level(line).unwrap_or(LogcatLevel::I);
            let pkg_ok = package_filter.is_none_or(|p| line.contains(p));
            level >= min_level && pkg_ok
        })
        .map(ToString::to_string)
        .collect()
}

fn parse_logcat_level(line: &str) -> Option<LogcatLevel> {
    for tok in line.split_whitespace() {
        match tok {
            "V" => return Some(LogcatLevel::V),
            "D" => return Some(LogcatLevel::D),
            "I" => return Some(LogcatLevel::I),
            "W" => return Some(LogcatLevel::W),
            "E" => return Some(LogcatLevel::E),
            "F" => return Some(LogcatLevel::F),
            _ => {}
        }
    }
    None
}

fn extract_xml_attr(tag: &str, attr: &str) -> String {
    let needle = format!("{attr}=\"");
    tag.find(&needle)
        .and_then(|start| {
            let rest = &tag[start + needle.len()..];
            rest.find('"').map(|end| rest[..end].to_string())
        })
        .unwrap_or_default()
}
