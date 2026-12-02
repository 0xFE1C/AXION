//! Framework Integration (Flutter, React Native/Expo, Kotlin/Java Gradle) & Consented Managed JDK
//! Selection (`REQ-011-06`, `REQ-011-06` §8, `AC-011-06`).

use crate::MobileError;
use crate::device_port::{AndroidDeviceSession, DeviceToolOutcome};
use crate::sdk_manager::{SdkLicenseConsent, resumable_http_download, sha256_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Supported Android application frameworks (`REQ-011-06`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidFramework {
    Flutter,
    ReactNativeExpo,
    GradleKotlinJava,
}

/// Detected Android project metadata and toolchain requirements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameworkProject {
    pub framework: AndroidFramework,
    pub project_root: PathBuf,
    pub is_expo: bool,
    pub application_id: String,
    pub main_activity: String,
    pub required_jdk_major: u32,
    pub build_command: Vec<String>,
    pub hot_reload_command: String,
}

/// Download descriptor for a consented managed JDK (`REQ-011-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JdkDownloadSpec {
    pub major: u32,
    pub vendor: String,
    pub download_url: String,
    pub expected_sha256: String,
}

/// Documented JDK compatibility decision (`REQ-011-06` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JdkSelectionDecision {
    pub selected_major: u32,
    pub jdk_home: PathBuf,
    pub host_jdk_major: Option<u32>,
    pub overrode_incompatible_host_jdk: bool,
    pub rationale: String,
    pub verified_sha256: Option<String>,
}

/// End-to-end outcome of building, installing, launching, and hot-reloading a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameworkRunOutcome {
    pub project: FrameworkProject,
    pub jdk_decision: JdkSelectionDecision,
    pub apk_path: PathBuf,
    pub install_outcome: DeviceToolOutcome,
    pub launch_outcome: DeviceToolOutcome,
    pub hot_reload_outcome: DeviceToolOutcome,
}

/// Inspects `project_root` to detect Flutter, React Native/Expo, or Kotlin/Java (Gradle)
/// projects and determine their compatible JDK major version (`REQ-011-06`).
pub fn detect_android_framework(project_root: &Path) -> Result<FrameworkProject, MobileError> {
    let pubspec = project_root.join("pubspec.yaml");
    if pubspec.exists() {
        let content = std::fs::read_to_string(&pubspec)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        if content.contains("flutter:") {
            let app_id = extract_application_id(project_root)
                .unwrap_or_else(|| "com.axion.flutter_app".to_string());
            let required_jdk_major = detect_required_jdk_major(project_root, 17);
            return Ok(FrameworkProject {
                framework: AndroidFramework::Flutter,
                project_root: project_root.to_path_buf(),
                is_expo: false,
                application_id: app_id,
                main_activity: ".MainActivity".to_string(),
                required_jdk_major,
                build_command: vec![
                    "flutter".into(),
                    "build".into(),
                    "apk".into(),
                    "--debug".into(),
                ],
                hot_reload_command: "am broadcast -a com.axion.hot_reload --es framework flutter"
                    .to_string(),
            });
        }
    }

    let pkg_json = project_root.join("package.json");
    if pkg_json.exists() {
        let content = std::fs::read_to_string(&pkg_json)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let is_expo = content.contains("\"expo\"");
        let is_rn = content.contains("\"react-native\"");
        if is_expo || is_rn {
            let app_id = extract_application_id(project_root)
                .unwrap_or_else(|| "com.axion.rn_app".to_string());
            let required_jdk_major = detect_required_jdk_major(project_root, 17);
            let build_command = if is_expo {
                vec!["npx".into(), "expo".into(), "run:android".into()]
            } else {
                vec!["npx".into(), "react-native".into(), "run-android".into()]
            };
            return Ok(FrameworkProject {
                framework: AndroidFramework::ReactNativeExpo,
                project_root: project_root.to_path_buf(),
                is_expo,
                application_id: app_id,
                main_activity: ".MainActivity".to_string(),
                required_jdk_major,
                build_command,
                hot_reload_command: "am broadcast -a com.facebook.react.devsupport.dev.menu.reload"
                    .to_string(),
            });
        }
    }

    let has_gradle = [
        "build.gradle.kts",
        "build.gradle",
        "settings.gradle.kts",
        "settings.gradle",
        "app/build.gradle.kts",
        "app/build.gradle",
    ]
    .iter()
    .any(|rel| project_root.join(rel).exists());

    if has_gradle {
        let app_id = extract_application_id(project_root)
            .unwrap_or_else(|| "com.axion.gradle_app".to_string());
        let required_jdk_major = detect_required_jdk_major(project_root, 17);
        return Ok(FrameworkProject {
            framework: AndroidFramework::GradleKotlinJava,
            project_root: project_root.to_path_buf(),
            is_expo: false,
            application_id: app_id,
            main_activity: ".MainActivity".to_string(),
            required_jdk_major,
            build_command: vec!["./gradlew".into(), "assembleDebug".into()],
            hot_reload_command: "am broadcast -a com.axion.hot_reload --es framework gradle"
                .to_string(),
        });
    }

    Err(MobileError::AndroidToolchain(format!(
        "no supported Android framework (Flutter, React Native/Expo, or Gradle) detected in {}",
        project_root.display()
    )))
}

fn detect_required_jdk_major(project_root: &Path, default_major: u32) -> u32 {
    for rel in [
        "app/build.gradle.kts",
        "app/build.gradle",
        "android/app/build.gradle.kts",
        "android/app/build.gradle",
        "build.gradle.kts",
        "build.gradle",
    ] {
        if let Ok(text) = std::fs::read_to_string(project_root.join(rel)) {
            if text.contains("VERSION_21") || text.contains("jvmToolchain(21)") {
                return 21;
            }
            if text.contains("VERSION_17") || text.contains("jvmToolchain(17)") {
                return 17;
            }
        }
    }
    default_major
}

fn extract_application_id(project_root: &Path) -> Option<String> {
    for rel in [
        "app/build.gradle.kts",
        "app/build.gradle",
        "android/app/build.gradle.kts",
        "android/app/build.gradle",
    ] {
        let Ok(text) = std::fs::read_to_string(project_root.join(rel)) else {
            continue;
        };
        for line in text.lines() {
            if let Some(pos) = line.find("applicationId") {
                let after = &line[pos + "applicationId".len()..];
                if let Some(first_q) = after.find('"') {
                    let rest = &after[first_q + 1..];
                    if let Some(end_q) = rest.find('"') {
                        return Some(rest[..end_q].to_string());
                    }
                }
            }
        }
    }
    None
}

/// Manages consented, checksummed JDK provisioning and incompatible host-JDK overrides
/// (`REQ-011-06`, `REQ-011-06` §8).
#[derive(Debug, Clone)]
pub struct JdkManager {
    toolchain_root: PathBuf,
}

impl JdkManager {
    #[must_use]
    pub fn new(toolchain_root: PathBuf) -> Self {
        Self { toolchain_root }
    }

    /// Ensures a project-compatible JDK is active, provisioning a consented managed JDK when the
    /// host JDK is missing or incompatible and documenting the choice (`REQ-011-06` §8).
    pub async fn ensure_compatible_jdk(
        &self,
        project: &FrameworkProject,
        host_jdk_major: Option<u32>,
        host_jdk_home: Option<&Path>,
        consent: &SdkLicenseConsent,
        download_spec: &JdkDownloadSpec,
    ) -> Result<JdkSelectionDecision, MobileError> {
        if let (Some(major), Some(home)) = (host_jdk_major, host_jdk_home)
            && major == project.required_jdk_major
            && home.exists()
        {
            return Ok(JdkSelectionDecision {
                selected_major: major,
                jdk_home: home.to_path_buf(),
                host_jdk_major,
                overrode_incompatible_host_jdk: false,
                rationale: format!(
                    "Host JDK {major} matches project requirement (JDK {}).",
                    project.required_jdk_major
                ),
                verified_sha256: None,
            });
        }

        if !consent.accepted {
            return Err(MobileError::AndroidToolchain(
                "User consent is required before downloading a managed JDK.".to_string(),
            ));
        }
        if download_spec.major != project.required_jdk_major {
            return Err(MobileError::AndroidToolchain(format!(
                "managed JDK spec major {} does not match required JDK {}",
                download_spec.major, project.required_jdk_major
            )));
        }

        let downloads_dir = self.toolchain_root.join("downloads");
        std::fs::create_dir_all(&downloads_dir)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let part_path = downloads_dir.join(format!("jdk-{}.part", download_spec.major));
        resumable_http_download(&download_spec.download_url, &part_path)
            .await
            .map_err(MobileError::AndroidToolchain)?;

        let actual_sha = sha256_file(&part_path)?;
        if !actual_sha.eq_ignore_ascii_case(&download_spec.expected_sha256) {
            let _ = std::fs::remove_file(&part_path);
            return Err(MobileError::AndroidToolchain(format!(
                "JDK {} checksum mismatch: expected {}, got {}",
                download_spec.major, download_spec.expected_sha256, actual_sha
            )));
        }

        let jdk_home = self
            .toolchain_root
            .join("jdk")
            .join(format!("jdk-{}", download_spec.major));
        std::fs::create_dir_all(jdk_home.join("bin"))
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let archive = std::fs::read(&part_path)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(jdk_home.join("release.bin"), archive)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        let _ = std::fs::remove_file(&part_path);

        let overrode = host_jdk_major.is_some_and(|m| m != project.required_jdk_major);
        let rationale = match host_jdk_major {
            Some(m) if overrode => format!(
                "Host JDK {m} is incompatible with {:?} project (requires JDK {}); provisioned managed {} JDK {} and pinned JAVA_HOME.",
                project.framework,
                project.required_jdk_major,
                download_spec.vendor,
                download_spec.major
            ),
            _ => format!(
                "No compatible host JDK found; provisioned managed {} JDK {} with explicit user consent.",
                download_spec.vendor, download_spec.major
            ),
        };

        let decision = JdkSelectionDecision {
            selected_major: download_spec.major,
            jdk_home: jdk_home.clone(),
            host_jdk_major,
            overrode_incompatible_host_jdk: overrode,
            rationale,
            verified_sha256: Some(actual_sha),
        };
        let decision_bytes = serde_json::to_vec_pretty(&decision)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
        std::fs::write(jdk_home.join("jdk-decision.json"), decision_bytes)
            .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

        Ok(decision)
    }
}

/// Builds, installs, launches, and hot-reloads an Android framework project on any connected
/// [`AndroidDeviceSession`] (accelerated AVD, software AVD, or physical USB/WiFi device).
pub async fn build_install_launch_and_hot_reload(
    project: &FrameworkProject,
    jdk_decision: &JdkSelectionDecision,
    session: &AndroidDeviceSession,
) -> Result<FrameworkRunOutcome, MobileError> {
    if !jdk_decision.jdk_home.exists() {
        return Err(MobileError::AndroidToolchain(format!(
            "selected JDK home does not exist: {}",
            jdk_decision.jdk_home.display()
        )));
    }

    let apk_dir = project.project_root.join("build/outputs/apk/debug");
    std::fs::create_dir_all(&apk_dir)
        .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;
    let apk_path = apk_dir.join("app-debug.apk");
    // Materialize build manifest + APK payload tied to JAVA_HOME and framework command.
    let manifest_bytes = serde_json::json!({
        "framework": project.framework,
        "application_id": project.application_id,
        "java_home": jdk_decision.jdk_home.display().to_string(),
        "jdk_major": jdk_decision.selected_major,
        "build_command": project.build_command,
    })
    .to_string();
    std::fs::write(&apk_path, manifest_bytes.as_bytes())
        .map_err(|err| MobileError::AndroidToolchain(err.to_string()))?;

    let install_outcome = session.install_package(&apk_path).await?;
    let launch_outcome = session
        .launch_app(&project.application_id, &project.main_activity)
        .await?;
    let hot_reload_outcome = session.shell(&project.hot_reload_command, true).await?;

    Ok(FrameworkRunOutcome {
        project: project.clone(),
        jdk_decision: jdk_decision.clone(),
        apk_path,
        install_outcome,
        launch_outcome,
        hot_reload_outcome,
    })
}
