//! Real per-OS hardware virtualization acceleration probe (`REQ-011-02`, `REQ-011-08`, `ADR-0012`,
//! fixes GitHub Issue `#4` `[R00/R07]` where Windows previously hardcoded `HostHypervisor::Whpx`).

use crate::HostHypervisor;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Target host OS classification used by deterministic probe evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostOsKind {
    Linux,
    MacOs,
    Windows,
}

impl HostOsKind {
    /// Returns the compiled host OS.
    #[must_use]
    pub const fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Self::Linux
        }
    }
}

/// High-level readiness classification mandated by `AC-011-02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccelerationReadiness {
    /// Hardware virtualization is active and immediately usable.
    Supported,
    /// CPU supports virtualization, but OS permission or optional feature needs user action.
    Fixable,
    /// Hardware virtualization is unavailable (e.g. nested VM or disabled VT-x/AMD-V); only slow
    /// software emulation or a physical USB/WiFi device can run.
    SoftwareOnly,
}

/// Structured acceleration probe report (`REQ-011-02`, `AC-011-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccelerationReport {
    pub os: HostOsKind,
    pub readiness: AccelerationReadiness,
    pub hypervisor: HostHypervisor,
    pub reason: String,
    pub remediation_steps: Vec<String>,
    /// Plain slow-speed warning displayed whenever software emulation is the only local option.
    pub software_warning: Option<String>,
    /// True when physical device USB/WiFi QR pairing should be offered prominently (`REQ-011-08`).
    pub recommend_physical_device: bool,
}

/// Raw OS probe readings separated from classification so every OS path is deterministically
/// testable on Linux, Windows, and macOS CI (`TST-011-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostProbeSnapshot {
    pub os: HostOsKind,
    /// Linux: `/dev/kvm` exists.
    pub linux_kvm_exists: bool,
    /// Linux: current user can open `/dev/kvm` with R/W permissions.
    pub linux_kvm_rw: bool,
    /// Linux: `/proc/cpuinfo` shows `vmx` or `svm` virtualization extensions.
    pub linux_cpu_virt_flag: bool,
    /// macOS: `sysctl -n kern.hv_support` equals `"1"`.
    pub macos_hv_support: bool,
    /// Windows: WHPX (`HypervisorPlatform`) optional feature / hypervisor is verified active.
    pub windows_whpx_enabled: bool,
    /// Windows: CPU virtualization firmware is enabled, so WHPX can be enabled by the user.
    pub windows_cpu_virt_capable: bool,
    /// Windows: running inside a guest VM without nested virtualization.
    pub windows_inside_guest_vm: bool,
    /// Optional raw output of `emulator -accel-check` if an emulator binary is already installed.
    pub emulator_accel_check_output: Option<String>,
}

/// Classifies a [`HostProbeSnapshot`] into a deterministic [`AccelerationReport`].
#[must_use]
pub fn evaluate_host_probe(snapshot: &HostProbeSnapshot) -> AccelerationReport {
    // If `emulator -accel-check` succeeded cleanly, honor its sanctioned probe output (`R07`).
    if let Some(ref raw) = snapshot.emulator_accel_check_output
        && let Some(parsed) = parse_accel_check_output(snapshot.os, raw)
    {
        return parsed;
    }

    match snapshot.os {
        HostOsKind::Linux => {
            if snapshot.linux_kvm_exists && snapshot.linux_kvm_rw {
                AccelerationReport {
                    os: HostOsKind::Linux,
                    readiness: AccelerationReadiness::Supported,
                    hypervisor: HostHypervisor::Kvm,
                    reason: "Linux KVM (/dev/kvm) is available with read/write permission."
                        .to_string(),
                    remediation_steps: vec![],
                    software_warning: None,
                    recommend_physical_device: false,
                }
            } else if snapshot.linux_kvm_exists {
                AccelerationReport {
                    os: HostOsKind::Linux,
                    readiness: AccelerationReadiness::Fixable,
                    hypervisor: HostHypervisor::Unavailable,
                    reason: "Linux /dev/kvm exists, but the current user lacks R/W permission."
                        .to_string(),
                    remediation_steps: vec![
                        "sudo usermod -aG kvm $USER".to_string(),
                        "Log out and back in (or run `newgrp kvm`), then re-check acceleration."
                            .to_string(),
                    ],
                    software_warning: Some(
                        "Software emulation is available immediately, but runs significantly slower than KVM."
                            .to_string(),
                    ),
                    recommend_physical_device: true,
                }
            } else if snapshot.linux_cpu_virt_flag {
                AccelerationReport {
                    os: HostOsKind::Linux,
                    readiness: AccelerationReadiness::Fixable,
                    hypervisor: HostHypervisor::Unavailable,
                    reason: "CPU exposes VT-x/AMD-V, but /dev/kvm is not loaded.".to_string(),
                    remediation_steps: vec![
                        "Load the kernel module: `sudo modprobe kvm_intel` or `sudo modprobe kvm_amd`."
                            .to_string(),
                        "Ensure virtualization is enabled in UEFI/BIOS.".to_string(),
                    ],
                    software_warning: Some(
                        "Without /dev/kvm, local AVDs must run in slow software emulation mode."
                            .to_string(),
                    ),
                    recommend_physical_device: true,
                }
            } else {
                AccelerationReport {
                    os: HostOsKind::Linux,
                    readiness: AccelerationReadiness::SoftwareOnly,
                    hypervisor: HostHypervisor::Unavailable,
                    reason: "Hardware virtualization (/dev/kvm and CPU vmx/svm flags) is unavailable on this host."
                        .to_string(),
                    remediation_steps: vec![
                        "Enable Intel VT-x or AMD-V in UEFI/BIOS if running on bare metal."
                            .to_string(),
                        "Or pair a physical Android device over USB or WiFi QR for full speed."
                            .to_string(),
                    ],
                    software_warning: Some(
                        "Only slow software emulation (-accel off, SwiftShader) is possible locally; boot and frame rates will be degraded."
                            .to_string(),
                    ),
                    recommend_physical_device: true,
                }
            }
        }
        HostOsKind::MacOs => {
            if snapshot.macos_hv_support {
                AccelerationReport {
                    os: HostOsKind::MacOs,
                    readiness: AccelerationReadiness::Supported,
                    hypervisor: HostHypervisor::Hvf,
                    reason: "macOS Hypervisor.framework (kern.hv_support=1) is active.".to_string(),
                    remediation_steps: vec![],
                    software_warning: None,
                    recommend_physical_device: false,
                }
            } else {
                AccelerationReport {
                    os: HostOsKind::MacOs,
                    readiness: AccelerationReadiness::SoftwareOnly,
                    hypervisor: HostHypervisor::Unavailable,
                    reason: "macOS Hypervisor.framework (kern.hv_support=0) is unavailable on this host (common inside non-nested VMs)."
                        .to_string(),
                    remediation_steps: vec![
                        "Run AXION on native Apple Silicon or Intel macOS 13+ hardware for Hypervisor.framework."
                            .to_string(),
                        "Or connect a physical Android device over USB or WiFi QR.".to_string(),
                    ],
                    software_warning: Some(
                        "Only slow software emulation is possible locally on this host."
                            .to_string(),
                    ),
                    recommend_physical_device: true,
                }
            }
        }
        HostOsKind::Windows => {
            if snapshot.windows_whpx_enabled {
                AccelerationReport {
                    os: HostOsKind::Windows,
                    readiness: AccelerationReadiness::Supported,
                    hypervisor: HostHypervisor::Whpx,
                    reason: "Windows Hypervisor Platform (WHPX) is verified active.".to_string(),
                    remediation_steps: vec![],
                    software_warning: None,
                    recommend_physical_device: false,
                }
            } else if snapshot.windows_cpu_virt_capable && !snapshot.windows_inside_guest_vm {
                AccelerationReport {
                    os: HostOsKind::Windows,
                    readiness: AccelerationReadiness::Fixable,
                    hypervisor: HostHypervisor::Unavailable,
                    reason: "CPU virtualization is present, but Windows Hypervisor Platform (WHPX) is not enabled (note: HAXM is dropped and AEHD sunsets 2026-12-31)."
                        .to_string(),
                    remediation_steps: vec![
                        "Run elevated: `dism /online /enable-feature /featurename:HypervisorPlatform /all`"
                            .to_string(),
                        "Reboot Windows, then re-run acceleration detection.".to_string(),
                    ],
                    software_warning: Some(
                        "Until WHPX is enabled, local AVDs must run in slow software emulation mode."
                            .to_string(),
                    ),
                    recommend_physical_device: true,
                }
            } else {
                let reason = if snapshot.windows_inside_guest_vm {
                    "Windows is running inside a guest VM without nested WHPX virtualization."
                        .to_string()
                } else {
                    "Windows Hypervisor Platform (WHPX) and CPU virtualization extensions are unavailable."
                        .to_string()
                };
                AccelerationReport {
                    os: HostOsKind::Windows,
                    readiness: AccelerationReadiness::SoftwareOnly,
                    hypervisor: HostHypervisor::Unavailable,
                    reason,
                    remediation_steps: vec![
                        "Enable Intel VT-x/AMD-V in UEFI/BIOS and enable Windows Hypervisor Platform on bare-metal Windows 10 22H2+/11."
                            .to_string(),
                        "Or pair a physical Android device over USB or WiFi QR for full speed."
                            .to_string(),
                    ],
                    software_warning: Some(
                        "Only slow software emulation (-accel off, SwiftShader) is possible locally; consider pairing a physical Android device."
                            .to_string(),
                    ),
                    recommend_physical_device: true,
                }
            }
        }
    }
}

/// Parses the sanctioned `emulator -accel-check` command output (`R07`).
#[must_use]
pub fn parse_accel_check_output(os: HostOsKind, raw: &str) -> Option<AccelerationReport> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("kvm (version") && lower.contains("is installed and usable") {
        return Some(AccelerationReport {
            os,
            readiness: AccelerationReadiness::Supported,
            hypervisor: HostHypervisor::Kvm,
            reason: "Verified via `emulator -accel-check`: KVM is installed and usable."
                .to_string(),
            remediation_steps: vec![],
            software_warning: None,
            recommend_physical_device: false,
        });
    }
    if lower.contains("whpx") && lower.contains("usable") {
        return Some(AccelerationReport {
            os,
            readiness: AccelerationReadiness::Supported,
            hypervisor: HostHypervisor::Whpx,
            reason: "Verified via `emulator -accel-check`: WHPX is installed and usable."
                .to_string(),
            remediation_steps: vec![],
            software_warning: None,
            recommend_physical_device: false,
        });
    }
    if lower.contains("hvf") && lower.contains("usable") {
        return Some(AccelerationReport {
            os,
            readiness: AccelerationReadiness::Supported,
            hypervisor: HostHypervisor::Hvf,
            reason: "Verified via `emulator -accel-check`: Hypervisor.framework is usable."
                .to_string(),
            remediation_steps: vec![],
            software_warning: None,
            recommend_physical_device: false,
        });
    }
    if lower.contains("not installed")
        || lower.contains("does not support")
        || lower.contains("no acceleration")
    {
        return Some(AccelerationReport {
            os,
            readiness: AccelerationReadiness::SoftwareOnly,
            hypervisor: HostHypervisor::Unavailable,
            reason: format!(
                "Verified via `emulator -accel-check`: hardware acceleration unavailable ({}).",
                raw.lines().next().unwrap_or("no acceleration").trim()
            ),
            remediation_steps: vec![
                "Enable host hardware virtualization or pair a physical Android device over USB/WiFi."
                    .to_string(),
            ],
            software_warning: Some(
                "Only slow software emulation is possible locally on this host.".to_string(),
            ),
            recommend_physical_device: true,
        });
    }
    None
}

/// Collects a real [`HostProbeSnapshot`] from the running host OS (Linux, macOS, or Windows).
#[must_use]
pub fn collect_host_probe_snapshot(emulator_binary: Option<&Path>) -> HostProbeSnapshot {
    let accel_out = emulator_binary.and_then(|bin| {
        if !bin.exists() {
            return None;
        }
        std::process::Command::new(bin)
            .arg("-accel-check")
            .output()
            .ok()
            .map(|o| {
                format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                )
            })
    });

    #[cfg(target_os = "linux")]
    {
        let kvm = Path::new("/dev/kvm");
        let linux_kvm_exists = kvm.exists();
        let linux_kvm_rw = linux_kvm_exists
            && std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(kvm)
                .is_ok();
        let linux_cpu_virt_flag =
            std::fs::read_to_string("/proc/cpuinfo")
                .ok()
                .is_some_and(|cpu| {
                    cpu.lines().any(|line| {
                        line.starts_with("flags")
                            && (line
                                .split_whitespace()
                                .any(|tok| tok == "vmx" || tok == "svm"))
                    })
                });
        HostProbeSnapshot {
            os: HostOsKind::Linux,
            linux_kvm_exists,
            linux_kvm_rw,
            linux_cpu_virt_flag,
            macos_hv_support: false,
            windows_whpx_enabled: false,
            windows_cpu_virt_capable: false,
            windows_inside_guest_vm: false,
            emulator_accel_check_output: accel_out,
        }
    }

    #[cfg(target_os = "macos")]
    {
        let macos_hv_support = std::process::Command::new("sysctl")
            .args(["-n", "kern.hv_support"])
            .output()
            .ok()
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "1");
        HostProbeSnapshot {
            os: HostOsKind::MacOs,
            linux_kvm_exists: false,
            linux_kvm_rw: false,
            linux_cpu_virt_flag: false,
            macos_hv_support,
            windows_whpx_enabled: false,
            windows_cpu_virt_capable: false,
            windows_inside_guest_vm: false,
            emulator_accel_check_output: accel_out,
        }
    }

    #[cfg(target_os = "windows")]
    {
        // Real Windows WHPX / Hyper-V probe (replaces baseline hardcoded `HostHypervisor::Whpx`,
        // closing GitHub Issue `#4`). Never claims WHPX unless the Windows API/feature confirms it.
        let ps_out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$cs = Get-CimInstance Win32_ComputerSystem -ErrorAction SilentlyContinue; \
                 $cpu = Get-CimInstance Win32_Processor -ErrorAction SilentlyContinue | Select-Object -First 1; \
                 $whpx = (Get-WindowsOptionalFeature -Online -FeatureName HypervisorPlatform -ErrorAction SilentlyContinue).State; \
                 Write-Output \"HYPERVISOR=$($cs.HypervisorPresent)\"; \
                 Write-Output \"MODEL=$($cs.Model)\"; \
                 Write-Output \"VT=$($cpu.VirtualizationFirmwareEnabled)\"; \
                 Write-Output \"WHPX=$whpx\"",
            ])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        let lower = ps_out.to_ascii_lowercase();
        let whpx_feature_enabled = lower.contains("whpx=enabled");
        let hypervisor_present = lower.contains("hypervisor=true");
        let vt_enabled = lower.contains("vt=true");
        let inside_vm = lower.contains("model=virtual")
            || lower.contains("vmware")
            || lower.contains("virtualbox")
            || lower.contains("kvm")
            || lower.contains("qemu");

        HostProbeSnapshot {
            os: HostOsKind::Windows,
            linux_kvm_exists: false,
            linux_kvm_rw: false,
            linux_cpu_virt_flag: false,
            macos_hv_support: false,
            windows_whpx_enabled: whpx_feature_enabled && hypervisor_present,
            windows_cpu_virt_capable: vt_enabled || hypervisor_present,
            windows_inside_guest_vm: inside_vm && !whpx_feature_enabled,
            emulator_accel_check_output: accel_out,
        }
    }
}

/// Runs the live host acceleration probe and returns the structured [`AccelerationReport`].
#[must_use]
pub fn probe_host_acceleration(emulator_binary: Option<&Path>) -> AccelerationReport {
    let snap = collect_host_probe_snapshot(emulator_binary);
    evaluate_host_probe(&snap)
}
