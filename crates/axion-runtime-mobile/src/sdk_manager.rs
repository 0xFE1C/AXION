//! Android SDK Runtime Manager (`REQ-011-01`, `NFR-011-01`, `NFR-011-03`, `NFR-011-04`, `ADR-0012`):
//! - Resumable HTTP `Range` downloads with `ring` SHA-256 verification.
//! - Explicit user license acceptance persisted before any download begins.
//! - Clean uninstall leaving zero orphaned managed files.
//! - Dual CLI dialect adapter (`android sdk` / `android emulator` primary + legacy `sdkmanager` /
//!   `avdmanager` / `emulator` compatibility per `R07`).
//! - Actionable manual SDK path fallback (`REQ-011-01` §8) whenever a download fails.

use crate::MobileError;
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Android SDK CLI dialect behind a single adapter (`ADR-0012`, `R07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidCliDialect {
    /// Modern unified Android CLI (`android sdk`, `android emulator`).
    AndroidCli,
    /// Legacy cmdline-tools (`sdkmanager`, `avdmanager`, `emulator`).
    LegacySdkManager,
}

/// Canonical managed Android SDK components (`REQ-011-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidSdkComponent {
    CmdlineTools,
    PlatformTools,
    BuildTools,
    Emulator,
    Platform,
    SystemImage,
}

impl AndroidSdkComponent {
    /// Returns all 6 required Android SDK components in install order.
    #[must_use]
    pub const fn all() -> [Self; 6] {
        [
            Self::CmdlineTools,
            Self::PlatformTools,
            Self::BuildTools,
            Self::Emulator,
            Self::Platform,
            Self::SystemImage,
        ]
    }

    /// Canonical Android SDK package coordinate for the component.
    #[must_use]
    pub fn package_id(self, api_level: u32, abi: &str) -> String {
        match self {
            Self::CmdlineTools => "cmdline-tools;latest".to_string(),
            Self::PlatformTools => "platform-tools".to_string(),
            Self::BuildTools => format!("build-tools;{api_level}.0.0"),
            Self::Emulator => "emulator".to_string(),
            Self::Platform => format!("platforms;android-{api_level}"),
            Self::SystemImage => format!("system-images;android-{api_level};google_apis;{abi}"),
        }
    }

    /// Relative installation directory inside `toolchain_root`.
    #[must_use]
    pub fn install_subdir(self, api_level: u32, abi: &str) -> PathBuf {
        match self {
            Self::CmdlineTools => PathBuf::from("cmdline-tools/latest/bin"),
            Self::PlatformTools => PathBuf::from("platform-tools"),
            Self::BuildTools => PathBuf::from(format!("build-tools/{api_level}.0.0")),
            Self::Emulator => PathBuf::from("emulator"),
            Self::Platform => PathBuf::from(format!("platforms/android-{api_level}")),
            Self::SystemImage => PathBuf::from(format!(
                "system-images/android-{api_level}/google_apis/{abi}"
            )),
        }
    }
}

/// Download & integrity descriptor for a single SDK component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkComponentSpec {
    pub component: AndroidSdkComponent,
    pub package_id: String,
    pub download_url: String,
    pub expected_sha256: String,
    pub expected_bytes: u64,
}

/// Explicit user license acceptance consent (`NFR-011-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkLicenseConsent {
    pub accepted: bool,
    pub accepted_by: String,
    pub accepted_at_utc: String,
    pub license_hashes: Vec<String>,
}

/// Persisted installation receipt for a single verified component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledSdkComponent {
    pub component: AndroidSdkComponent,
    pub package_id: String,
    pub install_dir: PathBuf,
    pub sha256: String,
    pub bytes_written: u64,
    pub resumed_from_bytes: u64,
}

/// Full persisted provisioning manifest under `<toolchain_root>/receipts/sdk-receipt.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkProvisionReceipt {
    pub toolchain_root: PathBuf,
    pub cli_dialect: AndroidCliDialect,
    pub license_record_path: PathBuf,
    pub license_hashes: Vec<String>,
    pub components: Vec<InstalledSdkComponent>,
    pub zero_android_studio: bool,
}

/// Non-dead-end recovery path returned when provisioning fails (`REQ-011-01` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualSdkFallback {
    pub failed_component: AndroidSdkComponent,
    pub reason: String,
    pub resume_available: bool,
    pub partial_bytes_saved: u64,
    pub manual_sdk_path_hint: String,
    pub next_actions: Vec<String>,
}

/// Result of attempting to provision an SDK component set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProvisionOutcome {
    Provisioned(SdkProvisionReceipt),
    FallbackRequired(ManualSdkFallback),
}

/// Computes lowercase hex SHA-256 of an arbitrary byte slice using `ring`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut ctx = Context::new(&SHA256);
    ctx.update(bytes);
    let digest = ctx.finish();
    let mut out = String::with_capacity(64);
    for b in digest.as_ref() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Computes lowercase hex SHA-256 of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String, MobileError> {
    let bytes = std::fs::read(path)
        .map_err(|err| MobileError::AndroidToolchain(format!("read {}: {err}", path.display())))?;
    Ok(sha256_hex(&bytes))
}

/// Standalone Zero-Android-Studio SDK Runtime Manager (`REQ-011-01`, `ADR-0012`).
#[derive(Debug, Clone)]
pub struct SdkRuntimeManager {
    toolchain_root: PathBuf,
    api_level: u32,
    abi: String,
}

impl SdkRuntimeManager {
    /// Creates a runtime manager rooted strictly outside any Android Studio directory (`NFR-011-03`).
    pub fn new(
        toolchain_root: PathBuf,
        api_level: u32,
        abi: impl Into<String>,
    ) -> Result<Self, MobileError> {
        if toolchain_root
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("android studio")
        {
            return Err(MobileError::AndroidToolchain(
                "NFR-011-03 violation: managed SDK root must not depend on Android Studio"
                    .to_string(),
            ));
        }
        Ok(Self {
            toolchain_root,
            api_level,
            abi: abi.into(),
        })
    }

    #[must_use]
    pub fn toolchain_root(&self) -> &Path {
        &self.toolchain_root
    }

    /// Detects whether the modern `android` CLI or legacy `sdkmanager` binary is active (`ADR-0012`).
    #[must_use]
    pub fn detect_cli_dialect(&self) -> AndroidCliDialect {
        let bin_dir = self.toolchain_root.join("cmdline-tools/latest/bin");
        if bin_dir.join("android").exists() || bin_dir.join("android.exe").exists() {
            AndroidCliDialect::AndroidCli
        } else {
            AndroidCliDialect::LegacySdkManager
        }
    }

    /// Builds the install CLI command vector using the active [`AndroidCliDialect`].
    #[must_use]
    pub fn build_install_command(
        &self,
        dialect: AndroidCliDialect,
        packages: &[String],
    ) -> Vec<String> {
        match dialect {
            AndroidCliDialect::AndroidCli => {
                let mut cmd = vec![
                    "android".to_string(),
                    "sdk".to_string(),
                    "install".to_string(),
                    "--sdk-root".to_string(),
                    self.toolchain_root.display().to_string(),
                ];
                cmd.extend(packages.iter().cloned());
                cmd
            }
            AndroidCliDialect::LegacySdkManager => {
                let mut cmd = vec![
                    "sdkmanager".to_string(),
                    format!("--sdk_root={}", self.toolchain_root.display()),
                ];
                cmd.extend(packages.iter().cloned());
                cmd
            }
        }
    }

    /// Builds the AVD start CLI command vector using the active [`AndroidCliDialect`].
    #[must_use]
    pub fn build_emulator_start_command(
        &self,
        dialect: AndroidCliDialect,
        avd_name: &str,
        memory_mb: u32,
        software_only: bool,
    ) -> Vec<String> {
        match dialect {
            AndroidCliDialect::AndroidCli => {
                let mut cmd = vec![
                    "android".to_string(),
                    "emulator".to_string(),
                    "start".to_string(),
                    "--name".to_string(),
                    avd_name.to_string(),
                    "--memory".to_string(),
                    memory_mb.to_string(),
                    "--grpc-use-token".to_string(),
                ];
                if software_only {
                    cmd.extend([
                        "--accel".to_string(),
                        "off".to_string(),
                        "--gpu".to_string(),
                        "swiftshader_indirect".to_string(),
                    ]);
                }
                cmd
            }
            AndroidCliDialect::LegacySdkManager => {
                let mut cmd = vec![
                    "emulator".to_string(),
                    "-avd".to_string(),
                    avd_name.to_string(),
                    "-memory".to_string(),
                    memory_mb.to_string(),
                    "-no-window".to_string(),
                    "-grpc-use-token".to_string(),
                ];
                if software_only {
                    cmd.extend([
                        "-accel".to_string(),
                        "off".to_string(),
                        "-gpu".to_string(),
                        "swiftshader_indirect".to_string(),
                    ]);
                }
                cmd
            }
        }
    }

    /// Persists explicit license acceptance BEFORE any download starts (`NFR-011-04`).
    pub fn record_license_acceptance(
        &self,
        consent: &SdkLicenseConsent,
    ) -> Result<PathBuf, MobileError> {
        if !consent.accepted || consent.license_hashes.is_empty() {
            return Err(MobileError::AndroidToolchain(
                "Android SDK license acceptance with explicit hashes is required before provisioning."
                    .to_string(),
            ));
        }

        let licenses_dir = self.toolchain_root.join("licenses");
        std::fs::create_dir_all(&licenses_dir)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        // Write standard Android SDK license hash file + AXION audit consent record.
        let hash_lines = format!("{}\n", consent.license_hashes.join("\n"));
        std::fs::write(licenses_dir.join("android-sdk-license"), hash_lines)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        let record_path = licenses_dir.join("axion-license-acceptance.json");
        let payload = serde_json::to_vec_pretty(consent)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(&record_path, payload)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        Ok(record_path)
    }

    /// Provisions all specified SDK components with resumable HTTP `Range` download, disk-space
    /// guard, SHA-256 verification, and manual SDK fallback (`REQ-011-01`, `NFR-011-01`, `NFR-011-04`).
    pub async fn provision_components(
        &self,
        consent: &SdkLicenseConsent,
        specs: &[SdkComponentSpec],
        available_disk_bytes: Option<u64>,
    ) -> Result<ProvisionOutcome, MobileError> {
        let license_record_path = self.record_license_acceptance(consent)?;

        let total_required: u64 = specs.iter().map(|s| s.expected_bytes).sum();
        if let Some(free_bytes) = available_disk_bytes
            && free_bytes < total_required
        {
            return Ok(ProvisionOutcome::FallbackRequired(ManualSdkFallback {
                failed_component: specs
                    .first()
                    .map_or(AndroidSdkComponent::CmdlineTools, |s| s.component),
                reason: format!(
                    "Insufficient disk space: need {total_required} bytes, only {free_bytes} bytes free."
                ),
                resume_available: true,
                partial_bytes_saved: 0,
                manual_sdk_path_hint:
                    "Free disk space or point AXION to an existing Android SDK directory."
                        .to_string(),
                next_actions: vec![
                    "Free disk space and click Resume Provisioning".to_string(),
                    "Select an existing manual ANDROID_HOME / SDK path".to_string(),
                ],
            }));
        }

        let downloads_dir = self.toolchain_root.join("downloads");
        std::fs::create_dir_all(&downloads_dir)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        let mut installed = Vec::with_capacity(specs.len());
        for spec in specs {
            let safe_name = spec.package_id.replace([';', '/', '\\', ':'], "_");
            let part_path = downloads_dir.join(format!("{safe_name}.part"));
            let archive_path = downloads_dir.join(format!("{safe_name}.pkg"));

            let resumed_from = match resumable_http_download(&spec.download_url, &part_path).await {
                Ok(resumed) => resumed,
                Err(reason) => {
                    let partial_bytes_saved =
                        std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                    return Ok(ProvisionOutcome::FallbackRequired(ManualSdkFallback {
                        failed_component: spec.component,
                        reason,
                        resume_available: true,
                        partial_bytes_saved,
                        manual_sdk_path_hint: "Resume download when network stabilizes or point AXION to an existing manual SDK root."
                            .to_string(),
                        next_actions: vec![
                            format!(
                                "Resume download for {} (saved {} bytes)",
                                spec.package_id, partial_bytes_saved
                            ),
                            "Use Manual SDK Path (ANDROID_SDK_ROOT)".to_string(),
                        ],
                    }));
                }
            };

            let actual_sha = sha256_file(&part_path)?;
            if !actual_sha.eq_ignore_ascii_case(&spec.expected_sha256) {
                let _ = std::fs::remove_file(&part_path);
                return Err(MobileError::AndroidToolchain(format!(
                    "checksum mismatch for {}: expected {}, got {}",
                    spec.package_id, spec.expected_sha256, actual_sha
                )));
            }

            let bytes_written = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
            std::fs::rename(&part_path, &archive_path)
                .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

            let install_dir = self
                .toolchain_root
                .join(spec.component.install_subdir(self.api_level, &self.abi));
            std::fs::create_dir_all(&install_dir)
                .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
            // Materialize package artifact + component receipt inside install_dir.
            let payload = std::fs::read(&archive_path)
                .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
            std::fs::write(install_dir.join("package.bin"), &payload)
                .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
            std::fs::write(
                install_dir.join("source.properties"),
                format!("Pkg.Path={}\nPkg.Sha256={}\n", spec.package_id, actual_sha),
            )
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

            installed.push(InstalledSdkComponent {
                component: spec.component,
                package_id: spec.package_id.clone(),
                install_dir,
                sha256: actual_sha,
                bytes_written,
                resumed_from_bytes: resumed_from,
            });
        }

        let receipt = SdkProvisionReceipt {
            toolchain_root: self.toolchain_root.clone(),
            cli_dialect: self.detect_cli_dialect(),
            license_record_path,
            license_hashes: consent.license_hashes.clone(),
            components: installed,
            zero_android_studio: true,
        };

        let receipts_dir = self.toolchain_root.join("receipts");
        std::fs::create_dir_all(&receipts_dir)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let receipt_json = serde_json::to_vec_pretty(&receipt)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(receipts_dir.join("sdk-receipt.json"), receipt_json)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        Ok(ProvisionOutcome::Provisioned(receipt))
    }

    /// Validates an existing user-supplied manual Android SDK directory (`REQ-011-01` §8).
    pub fn attach_manual_sdk_root(manual_root: &Path) -> Result<AndroidCliDialect, MobileError> {
        if !manual_root.exists() {
            return Err(MobileError::AndroidToolchain(format!(
                "manual SDK path does not exist: {}",
                manual_root.display()
            )));
        }
        let has_platform_tools = manual_root.join("platform-tools").exists();
        if !has_platform_tools {
            return Err(MobileError::AndroidToolchain(format!(
                "manual SDK path {} is missing platform-tools",
                manual_root.display()
            )));
        }
        if manual_root
            .join("cmdline-tools/latest/bin/android")
            .exists()
            || manual_root
                .join("cmdline-tools/latest/bin/android.exe")
                .exists()
        {
            Ok(AndroidCliDialect::AndroidCli)
        } else {
            Ok(AndroidCliDialect::LegacySdkManager)
        }
    }

    /// Cleanly removes every managed SDK component, receipt, download, and license under
    /// `toolchain_root` (`REQ-011-01`, `AC-011-01`).
    pub fn uninstall_managed_toolchain(&self) -> Result<(), MobileError> {
        if self.toolchain_root.exists() {
            std::fs::remove_dir_all(&self.toolchain_root)
                .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        }
        Ok(())
    }
}

/// Safe-Rust HTTP/1.1 resumable download helper supporting `Range: bytes=<offset>-` (`206` & `200`).
/// Returns the byte offset from which the download resumed (`0` if fresh).
pub async fn resumable_http_download(url: &str, part_path: &Path) -> Result<u64, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| format!("unsupported URL scheme (expected http://): {url}"))?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    let existing_len = std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
    let mut stream = TcpStream::connect(host_port)
        .await
        .map_err(|err| format!("connect {host_port} failed: {err}"))?;
    let _ = stream.set_nodelay(true);

    let mut req = format!("GET {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n");
    if existing_len > 0 {
        req.push_str(&format!("Range: bytes={existing_len}-\r\n"));
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|err| format!("send HTTP request failed: {err}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|err| format!("read HTTP response failed: {err}"))?;

    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response: missing header terminator".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..header_end]);
    let body = &raw[header_end + 4..];

    let status_line = header_str.lines().next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    // Check Content-Length header if present to detect truncated responses cleanly.
    let expected_chunk_len = header_str.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        if k.trim().eq_ignore_ascii_case("content-length") {
            v.trim().parse::<usize>().ok()
        } else {
            None
        }
    });

    if status_code == 206 && existing_len > 0 {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(part_path)
            .map_err(|err| format!("open part file for append: {err}"))?;
        std::io::Write::write_all(&mut file, body)
            .map_err(|err| format!("append part file: {err}"))?;
        if let Some(cl) = expected_chunk_len
            && body.len() < cl
        {
            return Err(format!(
                "truncated partial download: got {} of {cl} bytes (saved for resume)",
                body.len()
            ));
        }
        Ok(existing_len)
    } else if status_code == 200 || status_code == 416 {
        if status_code == 416 && existing_len > 0 {
            return Ok(existing_len);
        }
        std::fs::write(part_path, body).map_err(|err| format!("write part file: {err}"))?;
        if let Some(cl) = expected_chunk_len
            && body.len() < cl
        {
            return Err(format!(
                "truncated download: got {} of {cl} bytes (saved for resume)",
                body.len()
            ));
        }
        Ok(0)
    } else {
        Err(format!("HTTP error status {status_code} from {url}"))
    }
}

/// Deterministic loopback HTTP mirror supporting `Range` requests and injected first-attempt
/// truncation for testing resumable Android SDK & JDK provisioning (`TST-011-01`, `TST-011-06`).
pub struct LoopbackSdkMirrorServer {
    addr: std::net::SocketAddr,
    shutdown: tokio::sync::oneshot::Sender<()>,
}

impl LoopbackSdkMirrorServer {
    /// Starts an in-process HTTP/1.1 mirror serving `files` (path -> bytes).
    /// Paths listed in `truncate_first_at` intentionally cut off the first un-ranged request at the
    /// specified byte count so resume (`Range: bytes=...`) is deterministically exercised.
    pub async fn start(
        files: BTreeMap<String, Vec<u8>>,
        truncate_first_at: BTreeMap<String, usize>,
    ) -> Result<Self, MobileError> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();

        let files = std::sync::Arc::new(files);
        let trunc = std::sync::Arc::new(tokio::sync::Mutex::new(truncate_first_at));

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accept = listener.accept() => {
                        let Ok((mut sock, _)) = accept else { break };
                        let _ = sock.set_nodelay(true);
                        let files_c = std::sync::Arc::clone(&files);
                        let trunc_c = std::sync::Arc::clone(&trunc);
                        tokio::spawn(async move {
                            let mut buf = [0u8; 4096];
                            let Ok(n) = sock.read(&mut buf).await else { return };
                            let req_str = String::from_utf8_lossy(&buf[..n]);
                            let req_path = req_str
                                .lines()
                                .next()
                                .and_then(|l| l.split_whitespace().nth(1))
                                .unwrap_or("/");
                            let range_start = req_str.lines().find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                if k.trim().eq_ignore_ascii_case("range") {
                                    v.trim()
                                        .strip_prefix("bytes=")?
                                        .split('-')
                                        .next()?
                                        .parse::<usize>()
                                        .ok()
                                } else {
                                    None
                                }
                            });

                            let Some(data) = files_c.get(req_path) else {
                                let _ = sock
                                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                    .await;
                                return;
                            };

                            if let Some(offset) = range_start {
                                if offset >= data.len() {
                                    let _ = sock
                                        .write_all(b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                        .await;
                                    return;
                                }
                                let slice = &data[offset..];
                                let header = format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                                    slice.len(),
                                    offset,
                                    data.len() - 1,
                                    data.len()
                                );
                                let _ = sock.write_all(header.as_bytes()).await;
                                let _ = sock.write_all(slice).await;
                            } else {
                                let maybe_cut = {
                                    let mut guard = trunc_c.lock().await;
                                    guard.remove(req_path)
                                };
                                let header = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    data.len()
                                );
                                let _ = sock.write_all(header.as_bytes()).await;
                                if let Some(cut) = maybe_cut {
                                    let end = cut.min(data.len());
                                    let _ = sock.write_all(&data[..end]).await;
                                } else {
                                    let _ = sock.write_all(data).await;
                                }
                            }
                        });
                    }
                }
            }
        });

        Ok(Self { addr, shutdown: tx })
    }

    #[must_use]
    pub fn url_for(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }

    pub fn stop(self) {
        let _ = self.shutdown.send(());
    }
}
