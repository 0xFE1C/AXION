//! Managed Chromium Lifecycle, Consent Gate, Workspace Profile Isolation, and
//! Installed-Browser Fallback (`Feature 010`, `REQ-010-01`, `REQ-010-05`, `REQ-010-08`,
//! `AC-010-01`, `AC-010-08`, `NFR-010-03`, `ADR-0010`).

use crate::BrowserError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const BROWSER_INSTALL_ISSUE_URL: &str = "https://github.com/0xFE1C/AXION/issues/3";

/// Explicit user consent state required before downloading or launching managed Chromium (`REQ-010-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChromiumInstallConsent {
    pub granted: bool,
    pub granted_at_ms: Option<i64>,
    pub pinned_channel: String,
}

impl Default for ChromiumInstallConsent {
    fn default() -> Self {
        Self {
            granted: false,
            granted_at_ms: None,
            pinned_channel: "chrome-for-testing-stable".to_string(),
        }
    }
}

/// Origin of the resolved Chromium-family executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserBinarySource {
    ManagedChromium,
    InstalledChrome,
    InstalledEdge,
    InstalledChromium,
}

/// Resolved executable ready to launch with `--remote-debugging-port` over CDP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedBrowserBinary {
    pub source: BrowserBinarySource,
    pub executable_path: PathBuf,
    pub is_fallback: bool,
    pub status_label: String,
}

/// Configuration for [`BrowserManager`].
#[derive(Debug, Clone)]
pub struct BrowserManagerConfig {
    pub managed_root: PathBuf,
    pub profiles_root: PathBuf,
    /// Optional additional candidate paths probed during installed-browser fallback.
    pub extra_installed_candidates: Vec<(BrowserBinarySource, PathBuf)>,
    /// When `false`, skips OS default system paths (useful in deterministic tests simulating missing browser).
    pub search_system_paths: bool,
}

/// Manages per-workspace browser profile isolation, managed Chromium consent, and installed-browser fallback.
#[derive(Debug, Clone)]
pub struct BrowserManager {
    config: BrowserManagerConfig,
}

impl BrowserManager {
    /// Creates a new [`BrowserManager`].
    #[must_use]
    pub fn new(config: BrowserManagerConfig) -> Self {
        Self { config }
    }

    /// Computes a strictly isolated `--user-data-dir` unique to `workspace_root` (`NFR-010-03`).
    #[must_use]
    pub fn workspace_profile_dir(&self, workspace_root: &Path) -> PathBuf {
        let canonical = workspace_root
            .canonicalize()
            .unwrap_or_else(|_| workspace_root.to_path_buf());
        let hash = blake3::hash(canonical.to_string_lossy().as_bytes()).to_hex();
        let short = &hash.as_str()[..16];
        self.config.profiles_root.join(format!("ws-{short}"))
    }

    /// Resolves managed Chromium (requiring consent) or automatically falls back to an installed
    /// Chrome, Edge, or Chromium labeled explicitly as fallback (`AC-010-01`, `AC-010-08`).
    ///
    /// If no browser is found (`REQ-010-08` §8), returns structured install guidance + issue link.
    pub fn resolve_browser(
        &self,
        consent: &ChromiumInstallConsent,
    ) -> Result<ResolvedBrowserBinary, BrowserError> {
        let managed_candidates = [
            self.config.managed_root.join("chrome"),
            self.config.managed_root.join("chrome.exe"),
            self.config.managed_root.join("chromium"),
            self.config
                .managed_root
                .join("Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        ];

        if let Some(managed_path) = managed_candidates.iter().find(|p| p.is_file()) {
            if !consent.granted {
                return Err(BrowserError::ConsentRequired(
                    "Explicit user consent is required to launch or download managed Chrome for Testing."
                        .into(),
                ));
            }
            return Ok(ResolvedBrowserBinary {
                source: BrowserBinarySource::ManagedChromium,
                executable_path: managed_path.clone(),
                is_fallback: false,
                status_label: format!("Managed Chromium (CDP · {})", consent.pinned_channel),
            });
        }

        // Managed Chromium unavailable -> REQ-010-08 automatic fallback to installed Chrome / Edge / Chromium.
        for (source, path) in &self.config.extra_installed_candidates {
            if path.is_file() {
                return Ok(fallback_binary(*source, path.clone()));
            }
        }

        if self.config.search_system_paths
            && let Some((source, path)) = discover_system_chromium()
        {
            return Ok(fallback_binary(source, path));
        }

        // REQ-010-08 §8: zero dead end — provide install guidance + issue link.
        Err(BrowserError::BrowserUnavailable(format!(
            "No managed Chromium or installed Chrome/Edge/Chromium found. Enable managed Chrome for Testing download (with consent) or install Chrome/Edge/Chromium, then retry. Issue: {BROWSER_INSTALL_ISSUE_URL}"
        )))
    }

    /// Builds hardened Chromium CLI flags for CDP control inside an isolated workspace profile.
    #[must_use]
    pub fn build_launch_args(
        profile_dir: &Path,
        remote_debugging_port: u16,
        headless: bool,
    ) -> Vec<String> {
        let mut args = vec![
            format!("--remote-debugging-port={remote_debugging_port}"),
            format!("--user-data-dir={}", profile_dir.display()),
            "--no-first-run".to_string(),
            "--no-default-browser-check".to_string(),
            "--disable-background-networking".to_string(),
            "--disable-sync".to_string(),
            "--disable-extensions".to_string(),
            "--remote-allow-origins=http://127.0.0.1,http://localhost".to_string(),
        ];
        if headless {
            args.push("--headless=new".to_string());
        }
        args.push("about:blank".to_string());
        args
    }

    /// Launches the resolved Chromium-family process in a workspace-isolated profile (`REQ-010-01`).
    pub fn spawn_cdp_browser(
        &self,
        binary: &ResolvedBrowserBinary,
        workspace_root: &Path,
        remote_debugging_port: u16,
        headless: bool,
    ) -> Result<(Child, PathBuf), BrowserError> {
        let profile_dir = self.workspace_profile_dir(workspace_root);
        std::fs::create_dir_all(&profile_dir).map_err(|err| {
            BrowserError::Composite(format!(
                "failed creating isolated workspace browser profile '{}': {err}",
                profile_dir.display()
            ))
        })?;
        let args = Self::build_launch_args(&profile_dir, remote_debugging_port, headless);
        let child = Command::new(&binary.executable_path)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| {
                BrowserError::BrowserUnavailable(format!(
                    "failed spawning '{}' ({}): {err}",
                    binary.executable_path.display(),
                    binary.status_label
                ))
            })?;
        Ok((child, profile_dir))
    }
}

fn fallback_binary(source: BrowserBinarySource, path: PathBuf) -> ResolvedBrowserBinary {
    let label = match source {
        BrowserBinarySource::ManagedChromium => "Managed Chromium (CDP)",
        BrowserBinarySource::InstalledChrome => "Fallback: Installed Chrome (CDP)",
        BrowserBinarySource::InstalledEdge => "Fallback: Installed Edge (CDP)",
        BrowserBinarySource::InstalledChromium => "Fallback: Installed Chromium (CDP)",
    };
    ResolvedBrowserBinary {
        source,
        executable_path: path,
        is_fallback: source != BrowserBinarySource::ManagedChromium,
        status_label: label.to_string(),
    }
}

fn discover_system_chromium() -> Option<(BrowserBinarySource, PathBuf)> {
    #[cfg(target_os = "linux")]
    let candidates: &[(BrowserBinarySource, &str)] = &[
        (
            BrowserBinarySource::InstalledChrome,
            "/usr/bin/google-chrome-stable",
        ),
        (
            BrowserBinarySource::InstalledChrome,
            "/usr/bin/google-chrome",
        ),
        (BrowserBinarySource::InstalledChromium, "/usr/bin/chromium"),
        (
            BrowserBinarySource::InstalledChromium,
            "/usr/bin/chromium-browser",
        ),
        (
            BrowserBinarySource::InstalledEdge,
            "/usr/bin/microsoft-edge-stable",
        ),
        (
            BrowserBinarySource::InstalledEdge,
            "/usr/bin/microsoft-edge",
        ),
    ];

    #[cfg(target_os = "macos")]
    let candidates: &[(BrowserBinarySource, &str)] = &[
        (
            BrowserBinarySource::InstalledChrome,
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ),
        (
            BrowserBinarySource::InstalledEdge,
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ),
        (
            BrowserBinarySource::InstalledChromium,
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ),
    ];

    #[cfg(windows)]
    let candidates: &[(BrowserBinarySource, &str)] = &[
        (
            BrowserBinarySource::InstalledChrome,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ),
        (
            BrowserBinarySource::InstalledChrome,
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ),
        (
            BrowserBinarySource::InstalledEdge,
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        ),
        (
            BrowserBinarySource::InstalledEdge,
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ),
    ];

    for &(source, raw_path) in candidates {
        let p = PathBuf::from(raw_path);
        if p.is_file() {
            return Some((source, p));
        }
    }
    None
}
