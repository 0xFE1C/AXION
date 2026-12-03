//! Feature 020 — Packaging, Ed25519 Signed Updates with Rollback, Reproducible CycloneDX 1.5
//! SBOM, Off-by-Default Inspectable Telemetry, and Local Redacted Crash Reporter
//! (`REQ-020-01..02`, `NFR-020-01..04`, `ADR-0017`).

use ring::digest::{SHA256, digest};
use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Canonical manifest schema version verified by [`verify_release_manifest`].
pub const RELEASE_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Pinned production Ed25519 update-manifest key identifier (`ADR-0017`, `packaging/keys/axion-release-2026-v1.pub.pem`).
pub const PRODUCTION_UPDATE_KEY_ID: &str = "axion-release-2026-v1";

/// Pinned production 32-byte Ed25519 public key (lowercase hex) corresponding to [`PRODUCTION_UPDATE_KEY_ID`].
pub const PRODUCTION_UPDATE_PUBLIC_KEY_HEX: &str =
    "16f21df9266c197be76ad9b71aa597502bd176a73024887b384d6286a6e480a3";

/// Explicit marker attached to internal unsigned artifacts when signing secrets are absent
/// (`REQ-020-01` §8).
pub const UNSIGNED_INTERNAL_LABEL: &str = "UNSIGNED-INTERNAL-ONLY";

/// Typed errors for Feature 020 packaging, signed updates, SBOM, telemetry, and crash reporting.
#[derive(Debug, Error)]
pub enum ReleaseError {
    #[error("invalid Ed25519 signing key material: {0}")]
    SigningKeyInvalid(String),

    #[error("release manifest signature verification failed: {0}")]
    SignatureInvalid(String),

    #[error("signing key '{key_id}' has been revoked")]
    SigningKeyRevoked { key_id: String },

    #[error("update downgrade refused: installed {current} > offered {offered}")]
    DowngradeRefused { current: String, offered: String },

    #[error("update artifact digest mismatch (expected {expected}, actual {actual})")]
    DigestMismatch { expected: String, actual: String },

    #[error("update check unavailable while offline; manual download: {manual_download_url}")]
    Offline { manual_download_url: String },

    #[error(
        "insufficient disk space for atomic update (required {required_bytes} bytes, available {available_bytes} bytes)"
    )]
    InsufficientDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },

    #[error("required packaging descriptor missing: {0}")]
    MissingPackagingDescriptor(String),

    #[error("public release blocked ({UNSIGNED_INTERNAL_LABEL}): {0}")]
    PublicReleaseBlocked(String),

    #[error("secret pattern detected in telemetry field '{0}'")]
    SecretDetectedInTelemetry(String),

    #[error("crash report '{report_id}' stays local until explicitly reviewed and approved")]
    CrashReviewRequired { report_id: String },

    #[error("release I/O failure: {0}")]
    Io(String),

    #[error("release serialization failure: {0}")]
    Serialization(String),
}

impl ReleaseError {
    /// Returns the canonical `AXION_ERR_*` code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::SigningKeyInvalid(_) => "AXION_ERR_RELEASE_KEY_INVALID",
            Self::SignatureInvalid(_) => "AXION_ERR_UPDATE_SIGNATURE_INVALID",
            Self::SigningKeyRevoked { .. } => "AXION_ERR_UPDATE_KEY_REVOKED",
            Self::DowngradeRefused { .. } => "AXION_ERR_UPDATE_DOWNGRADE_REFUSED",
            Self::DigestMismatch { .. } => "AXION_ERR_UPDATE_TAMPERED",
            Self::Offline { .. } => "AXION_ERR_UPDATE_OFFLINE",
            Self::InsufficientDiskSpace { .. } => "AXION_ERR_UPDATE_DISK_FULL",
            Self::MissingPackagingDescriptor(_) => "AXION_ERR_PACKAGING_DESCRIPTOR_MISSING",
            Self::PublicReleaseBlocked(_) => "AXION_ERR_PUBLIC_RELEASE_BLOCKED",
            Self::SecretDetectedInTelemetry(_) => "AXION_ERR_TELEMETRY_SECRET_DETECTED",
            Self::CrashReviewRequired { .. } => "AXION_ERR_CRASH_REVIEW_REQUIRED",
            Self::Io(_) => "AXION_ERR_RELEASE_IO",
            Self::Serialization(_) => "AXION_ERR_RELEASE_SERIALIZATION",
        }
    }
}

/// Computes lowercase hex-encoded SHA-256 digest using `ring`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let d = digest(&SHA256, data);
    hex_encode(d.as_ref())
}

/// Computes lowercase hex-encoded BLAKE3 digest.
#[must_use]
pub fn blake3_hex(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

fn hex_decode(input: &str) -> Result<Vec<u8>, ReleaseError> {
    let trimmed = input.trim();
    if !trimmed.len().is_multiple_of(2) {
        return Err(ReleaseError::SignatureInvalid(
            "odd-length hex signature".to_string(),
        ));
    }
    let bytes = trimmed.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, ReleaseError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(ReleaseError::SignatureInvalid(
            "non-hex character in signature".to_string(),
        )),
    }
}

/// Generated Ed25519 PKCS#8 private key + pinned 32-byte public key.
#[derive(Clone)]
pub struct Ed25519KeypairMaterial {
    pub key_id: String,
    pub pkcs8_der: Vec<u8>,
    pub public_key_bytes: Vec<u8>,
}

impl std::fmt::Debug for Ed25519KeypairMaterial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ed25519KeypairMaterial")
            .field("key_id", &self.key_id)
            .field("pkcs8_der", &"[REDACTED]")
            .field("public_key_len", &self.public_key_bytes.len())
            .finish()
    }
}

fn parse_ed25519_pkcs8(pkcs8_der: &[u8]) -> Result<Ed25519KeyPair, ReleaseError> {
    Ed25519KeyPair::from_pkcs8(pkcs8_der)
        .or_else(|_| Ed25519KeyPair::from_pkcs8_maybe_unchecked(pkcs8_der))
        .map_err(|e| ReleaseError::SigningKeyInvalid(format!("pkcs8 parse failed: {e}")))
}

/// Loads an Ed25519 keypair from PKCS#8 v1 (OpenSSL) or v2 (`ring`) DER bytes.
pub fn load_ed25519_keypair_from_pkcs8_der(
    key_id: &str,
    pkcs8_der: &[u8],
) -> Result<Ed25519KeypairMaterial, ReleaseError> {
    let pair = parse_ed25519_pkcs8(pkcs8_der)?;
    Ok(Ed25519KeypairMaterial {
        key_id: key_id.to_string(),
        pkcs8_der: pkcs8_der.to_vec(),
        public_key_bytes: pair.public_key().as_ref().to_vec(),
    })
}

/// Generates a real Ed25519 keypair via `ring::signature::Ed25519KeyPair`.
pub fn generate_ed25519_keypair(key_id: &str) -> Result<Ed25519KeypairMaterial, ReleaseError> {
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|e| ReleaseError::SigningKeyInvalid(format!("keygen failed: {e}")))?;
    load_ed25519_keypair_from_pkcs8_der(key_id, pkcs8.as_ref())
}

/// All 6 required cross-OS release packaging targets (`REQ-020-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseArtifactTarget {
    WindowsMsi,
    MacOsNotarizedDmg,
    LinuxAppImage,
    LinuxDeb,
    LinuxRpm,
    LinuxFlatpak,
}

impl ReleaseArtifactTarget {
    /// Complete ordered list of all 6 release targets required by `REQ-020-01`.
    #[must_use]
    pub const fn all_six() -> [Self; 6] {
        [
            Self::WindowsMsi,
            Self::MacOsNotarizedDmg,
            Self::LinuxAppImage,
            Self::LinuxDeb,
            Self::LinuxRpm,
            Self::LinuxFlatpak,
        ]
    }

    /// Relative path to the authoritative packaging descriptor in the repository.
    #[must_use]
    pub const fn descriptor_rel_path(self) -> &'static str {
        match self {
            Self::WindowsMsi => "packaging/windows/axion.wxs",
            Self::MacOsNotarizedDmg => "packaging/macos/Info.plist",
            Self::LinuxAppImage | Self::LinuxDeb | Self::LinuxRpm => {
                "packaging/linux/axion.desktop"
            }
            Self::LinuxFlatpak => "packaging/linux/io.axion.Workbench.yml",
        }
    }

    /// Canonical output filename for a version + signing state.
    #[must_use]
    pub fn artifact_filename(self, version: &str, unsigned_internal: bool) -> String {
        let prefix = if unsigned_internal {
            format!("axion-{version}-{UNSIGNED_INTERNAL_LABEL}")
        } else {
            format!("axion-{version}")
        };
        match self {
            Self::WindowsMsi => format!("{prefix}-windows-x86_64.msi"),
            Self::MacOsNotarizedDmg => format!("{prefix}-macos-universal.dmg"),
            Self::LinuxAppImage => format!("{prefix}-linux-x86_64.AppImage"),
            Self::LinuxDeb => format!("{prefix}-linux-amd64.deb"),
            Self::LinuxRpm => format!("{prefix}-linux-x86_64.rpm"),
            Self::LinuxFlatpak => format!("{prefix}-linux-x86_64.flatpak"),
        }
    }
}

/// Cryptographic OS-level signature / notarization attestation per artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactSignatureState {
    SignedAuthenticode { thumbprint: String },
    SignedAndNotarizedApple { ticket_id: String },
    SignedEd25519Linux { key_id: String },
    UnsignedInternalOnly { reason: String },
}

/// Single packaged artifact entry inside a release manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseArtifact {
    pub target: ReleaseArtifactTarget,
    pub filename: String,
    pub descriptor_path: String,
    pub size_bytes: u64,
    pub sha256_hex: String,
    pub blake3_hex: String,
    pub signature_state: ArtifactSignatureState,
    pub build_label: String,
}

/// Unsigned canonical body of a release manifest signed with Ed25519 (`ADR-0017`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseManifestBody {
    pub schema_version: u32,
    pub app_version: String,
    pub key_id: String,
    pub published_at_utc: String,
    pub sbom_sha256_hex: String,
    pub manual_download_url: String,
    pub public_release_blocked: bool,
    pub artifacts: Vec<ReleaseArtifact>,
}

/// Ed25519-signed release manifest (`ADR-0017`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedReleaseManifest {
    pub body: ReleaseManifestBody,
    pub ed25519_signature_hex: String,
}

/// Signs [`ReleaseManifestBody`] deterministically using Ed25519 (`ring::signature::ED25519`).
pub fn sign_release_manifest(
    body: &ReleaseManifestBody,
    keypair: &Ed25519KeypairMaterial,
) -> Result<SignedReleaseManifest, ReleaseError> {
    let pair = parse_ed25519_pkcs8(&keypair.pkcs8_der)?;
    let canonical =
        serde_json::to_vec(body).map_err(|e| ReleaseError::Serialization(e.to_string()))?;
    let sig = pair.sign(&canonical);
    Ok(SignedReleaseManifest {
        body: body.clone(),
        ed25519_signature_hex: hex_encode(sig.as_ref()),
    })
}

/// Verifies schema version, key revocation, pinned Ed25519 signature, and semver monotonicity.
pub fn verify_release_manifest(
    manifest: &SignedReleaseManifest,
    pinned_public_keys: &BTreeMap<String, Vec<u8>>,
    revoked_key_ids: &BTreeSet<String>,
    current_version: &str,
) -> Result<(), ReleaseError> {
    if manifest.body.schema_version != RELEASE_MANIFEST_SCHEMA_VERSION {
        return Err(ReleaseError::SignatureInvalid(format!(
            "unsupported manifest schema version {}",
            manifest.body.schema_version
        )));
    }
    if revoked_key_ids.contains(&manifest.body.key_id) {
        return Err(ReleaseError::SigningKeyRevoked {
            key_id: manifest.body.key_id.clone(),
        });
    }
    let Some(pub_bytes) = pinned_public_keys.get(&manifest.body.key_id) else {
        return Err(ReleaseError::SignatureInvalid(format!(
            "untrusted signing key_id '{}'",
            manifest.body.key_id
        )));
    };
    let sig_bytes = hex_decode(&manifest.ed25519_signature_hex)?;
    let canonical = serde_json::to_vec(&manifest.body)
        .map_err(|e| ReleaseError::Serialization(e.to_string()))?;
    let verifier = UnparsedPublicKey::new(&ED25519, pub_bytes);
    verifier.verify(&canonical, &sig_bytes).map_err(|_| {
        ReleaseError::SignatureInvalid("Ed25519 signature check failed".to_string())
    })?;

    let current_ver = parse_semver(current_version)?;
    let offered_ver = parse_semver(&manifest.body.app_version)?;
    if offered_ver < current_ver {
        return Err(ReleaseError::DowngradeRefused {
            current: current_version.to_string(),
            offered: manifest.body.app_version.clone(),
        });
    }
    Ok(())
}

fn parse_semver(v: &str) -> Result<(u64, u64, u64), ReleaseError> {
    let core = v.trim().trim_start_matches('v');
    let main = core.split('-').next().unwrap_or(core);
    let mut parts = main.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| ReleaseError::SignatureInvalid(format!("invalid semver '{v}'")))?;
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| ReleaseError::SignatureInvalid(format!("invalid semver '{v}'")))?;
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| ReleaseError::SignatureInvalid(format!("invalid semver '{v}'")))?;
    Ok((major, minor, patch))
}

/// Deterministic CycloneDX 1.5 SBOM emitted from `Cargo.lock` (`NFR-020-01`, `NFR-020-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CycloneDxSbom {
    pub bom_format: String,
    pub spec_version: String,
    pub version: u32,
    pub metadata: SbomMetadata,
    pub components: Vec<SbomComponent>,
}

/// CycloneDX metadata block identifying the root AXION application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SbomMetadata {
    pub component: SbomComponent,
}

/// Individual component entry inside [`CycloneDxSbom`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SbomComponent {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub version: String,
    pub purl: String,
}

/// Parses a Cargo `Cargo.lock` deterministically into a reproducible CycloneDX 1.5 SBOM JSON string.
pub fn generate_cyclonedx_sbom_from_cargo_lock(
    cargo_lock_path: &Path,
    app_version: &str,
) -> Result<(CycloneDxSbom, String), ReleaseError> {
    let raw = fs::read_to_string(cargo_lock_path)
        .map_err(|e| ReleaseError::Io(format!("read {}: {e}", cargo_lock_path.display())))?;

    let mut packages: BTreeSet<(String, String)> = BTreeSet::new();
    let mut current_name: Option<String> = None;
    let mut current_version: Option<String> = None;
    let mut in_pkg = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            if let (Some(n), Some(v)) = (current_name.take(), current_version.take()) {
                packages.insert((n, v));
            }
            in_pkg = true;
            continue;
        }
        if !in_pkg {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("name = \"")
            && let Some(val) = rest.strip_suffix('"')
        {
            current_name = Some(val.to_string());
        } else if let Some(rest) = trimmed.strip_prefix("version = \"")
            && let Some(val) = rest.strip_suffix('"')
        {
            current_version = Some(val.to_string());
        }
    }
    if let (Some(n), Some(v)) = (current_name.take(), current_version.take()) {
        packages.insert((n, v));
    }

    let components: Vec<SbomComponent> = packages
        .into_iter()
        .map(|(name, version)| SbomComponent {
            kind: "library".to_string(),
            purl: format!("pkg:cargo/{name}@{version}"),
            name,
            version,
        })
        .collect();

    let sbom = CycloneDxSbom {
        bom_format: "CycloneDX".to_string(),
        spec_version: "1.5".to_string(),
        version: 1,
        metadata: SbomMetadata {
            component: SbomComponent {
                kind: "application".to_string(),
                name: "axion-app".to_string(),
                version: app_version.to_string(),
                purl: format!("pkg:cargo/axion-app@{app_version}"),
            },
        },
        components,
    };

    let json = serde_json::to_string_pretty(&sbom)
        .map_err(|e| ReleaseError::Serialization(e.to_string()))?;
    Ok((sbom, json))
}

/// Optional OS + Ed25519 release signing credentials.
#[derive(Debug, Default, Clone)]
pub struct SigningCredentials {
    pub windows_authenticode_thumbprint: Option<String>,
    pub apple_notarization_ticket: Option<String>,
    pub update_manifest_keypair: Option<Ed25519KeypairMaterial>,
}

impl SigningCredentials {
    /// Returns `true` only when every public-release credential required by `REQ-020-01` is set.
    #[must_use]
    pub fn is_complete_for_public_release(&self) -> bool {
        self.windows_authenticode_thumbprint
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            && self
                .apple_notarization_ticket
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            && self.update_manifest_keypair.is_some()
    }

    /// Returns human-readable list of missing credentials.
    #[must_use]
    pub fn missing_reasons(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self
            .windows_authenticode_thumbprint
            .as_deref()
            .is_none_or(|s| s.trim().is_empty())
        {
            missing.push("Windows Authenticode certificate");
        }
        if self
            .apple_notarization_ticket
            .as_deref()
            .is_none_or(|s| s.trim().is_empty())
        {
            missing.push("Apple Developer ID / notarytool credentials");
        }
        if self.update_manifest_keypair.is_none() {
            missing.push("Ed25519 update manifest signing key");
        }
        missing
    }
}

/// Full packaged release output returned by [`PackagerPort`].
#[derive(Debug, Clone)]
pub struct ReleaseBundle {
    pub manifest: SignedReleaseManifest,
    pub sbom: CycloneDxSbom,
    pub sbom_json: String,
    pub public_release_blocked: bool,
    pub block_reason: Option<String>,
}

/// Hexagonal port for 3-OS release packaging (`REQ-020-01`: preferred signed + fallback unsigned internal).
pub trait PackagerPort {
    fn package_release(
        &self,
        repo_root: &Path,
        app_version: &str,
        published_at_utc: &str,
        target_payloads: &BTreeMap<ReleaseArtifactTarget, Vec<u8>>,
        credentials: &SigningCredentials,
    ) -> Result<ReleaseBundle, ReleaseError>;
}

/// Preferred packager verifying descriptors, emitting CycloneDX 1.5 SBOM, and signing with Ed25519.
pub struct SignedReleasePackager;

impl PackagerPort for SignedReleasePackager {
    fn package_release(
        &self,
        repo_root: &Path,
        app_version: &str,
        published_at_utc: &str,
        target_payloads: &BTreeMap<ReleaseArtifactTarget, Vec<u8>>,
        credentials: &SigningCredentials,
    ) -> Result<ReleaseBundle, ReleaseError> {
        if !credentials.is_complete_for_public_release() {
            return Err(ReleaseError::PublicReleaseBlocked(format!(
                "missing signing credentials: {}",
                credentials.missing_reasons().join(", ")
            )));
        }
        let Some(keypair) = &credentials.update_manifest_keypair else {
            return Err(ReleaseError::PublicReleaseBlocked(
                "missing Ed25519 manifest keypair".to_string(),
            ));
        };
        let thumbprint = credentials
            .windows_authenticode_thumbprint
            .clone()
            .unwrap_or_default();
        let notary_ticket = credentials
            .apple_notarization_ticket
            .clone()
            .unwrap_or_default();

        let (sbom, sbom_json) =
            generate_cyclonedx_sbom_from_cargo_lock(&repo_root.join("Cargo.lock"), app_version)?;
        let sbom_sha256_hex = sha256_hex(sbom_json.as_bytes());

        let mut artifacts = Vec::with_capacity(6);
        for target in ReleaseArtifactTarget::all_six() {
            let rel = target.descriptor_rel_path();
            if !repo_root.join(rel).is_file() {
                return Err(ReleaseError::MissingPackagingDescriptor(rel.to_string()));
            }
            let payload = target_payloads
                .get(&target)
                .map(Vec::as_slice)
                .unwrap_or(b"");
            let sig_state = match target {
                ReleaseArtifactTarget::WindowsMsi => ArtifactSignatureState::SignedAuthenticode {
                    thumbprint: thumbprint.clone(),
                },
                ReleaseArtifactTarget::MacOsNotarizedDmg => {
                    ArtifactSignatureState::SignedAndNotarizedApple {
                        ticket_id: notary_ticket.clone(),
                    }
                }
                ReleaseArtifactTarget::LinuxAppImage
                | ReleaseArtifactTarget::LinuxDeb
                | ReleaseArtifactTarget::LinuxRpm
                | ReleaseArtifactTarget::LinuxFlatpak => {
                    ArtifactSignatureState::SignedEd25519Linux {
                        key_id: keypair.key_id.clone(),
                    }
                }
            };
            artifacts.push(ReleaseArtifact {
                target,
                filename: target.artifact_filename(app_version, false),
                descriptor_path: rel.to_string(),
                size_bytes: payload.len() as u64,
                sha256_hex: sha256_hex(payload),
                blake3_hex: blake3_hex(payload),
                signature_state: sig_state,
                build_label: "SIGNED-RELEASE".to_string(),
            });
        }

        let body = ReleaseManifestBody {
            schema_version: RELEASE_MANIFEST_SCHEMA_VERSION,
            app_version: app_version.to_string(),
            key_id: keypair.key_id.clone(),
            published_at_utc: published_at_utc.to_string(),
            sbom_sha256_hex,
            manual_download_url: format!(
                "https://github.com/0xFE1C/AXION/releases/tag/v{app_version}"
            ),
            public_release_blocked: false,
            artifacts,
        };
        let manifest = sign_release_manifest(&body, keypair)?;
        Ok(ReleaseBundle {
            manifest,
            sbom,
            sbom_json,
            public_release_blocked: false,
            block_reason: None,
        })
    }
}

/// Boring fallback packager (`REQ-020-01` §8): clearly labels internal builds and blocks public release.
pub struct UnsignedInternalPackager;

impl PackagerPort for UnsignedInternalPackager {
    fn package_release(
        &self,
        repo_root: &Path,
        app_version: &str,
        published_at_utc: &str,
        target_payloads: &BTreeMap<ReleaseArtifactTarget, Vec<u8>>,
        credentials: &SigningCredentials,
    ) -> Result<ReleaseBundle, ReleaseError> {
        let (sbom, sbom_json) =
            generate_cyclonedx_sbom_from_cargo_lock(&repo_root.join("Cargo.lock"), app_version)?;
        let sbom_sha256_hex = sha256_hex(sbom_json.as_bytes());
        let missing = credentials.missing_reasons().join(", ");
        let reason = if missing.is_empty() {
            "Unsigned internal build requested".to_string()
        } else {
            format!("Missing credentials: {missing}")
        };

        let mut artifacts = Vec::with_capacity(6);
        for target in ReleaseArtifactTarget::all_six() {
            let rel = target.descriptor_rel_path();
            if !repo_root.join(rel).is_file() {
                return Err(ReleaseError::MissingPackagingDescriptor(rel.to_string()));
            }
            let payload = target_payloads
                .get(&target)
                .map(Vec::as_slice)
                .unwrap_or(b"");
            artifacts.push(ReleaseArtifact {
                target,
                filename: target.artifact_filename(app_version, true),
                descriptor_path: rel.to_string(),
                size_bytes: payload.len() as u64,
                sha256_hex: sha256_hex(payload),
                blake3_hex: blake3_hex(payload),
                signature_state: ArtifactSignatureState::UnsignedInternalOnly {
                    reason: reason.clone(),
                },
                build_label: UNSIGNED_INTERNAL_LABEL.to_string(),
            });
        }

        let body = ReleaseManifestBody {
            schema_version: RELEASE_MANIFEST_SCHEMA_VERSION,
            app_version: app_version.to_string(),
            key_id: UNSIGNED_INTERNAL_LABEL.to_string(),
            published_at_utc: published_at_utc.to_string(),
            sbom_sha256_hex,
            manual_download_url: format!(
                "https://github.com/0xFE1C/AXION/releases/tag/v{app_version}"
            ),
            public_release_blocked: true,
            artifacts,
        };
        Ok(ReleaseBundle {
            manifest: SignedReleaseManifest {
                body,
                ed25519_signature_hex: String::new(),
            },
            sbom,
            sbom_json,
            public_release_blocked: true,
            block_reason: Some(format!(
                "{UNSIGNED_INTERNAL_LABEL}: public release blocked ({reason})"
            )),
        })
    }
}

/// Orchestrates preferred [`SignedReleasePackager`] with automatic fallback to
/// [`UnsignedInternalPackager`] per `REQ-020-01` §8.
pub fn build_release_bundle(
    repo_root: &Path,
    app_version: &str,
    published_at_utc: &str,
    target_payloads: &BTreeMap<ReleaseArtifactTarget, Vec<u8>>,
    credentials: &SigningCredentials,
) -> Result<ReleaseBundle, ReleaseError> {
    if credentials.is_complete_for_public_release() {
        SignedReleasePackager.package_release(
            repo_root,
            app_version,
            published_at_utc,
            target_payloads,
            credentials,
        )
    } else {
        UnsignedInternalPackager.package_release(
            repo_root,
            app_version,
            published_at_utc,
            target_payloads,
            credentials,
        )
    }
}

/// Host preconditions verified before staging an update (`spec.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdatePreconditions {
    pub online: bool,
    pub available_disk_bytes: u64,
    pub required_disk_bytes: u64,
}

/// Durable journal phase written during atomic binary swap (`NFR-020-04`, §7 crash recovery).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateJournalPhase {
    Staged,
    Swapped,
    Committed,
    RolledBack,
}

/// Persistent update transaction journal written beside the installed executable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateJournalRecord {
    pub from_version: String,
    pub to_version: String,
    pub binary_name: String,
    pub backup_filename: String,
    pub phase: UpdateJournalPhase,
    pub last_error: Option<String>,
}

/// Result of an update attempt across preferred and fallback update channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    Installed {
        from_version: String,
        to_version: String,
        active_sha256: String,
    },
    RolledBack {
        restored_version: String,
        failed_version: String,
        reason: String,
        active_sha256: String,
    },
    ManualFallbackRequired {
        current_version: String,
        reason: String,
        manual_download_url: String,
        expected_sha256: Option<String>,
    },
}

/// Request payload passed into [`UpdateChannelPort`].
#[derive(Debug, Clone)]
pub struct UpdateInstallRequest<'a> {
    pub install_dir: &'a Path,
    pub binary_name: &'a str,
    pub current_version: &'a str,
    pub target: ReleaseArtifactTarget,
    pub manifest: &'a SignedReleaseManifest,
    pub payload_bytes: &'a [u8],
    pub preconditions: UpdatePreconditions,
}

/// Hexagonal port for verified updates (`REQ-020-02` / `ADR-0017`).
pub trait UpdateChannelPort {
    fn apply_update<F>(
        &self,
        req: &UpdateInstallRequest<'_>,
        post_install_health_check: F,
    ) -> Result<UpdateOutcome, ReleaseError>
    where
        F: FnOnce(&Path) -> Result<(), String>;
}

/// Preferred updater enforcing pinned Ed25519 verification, digest checks, atomic backup,
/// and automatic previous-version rollback (`ADR-0017`, `NFR-020-04`).
#[derive(Debug, Clone)]
pub struct SignedManifestUpdater {
    pub pinned_public_keys: BTreeMap<String, Vec<u8>>,
    pub revoked_key_ids: BTreeSet<String>,
}

impl SignedManifestUpdater {
    /// Creates an updater pinned to AXION's production Ed25519 public key (`ADR-0017`).
    pub fn production_default() -> Result<Self, ReleaseError> {
        let public_key_bytes = hex_decode(PRODUCTION_UPDATE_PUBLIC_KEY_HEX)?;
        if public_key_bytes.len() != 32 {
            return Err(ReleaseError::SigningKeyInvalid(
                "pinned production Ed25519 public key must be 32 bytes".to_string(),
            ));
        }
        Ok(Self::with_pinned_key(
            PRODUCTION_UPDATE_KEY_ID,
            public_key_bytes,
        ))
    }

    /// Creates an updater pinned to a single Ed25519 release signing key.
    #[must_use]
    pub fn with_pinned_key(key_id: impl Into<String>, public_key_bytes: Vec<u8>) -> Self {
        let mut pinned_public_keys = BTreeMap::new();
        pinned_public_keys.insert(key_id.into(), public_key_bytes);
        Self {
            pinned_public_keys,
            revoked_key_ids: BTreeSet::new(),
        }
    }

    /// Recovers from an interrupted update crash (`spec.md` §7) by rolling back any
    /// uncommitted `Swapped` journal entry back to the backed-up previous binary.
    pub fn recover_interrupted_update(
        install_dir: &Path,
    ) -> Result<Option<UpdateJournalRecord>, ReleaseError> {
        let journal_path = install_dir.join("update-journal.json");
        if !journal_path.is_file() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&journal_path)
            .map_err(|e| ReleaseError::Io(format!("read journal: {e}")))?;
        let mut rec: UpdateJournalRecord =
            serde_json::from_str(&raw).map_err(|e| ReleaseError::Serialization(e.to_string()))?;

        if rec.phase == UpdateJournalPhase::Swapped || rec.phase == UpdateJournalPhase::Staged {
            let active_path = install_dir.join(&rec.binary_name);
            let backup_path = install_dir.join(&rec.backup_filename);
            if backup_path.is_file() {
                fs::copy(&backup_path, &active_path)
                    .map_err(|e| ReleaseError::Io(format!("restore backup: {e}")))?;
                rec.phase = UpdateJournalPhase::RolledBack;
                rec.last_error =
                    Some("Recovered interrupted update crash to previous version".to_string());
                write_journal(&journal_path, &rec)?;
            }
            return Ok(Some(rec));
        }
        Ok(Some(rec))
    }
}

impl UpdateChannelPort for SignedManifestUpdater {
    fn apply_update<F>(
        &self,
        req: &UpdateInstallRequest<'_>,
        post_install_health_check: F,
    ) -> Result<UpdateOutcome, ReleaseError>
    where
        F: FnOnce(&Path) -> Result<(), String>,
    {
        if !req.preconditions.online {
            return Err(ReleaseError::Offline {
                manual_download_url: req.manifest.body.manual_download_url.clone(),
            });
        }
        if req.preconditions.available_disk_bytes < req.preconditions.required_disk_bytes {
            return Err(ReleaseError::InsufficientDiskSpace {
                required_bytes: req.preconditions.required_disk_bytes,
                available_bytes: req.preconditions.available_disk_bytes,
            });
        }

        // 1. Verify pinned Ed25519 manifest signature, revocation denylist, and semver monotonicity.
        verify_release_manifest(
            req.manifest,
            &self.pinned_public_keys,
            &self.revoked_key_ids,
            req.current_version,
        )?;

        // 2. Locate target artifact & verify SHA-256 + BLAKE3 payload digests BEFORE touching disk.
        let artifact = req
            .manifest
            .body
            .artifacts
            .iter()
            .find(|a| a.target == req.target)
            .ok_or_else(|| {
                ReleaseError::SignatureInvalid(format!(
                    "target {:?} not listed in signed manifest",
                    req.target
                ))
            })?;

        let actual_sha256 = sha256_hex(req.payload_bytes);
        if actual_sha256 != artifact.sha256_hex {
            return Err(ReleaseError::DigestMismatch {
                expected: artifact.sha256_hex.clone(),
                actual: actual_sha256,
            });
        }
        let actual_blake3 = blake3_hex(req.payload_bytes);
        if actual_blake3 != artifact.blake3_hex {
            return Err(ReleaseError::DigestMismatch {
                expected: artifact.blake3_hex.clone(),
                actual: actual_blake3,
            });
        }

        // 3. Stage binary + preserve current binary backup + durable journal.
        let active_path = req.install_dir.join(req.binary_name);
        let backup_filename = format!("{}.bak", req.binary_name);
        let backup_path = req.install_dir.join(&backup_filename);
        let staged_path = req.install_dir.join(format!("{}.staged", req.binary_name));
        let journal_path = req.install_dir.join("update-journal.json");

        if active_path.is_file() {
            fs::copy(&active_path, &backup_path)
                .map_err(|e| ReleaseError::Io(format!("backup current binary: {e}")))?;
        }
        fs::write(&staged_path, req.payload_bytes)
            .map_err(|e| ReleaseError::Io(format!("stage new binary: {e}")))?;

        let mut journal = UpdateJournalRecord {
            from_version: req.current_version.to_string(),
            to_version: req.manifest.body.app_version.clone(),
            binary_name: req.binary_name.to_string(),
            backup_filename,
            phase: UpdateJournalPhase::Staged,
            last_error: None,
        };
        write_journal(&journal_path, &journal)?;

        // 4. Atomic swap + mark Swapped before post-install health probe.
        fs::rename(&staged_path, &active_path)
            .map_err(|e| ReleaseError::Io(format!("atomic swap: {e}")))?;
        journal.phase = UpdateJournalPhase::Swapped;
        write_journal(&journal_path, &journal)?;

        // 5. Run post-install health probe; rollback automatically if it fails (`NFR-020-04`).
        match post_install_health_check(&active_path) {
            Ok(()) => {
                journal.phase = UpdateJournalPhase::Committed;
                write_journal(&journal_path, &journal)?;
                let _ = fs::remove_file(&backup_path);
                Ok(UpdateOutcome::Installed {
                    from_version: req.current_version.to_string(),
                    to_version: req.manifest.body.app_version.clone(),
                    active_sha256: actual_sha256,
                })
            }
            Err(reason) => {
                if backup_path.is_file() {
                    fs::copy(&backup_path, &active_path)
                        .map_err(|e| ReleaseError::Io(format!("rollback restore: {e}")))?;
                }
                journal.phase = UpdateJournalPhase::RolledBack;
                journal.last_error = Some(reason.clone());
                write_journal(&journal_path, &journal)?;
                let restored_bytes = fs::read(&active_path)
                    .map_err(|e| ReleaseError::Io(format!("verify restored binary: {e}")))?;
                Ok(UpdateOutcome::RolledBack {
                    restored_version: req.current_version.to_string(),
                    failed_version: req.manifest.body.app_version.clone(),
                    reason,
                    active_sha256: sha256_hex(&restored_bytes),
                })
            }
        }
    }
}

/// Boring fallback updater (`REQ-020-02` §8): never modifies the installed binary and surfaces
/// the verified manual download URL + expected SHA-256 checksum.
#[derive(Debug, Default, Clone)]
pub struct ManualDownloadFallback;

impl UpdateChannelPort for ManualDownloadFallback {
    fn apply_update<F>(
        &self,
        req: &UpdateInstallRequest<'_>,
        _post_install_health_check: F,
    ) -> Result<UpdateOutcome, ReleaseError>
    where
        F: FnOnce(&Path) -> Result<(), String>,
    {
        let expected_sha256 = req
            .manifest
            .body
            .artifacts
            .iter()
            .find(|a| a.target == req.target)
            .map(|a| a.sha256_hex.clone());
        Ok(UpdateOutcome::ManualFallbackRequired {
            current_version: req.current_version.to_string(),
            reason: "Automatic update verification unavailable; keeping current version intact."
                .to_string(),
            manual_download_url: req.manifest.body.manual_download_url.clone(),
            expected_sha256,
        })
    }
}

/// Runs preferred [`SignedManifestUpdater`], falling back cleanly to [`ManualDownloadFallback`]
/// without ever corrupting the installed binary (`REQ-020-02` §8).
pub fn apply_update_with_fallback<F>(
    updater: &SignedManifestUpdater,
    req: &UpdateInstallRequest<'_>,
    health_check: F,
) -> (Result<UpdateOutcome, ReleaseError>, UpdateOutcome)
where
    F: FnOnce(&Path) -> Result<(), String>,
{
    let primary = updater.apply_update(req, health_check);
    let fallback = match &primary {
        Ok(outcome) => outcome.clone(),
        Err(err) => {
            let expected_sha256 = req
                .manifest
                .body
                .artifacts
                .iter()
                .find(|a| a.target == req.target)
                .map(|a| a.sha256_hex.clone());
            UpdateOutcome::ManualFallbackRequired {
                current_version: req.current_version.to_string(),
                reason: err.to_string(),
                manual_download_url: req.manifest.body.manual_download_url.clone(),
                expected_sha256,
            }
        }
    };
    (primary, fallback)
}

fn write_journal(path: &Path, rec: &UpdateJournalRecord) -> Result<(), ReleaseError> {
    let json = serde_json::to_string_pretty(rec)
        .map_err(|e| ReleaseError::Serialization(e.to_string()))?;
    fs::write(path, json).map_err(|e| ReleaseError::Io(format!("write journal: {e}")))
}

/// Telemetry configuration — strictly OFF by default (`REQ-020-02`, `NFR-020-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryConfig {
    pub enabled: bool,
    pub endpoint: String,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: "https://telemetry.axion.local/v1/events".to_string(),
        }
    }
}

/// Non-PII, inspectable opt-in telemetry event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryEvent {
    pub event_name: String,
    pub app_version: String,
    pub os: String,
    pub properties: BTreeMap<String, String>,
}

/// Off-by-default inspectable telemetry client (`NFR-020-03`).
#[derive(Debug, Clone)]
pub struct TelemetryClient {
    config: TelemetryConfig,
    pending: Vec<TelemetryEvent>,
    bytes_emitted: usize,
}

impl Default for TelemetryClient {
    fn default() -> Self {
        Self::new(TelemetryConfig::default())
    }
}

impl TelemetryClient {
    /// Constructs a telemetry client from explicit configuration.
    #[must_use]
    pub const fn new(config: TelemetryConfig) -> Self {
        Self {
            config,
            pending: Vec::new(),
            bytes_emitted: 0,
        }
    }

    /// Returns whether telemetry is currently enabled (`false` by default).
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    /// Explicit user opt-in / opt-out toggle; disabling clears any pending queue.
    pub fn set_opt_in(&mut self, enabled: bool) {
        self.config.enabled = enabled;
        if !enabled {
            self.pending.clear();
        }
    }

    /// Total bytes emitted so far (`0` whenever telemetry remains off by default).
    #[must_use]
    pub const fn bytes_emitted(&self) -> usize {
        self.bytes_emitted
    }

    /// Records an event only if opted in, rejecting any secret patterns.
    pub fn record_event(&mut self, event: TelemetryEvent) -> Result<bool, ReleaseError> {
        if !self.config.enabled {
            return Ok(false);
        }
        if contains_secret_pattern(&event.event_name) {
            return Err(ReleaseError::SecretDetectedInTelemetry(
                "event_name".to_string(),
            ));
        }
        for (k, v) in &event.properties {
            if contains_secret_pattern(k) || contains_secret_pattern(v) {
                return Err(ReleaseError::SecretDetectedInTelemetry(k.clone()));
            }
        }
        self.pending.push(event);
        Ok(true)
    }

    /// Returns the exact human-inspectable JSON payload queued for transmission (`REQ-020-02`).
    pub fn inspect_pending_payload(&self) -> Result<String, ReleaseError> {
        let envelope = serde_json::json!({
            "telemetry_enabled": self.config.enabled,
            "endpoint": self.config.endpoint,
            "event_count": self.pending.len(),
            "events": self.pending,
        });
        serde_json::to_string_pretty(&envelope)
            .map_err(|e| ReleaseError::Serialization(e.to_string()))
    }

    /// Flushes queued events to an explicit transport sink; emits 0 bytes when disabled.
    pub fn flush_to_sink<F>(&mut self, mut sink: F) -> Result<usize, ReleaseError>
    where
        F: FnMut(&str) -> Result<(), String>,
    {
        if !self.config.enabled || self.pending.is_empty() {
            return Ok(0);
        }
        let payload = self.inspect_pending_payload()?;
        sink(&payload).map_err(ReleaseError::Io)?;
        let len = payload.len();
        self.bytes_emitted = self.bytes_emitted.saturating_add(len);
        self.pending.clear();
        Ok(len)
    }
}

/// Checks whether a string contains common credential/API-key/token markers.
#[must_use]
pub fn contains_secret_pattern(text: &str) -> bool {
    const MARKERS: [&str; 9] = [
        "sk-",
        "AIza",
        "ghp_",
        "gho_",
        "xoxb-",
        "Bearer ",
        "-----BEGIN ",
        "api_key=",
        "secret_key=",
    ];
    MARKERS.iter().any(|m| text.contains(m))
}

/// Redacts credentials/secrets from crash dumps prior to writing local files (`Constitution Art. III.4`).
#[must_use]
pub fn redact_crash_secrets(raw: &str) -> (String, usize) {
    let mut redactions = 0usize;
    let mut out_lines = Vec::new();
    for line in raw.lines() {
        let mut tokens: Vec<String> = Vec::new();
        for tok in line.split_whitespace() {
            if contains_secret_pattern(tok) {
                redactions = redactions.saturating_add(1);
                tokens.push("[REDACTED]".to_string());
            } else {
                tokens.push(tok.to_string());
            }
        }
        out_lines.push(tokens.join(" "));
    }
    let mut joined = out_lines.join("\n");
    // Catch space-separated `Bearer <token>` pairs if token appeared in the next word.
    while let Some(idx) = joined.find("Bearer ") {
        let after = &joined[idx + 7..];
        let end = after
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .unwrap_or(after.len());
        let secret_slice = &after[..end];
        if secret_slice == "[REDACTED]" || secret_slice.is_empty() {
            break;
        }
        let mut rebuilt = String::with_capacity(joined.len());
        rebuilt.push_str(&joined[..idx + 7]);
        rebuilt.push_str("[REDACTED]");
        rebuilt.push_str(&after[end..]);
        joined = rebuilt;
        redactions = redactions.saturating_add(1);
    }
    (joined, redactions)
}

/// Local-only crash report persisted on disk until explicitly reviewed and approved by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalCrashReport {
    pub report_id: String,
    pub app_version: String,
    pub os: String,
    pub panic_summary: String,
    pub redacted_backtrace: String,
    pub redacted_secret_count: usize,
    pub user_reviewed_and_approved: bool,
    pub submitted: bool,
}

/// Local-first crash reporter enforcing secret redaction and mandatory user review before sending.
#[derive(Debug, Clone)]
pub struct LocalCrashReporter {
    crash_dir: PathBuf,
}

impl LocalCrashReporter {
    /// Creates a local crash reporter rooted at `crash_dir`.
    #[must_use]
    pub fn new(crash_dir: impl Into<PathBuf>) -> Self {
        Self {
            crash_dir: crash_dir.into(),
        }
    }

    /// Captures and writes a redacted crash dump locally (`user_reviewed_and_approved = false`).
    pub fn capture_local(
        &self,
        report_id: &str,
        app_version: &str,
        os: &str,
        panic_summary: &str,
        raw_backtrace: &str,
    ) -> Result<(LocalCrashReport, PathBuf), ReleaseError> {
        fs::create_dir_all(&self.crash_dir)
            .map_err(|e| ReleaseError::Io(format!("create crash dir: {e}")))?;
        let (clean_summary, c1) = redact_crash_secrets(panic_summary);
        let (clean_bt, c2) = redact_crash_secrets(raw_backtrace);
        let report = LocalCrashReport {
            report_id: report_id.to_string(),
            app_version: app_version.to_string(),
            os: os.to_string(),
            panic_summary: clean_summary,
            redacted_backtrace: clean_bt,
            redacted_secret_count: c1.saturating_add(c2),
            user_reviewed_and_approved: false,
            submitted: false,
        };
        let path = self.crash_dir.join(format!("{report_id}.json"));
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| ReleaseError::Serialization(e.to_string()))?;
        fs::write(&path, json).map_err(|e| ReleaseError::Io(format!("write crash dump: {e}")))?;
        Ok((report, path))
    }

    /// Sends a local crash report ONLY after `user_reviewed_and_approved == true` (`REQ-020-02`).
    pub fn submit_after_review<F>(
        &self,
        report: &mut LocalCrashReport,
        mut sink: F,
    ) -> Result<usize, ReleaseError>
    where
        F: FnMut(&str) -> Result<(), String>,
    {
        if !report.user_reviewed_and_approved {
            return Err(ReleaseError::CrashReviewRequired {
                report_id: report.report_id.clone(),
            });
        }
        let payload = serde_json::to_string_pretty(report)
            .map_err(|e| ReleaseError::Serialization(e.to_string()))?;
        sink(&payload).map_err(ReleaseError::Io)?;
        report.submitted = true;
        let path = self.crash_dir.join(format!("{}.json", report.report_id));
        let updated = serde_json::to_string_pretty(report)
            .map_err(|e| ReleaseError::Serialization(e.to_string()))?;
        fs::write(&path, updated)
            .map_err(|e| ReleaseError::Io(format!("update crash dump: {e}")))?;
        Ok(payload.len())
    }
}
