//! AXION Mobile Virtual Device runtime:
//! - Zero-Android-Studio standalone SDK/AVD manager (`~/.axion/toolchains/android/`)
//!   with Android Emulator gRPC / `scrcpy` frame streaming (`ADR-005`).
//! - Honest cross-platform iOS virtualization: native `xcrun simctl` on macOS,
//!   `axion-ios-bridge` and pluggable Cloud Adapters on Windows/Linux (`ADR-006`).

pub mod acceleration;
pub mod android;
pub mod avd;
pub mod device_port;
pub mod frameworks;
pub mod ios;
pub mod ios_bridge;
pub mod ios_runtime;
pub mod sdk_manager;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Hardware virtualization acceleration capability detected on the host OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostHypervisor {
    /// Linux Kernel-based Virtual Machine (`/dev/kvm`).
    Kvm,
    /// macOS Hypervisor.framework (`kern.hv_support`).
    Hvf,
    /// Windows Hypervisor Platform (`WHPX`).
    Whpx,
    /// Android Emulator Hypervisor Driver (`AEHD`).
    Aehd,
    /// Hardware acceleration unavailable or lacking user permissions.
    Unavailable,
}

/// Canonical errors emitted by `axion-runtime-mobile`.
#[derive(Debug, Error)]
pub enum MobileError {
    /// Host virtualization unavailable (`AXION_ERR_ANDROID_HYPERVISOR`).
    #[error("host hypervisor unavailable: {0}")]
    AndroidHypervisor(String),

    /// Standalone Android CLI provisioning failed (`AXION_ERR_ANDROID_TOOLCHAIN`).
    #[error("android CLI toolchain error: {0}")]
    AndroidToolchain(String),

    /// AVD gRPC or `scrcpy` video stream failed (`AXION_ERR_ANDROID_STREAM`).
    #[error("android frame stream error: {0}")]
    AndroidStream(String),

    /// Native `simctl` invoked on Windows or Linux (`AXION_ERR_IOS_UNSUPPORTED_HOST`, `INV-015`).
    #[error("native iOS simulator requires macOS host: {0}")]
    IosUnsupportedHost(String),

    /// Remote `axion-ios-bridge` unreachable (`AXION_ERR_IOS_BRIDGE_OFFLINE`).
    #[error("remote iOS bridge offline: {0}")]
    IosBridgeOffline(String),

    /// Storage error propagated from `axion-storage`.
    #[error(transparent)]
    Storage(#[from] axion_storage::StorageError),
}

impl MobileError {
    /// Returns the canonical `AXION_ERR_*` code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::AndroidHypervisor(_) => "AXION_ERR_ANDROID_HYPERVISOR",
            Self::AndroidToolchain(_) => "AXION_ERR_ANDROID_TOOLCHAIN",
            Self::AndroidStream(_) => "AXION_ERR_ANDROID_STREAM",
            Self::IosUnsupportedHost(_) => "AXION_ERR_IOS_UNSUPPORTED_HOST",
            Self::IosBridgeOffline(_) => "AXION_ERR_IOS_BRIDGE_OFFLINE",
            Self::Storage(err) => err.code(),
        }
    }
}
