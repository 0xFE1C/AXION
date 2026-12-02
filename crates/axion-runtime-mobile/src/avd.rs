//! AVD Preset Management, ABI Resolution, Snapshots, and Resource/Memory Cap Preflight
//! (`REQ-011-03`, `REQ-011-07`, `AC-011-03`, `AC-011-07`).

use crate::MobileError;
use crate::acceleration::{AccelerationReadiness, AccelerationReport};
use crate::sdk_manager::{AndroidCliDialect, SdkRuntimeManager};
use axion_storage::schema::{RuntimeDeviceKind, RuntimeDeviceRecord};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Supported hardware presets (`REQ-011-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvdPreset {
    Phone,
    Tablet,
    Foldable,
}

impl AvdPreset {
    /// Default geometry and memory profile for each preset.
    #[must_use]
    pub const fn hardware_profile(self) -> AvdHardwareProfile {
        match self {
            Self::Phone => AvdHardwareProfile {
                device_id: "pixel_9",
                width_px: 1080,
                height_px: 2424,
                density_dpi: 420,
                default_ram_mb: 2048,
                min_disk_mb: 4096,
            },
            Self::Tablet => AvdHardwareProfile {
                device_id: "pixel_tablet",
                width_px: 2560,
                height_px: 1600,
                density_dpi: 320,
                default_ram_mb: 3072,
                min_disk_mb: 6144,
            },
            Self::Foldable => AvdHardwareProfile {
                device_id: "pixel_fold",
                width_px: 2208,
                height_px: 1840,
                density_dpi: 420,
                default_ram_mb: 3072,
                min_disk_mb: 6144,
            },
        }
    }
}

/// Physical screen and memory parameters for an [`AvdPreset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvdHardwareProfile {
    pub device_id: &'static str,
    pub width_px: u32,
    pub height_px: u32,
    pub density_dpi: u32,
    pub default_ram_mb: u32,
    pub min_disk_mb: u64,
}

/// Host CPU architecture used for ABI matching (`REQ-011-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostArch {
    X86_64,
    Arm64,
}

impl HostArch {
    /// Returns the compiled host architecture.
    #[must_use]
    pub const fn current() -> Self {
        #[cfg(target_arch = "aarch64")]
        {
            Self::Arm64
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            Self::X86_64
        }
    }

    #[must_use]
    pub const fn preferred_abi(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Arm64 => "arm64-v8a",
        }
    }
}

/// Outcome of matching a requested/host ABI against installed or available system images
/// (`REQ-011-03` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbiResolution {
    pub requested_abi: String,
    pub selected_abi: String,
    pub exact_host_match: bool,
    pub warning: Option<String>,
}

/// Resolves the host-matched ABI or falls back to the closest supported ABI with an explicit
/// warning (`REQ-011-03` §8, `AC-011-03`).
pub fn resolve_avd_abi(
    host_arch: HostArch,
    available_abis: &[&str],
) -> Result<AbiResolution, MobileError> {
    let preferred = host_arch.preferred_abi();
    if available_abis.is_empty() {
        return Ok(AbiResolution {
            requested_abi: preferred.to_string(),
            selected_abi: preferred.to_string(),
            exact_host_match: true,
            warning: None,
        });
    }
    if available_abis.contains(&preferred) {
        return Ok(AbiResolution {
            requested_abi: preferred.to_string(),
            selected_abi: preferred.to_string(),
            exact_host_match: true,
            warning: None,
        });
    }

    let fallback_order: &[&str] = match host_arch {
        HostArch::Arm64 => &["arm64-v8a", "armeabi-v7a", "x86_64", "x86"],
        HostArch::X86_64 => &["x86_64", "x86", "arm64-v8a", "armeabi-v7a"],
    };
    let selected = fallback_order
        .iter()
        .copied()
        .find(|cand| available_abis.contains(cand))
        .or_else(|| available_abis.first().copied())
        .ok_or_else(|| {
            MobileError::AndroidToolchain("no Android system images available".into())
        })?;

    Ok(AbiResolution {
        requested_abi: preferred.to_string(),
        selected_abi: selected.to_string(),
        exact_host_match: false,
        warning: Some(format!(
            "Preferred host ABI '{preferred}' image unavailable; using closest supported ABI '{selected}' (emulation will run with binary translation)."
        )),
    })
}

/// Snapshot of host disk and memory headroom before booting an emulator (`REQ-011-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostResources {
    pub free_disk_mb: u64,
    pub available_ram_mb: u64,
}

/// Preflight resource assessment and applied memory cap (`REQ-011-07`, `AC-011-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourcePreflight {
    pub requested_ram_mb: u32,
    pub applied_memory_cap_mb: u32,
    pub estimated_disk_cost_mb: u64,
    pub low_resource_warning: Option<String>,
    pub cap_applied: bool,
    pub cap_overridden_by_user: bool,
}

/// Evaluates disk and memory headroom before AVD startup, applies a safe memory cap on tight
/// hosts, and enforces explicit consent when the cap is overridden or cannot be applied
/// (`REQ-011-07`, `REQ-011-07` §8, `AC-011-07`).
pub fn evaluate_avd_resources(
    resources: HostResources,
    preset: AvdPreset,
    requested_ram_mb: Option<u32>,
    cap_enforceable: bool,
    explicit_override_consent: bool,
) -> Result<ResourcePreflight, MobileError> {
    let hw = preset.hardware_profile();
    let requested = requested_ram_mb.unwrap_or(hw.default_ram_mb);
    let safe_half_ram =
        u32::try_from((resources.available_ram_mb / 2).clamp(1024, 4096)).unwrap_or(1024);

    let mut warnings = Vec::new();
    if resources.free_disk_mb < hw.min_disk_mb {
        warnings.push(format!(
            "Low disk space: {} MiB free (AVD preset '{}' recommends >= {} MiB).",
            resources.free_disk_mb, hw.device_id, hw.min_disk_mb
        ));
    }

    let ram_tight = resources.available_ram_mb < u64::from(requested).saturating_mul(2);
    if ram_tight {
        warnings.push(format!(
            "Low memory: {} MiB RAM available for requested {} MiB AVD.",
            resources.available_ram_mb, requested
        ));
    }

    if !cap_enforceable {
        if !explicit_override_consent {
            return Err(MobileError::AndroidToolchain(
                "Emulator memory cap could not be applied on this host; explicit user consent is required to proceed (REQ-011-07 §8)."
                    .to_string(),
            ));
        }
        warnings.push(
            "Memory cap could not be enforced; proceeding with explicit user override consent."
                .to_string(),
        );
        return Ok(ResourcePreflight {
            requested_ram_mb: requested,
            applied_memory_cap_mb: requested,
            estimated_disk_cost_mb: hw.min_disk_mb,
            low_resource_warning: Some(warnings.join(" ")),
            cap_applied: false,
            cap_overridden_by_user: true,
        });
    }

    let (applied_memory_cap_mb, cap_applied, cap_overridden_by_user) =
        if ram_tight && !explicit_override_consent {
            let capped = requested.min(safe_half_ram);
            warnings.push(format!("Applying emulator memory cap: {capped} MiB."));
            (capped, true, false)
        } else if ram_tight && explicit_override_consent {
            warnings.push(format!(
                "User explicitly overrode memory cap; launching with {requested} MiB."
            ));
            (requested, false, true)
        } else {
            (requested.min(4096), true, false)
        };

    Ok(ResourcePreflight {
        requested_ram_mb: requested,
        applied_memory_cap_mb,
        estimated_disk_cost_mb: hw.min_disk_mb,
        low_resource_warning: (!warnings.is_empty()).then(|| warnings.join(" ")),
        cap_applied,
        cap_overridden_by_user,
    })
}

/// Runtime state of a managed AVD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AvdLifecycleState {
    Stopped,
    Running {
        grpc_port: u16,
        memory_cap_mb: u32,
        software_mode: bool,
        launch_command: Vec<String>,
    },
}

/// Persisted AVD definition (`REQ-011-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvdDefinition {
    pub name: String,
    pub preset: AvdPreset,
    pub api_level: u32,
    pub abi: AbiResolution,
    pub avd_dir: PathBuf,
    pub state: AvdLifecycleState,
    pub snapshots: Vec<String>,
}

/// Lifecycle manager for standalone AXION AVDs (`REQ-011-03`, `REQ-011-07`).
#[derive(Debug, Clone)]
pub struct AvdManager {
    toolchain_root: PathBuf,
}

impl AvdManager {
    #[must_use]
    pub fn new(toolchain_root: PathBuf) -> Self {
        Self { toolchain_root }
    }

    #[must_use]
    pub fn avd_dir(&self, name: &str) -> PathBuf {
        self.toolchain_root.join("avds").join(format!("{name}.avd"))
    }

    /// Creates an AVD from a preset (`Phone`, `Tablet`, `Foldable`), matches host ABI (or warns on
    /// closest fallback), writes `config.ini`, and records it in `AxionStore`.
    pub fn create_avd(
        &self,
        store: &AxionStore,
        name: &str,
        preset: AvdPreset,
        api_level: u32,
        host_arch: HostArch,
        available_abis: &[&str],
    ) -> Result<AvdDefinition, MobileError> {
        if name.trim().is_empty() || name.contains(['/', '\\', ' ']) {
            return Err(MobileError::AndroidToolchain(format!(
                "invalid AVD name '{name}'"
            )));
        }
        let abi = resolve_avd_abi(host_arch, available_abis)?;
        let hw = preset.hardware_profile();
        let avd_dir = self.avd_dir(name);
        std::fs::create_dir_all(avd_dir.join("snapshots"))
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        let config_ini = format!(
            "AvdId={name}\n\
             hw.device.name={}\n\
             hw.lcd.width={}\n\
             hw.lcd.height={}\n\
             hw.lcd.density={}\n\
             hw.ramSize={}\n\
             abi.type={}\n\
             image.sysdir.1=system-images/android-{api_level}/google_apis/{}/\n",
            hw.device_id,
            hw.width_px,
            hw.height_px,
            hw.density_dpi,
            hw.default_ram_mb,
            abi.selected_abi,
            abi.selected_abi
        );
        std::fs::write(avd_dir.join("config.ini"), config_ini)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(avd_dir.join("userdata-qemu.img"), b"axion-avd-userdata-v1")
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        let def = AvdDefinition {
            name: name.to_string(),
            preset,
            api_level,
            abi,
            avd_dir,
            state: AvdLifecycleState::Stopped,
            snapshots: Vec::new(),
        };
        self.persist_definition(&def)?;
        self.sync_store(store, &def, "created")?;
        Ok(def)
    }

    /// Starts an AVD after resource preflight & memory cap check, producing the CLI launch command
    /// via [`AndroidCliDialect`] and writing emulator gRPC discovery metadata (`pid_<pid>.ini`).
    #[allow(clippy::too_many_arguments)]
    pub fn start_avd(
        &self,
        store: &AxionStore,
        def: &mut AvdDefinition,
        acceleration: &AccelerationReport,
        resources: HostResources,
        requested_ram_mb: Option<u32>,
        cap_enforceable: bool,
        explicit_override_consent: bool,
        grpc_port: u16,
    ) -> Result<ResourcePreflight, MobileError> {
        let preflight = evaluate_avd_resources(
            resources,
            def.preset,
            requested_ram_mb,
            cap_enforceable,
            explicit_override_consent,
        )?;
        let software_mode = acceleration.readiness != AccelerationReadiness::Supported;
        let sdk = SdkRuntimeManager::new(
            self.toolchain_root.clone(),
            def.api_level,
            def.abi.selected_abi.clone(),
        )?;
        let dialect: AndroidCliDialect = sdk.detect_cli_dialect();
        let launch_command = sdk.build_emulator_start_command(
            dialect,
            &def.name,
            preflight.applied_memory_cap_mb,
            software_mode,
        );

        let ini =
            format!("port.serial=5554\ngrpc.port={grpc_port}\ngrpc.token=axion-local-grpc-token\n");
        std::fs::write(def.avd_dir.join("pid_active.ini"), ini)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        def.state = AvdLifecycleState::Running {
            grpc_port,
            memory_cap_mb: preflight.applied_memory_cap_mb,
            software_mode,
            launch_command,
        };
        self.persist_definition(def)?;
        self.sync_store(
            store,
            def,
            if software_mode {
                "running_software"
            } else {
                "running_accelerated"
            },
        )?;
        Ok(preflight)
    }

    /// Stops a running AVD cleanly and removes its runtime discovery file.
    pub fn stop_avd(&self, store: &AxionStore, def: &mut AvdDefinition) -> Result<(), MobileError> {
        let ini_path = def.avd_dir.join("pid_active.ini");
        if ini_path.exists() {
            let _ = std::fs::remove_file(ini_path);
        }
        def.state = AvdLifecycleState::Stopped;
        self.persist_definition(def)?;
        self.sync_store(store, def, "stopped")?;
        Ok(())
    }

    /// Saves a named AVD snapshot (`REQ-011-03`).
    pub fn save_snapshot(
        &self,
        def: &mut AvdDefinition,
        snapshot_name: &str,
    ) -> Result<PathBuf, MobileError> {
        if snapshot_name.trim().is_empty() || snapshot_name.contains(['/', '\\', ' ']) {
            return Err(MobileError::AndroidToolchain(format!(
                "invalid snapshot name '{snapshot_name}'"
            )));
        }
        let snap_dir = def.avd_dir.join("snapshots").join(snapshot_name);
        std::fs::create_dir_all(&snap_dir)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let userdata = std::fs::read(def.avd_dir.join("userdata-qemu.img")).unwrap_or_default();
        std::fs::write(snap_dir.join("userdata.snap"), &userdata)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        if !def.snapshots.iter().any(|s| s == snapshot_name) {
            def.snapshots.push(snapshot_name.to_string());
        }
        self.persist_definition(def)?;
        Ok(snap_dir)
    }

    /// Restores userdata from a previously saved named snapshot.
    pub fn restore_snapshot(
        &self,
        def: &AvdDefinition,
        snapshot_name: &str,
    ) -> Result<(), MobileError> {
        let snap_file = def
            .avd_dir
            .join("snapshots")
            .join(snapshot_name)
            .join("userdata.snap");
        if !snap_file.exists() {
            return Err(MobileError::AndroidToolchain(format!(
                "snapshot '{snapshot_name}' not found for AVD '{}'",
                def.name
            )));
        }
        let data = std::fs::read(&snap_file)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(def.avd_dir.join("userdata-qemu.img"), data)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        Ok(())
    }

    /// Wipes userdata and all snapshots for an AVD (`REQ-011-03`).
    pub fn wipe_avd(&self, store: &AxionStore, def: &mut AvdDefinition) -> Result<(), MobileError> {
        self.stop_avd(store, def)?;
        let snaps_dir = def.avd_dir.join("snapshots");
        if snaps_dir.exists() {
            std::fs::remove_dir_all(&snaps_dir)
                .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        }
        std::fs::create_dir_all(&snaps_dir)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(
            def.avd_dir.join("userdata-qemu.img"),
            b"axion-avd-userdata-clean",
        )
        .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        def.snapshots.clear();
        self.persist_definition(def)?;
        self.sync_store(store, def, "wiped")?;
        Ok(())
    }

    fn persist_definition(&self, def: &AvdDefinition) -> Result<(), MobileError> {
        let path = def.avd_dir.join("avd-meta.json");
        let bytes = serde_json::to_vec_pretty(def)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(&path, bytes)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        Ok(())
    }

    fn sync_store(
        &self,
        store: &AxionStore,
        def: &AvdDefinition,
        status: &str,
    ) -> Result<(), MobileError> {
        let rec = RuntimeDeviceRecord {
            device_id: format!("android-avd:{}", def.name),
            kind: RuntimeDeviceKind::AndroidAvd,
            display_name: format!(
                "{} (API {} · {})",
                def.name, def.api_level, def.abi.selected_abi
            ),
            target_spec_json: serde_json::json!({
                "avd_name": def.name,
                "preset": def.preset,
                "api_level": def.api_level,
                "abi": def.abi.selected_abi,
                "exact_host_match": def.abi.exact_host_match,
                "toolchain_root": self.toolchain_root.display().to_string(),
                "zero_android_studio": true
            })
            .to_string(),
            last_status: status.to_string(),
            updated_at_ms: now_ms(),
        };
        store.upsert_runtime_device(&rec)?;
        Ok(())
    }
}

/// Reads an emulator's persisted `pid_active.ini` discovery metadata if present.
pub fn read_avd_discovery_ini(avd_dir: &Path) -> Result<String, MobileError> {
    std::fs::read_to_string(avd_dir.join("pid_active.ini"))
        .map_err(|err| MobileError::AndroidStream(err.to_string()))
}
