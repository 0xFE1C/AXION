//! Feature 020 Acceptance Suite (`TST-020-01`..`TST-020-03`):
//! 3-OS Packaging + Ed25519 Signed Manifest + Reproducible CycloneDX 1.5 SBOM + Unsigned Gate
//! (`AC-020-01`), Verified Update + Atomic Rollback + Crash Recovery + Off-by-Default Inspectable
//! Telemetry + Local Redacted Crash Reports (`AC-020-02`), and Tampered Update / Revoked Key /
//! Downgrade / Offline / Disk-Full Refusal with Manual Fallback (`AC-020-03`).

use axion_services::release::{
    ArtifactSignatureState, LocalCrashReporter, PRODUCTION_UPDATE_KEY_ID,
    PRODUCTION_UPDATE_PUBLIC_KEY_HEX, ReleaseArtifactTarget, ReleaseError, SignedManifestUpdater,
    SigningCredentials, TelemetryClient, TelemetryEvent, UNSIGNED_INTERNAL_LABEL,
    UpdateChannelPort, UpdateInstallRequest, UpdateJournalPhase, UpdateJournalRecord,
    UpdateOutcome, UpdatePreconditions, apply_update_with_fallback, build_release_bundle,
    generate_cyclonedx_sbom_from_cargo_lock, generate_ed25519_keypair, sha256_hex,
    sign_release_manifest, verify_release_manifest,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| manifest_dir.clone(), Path::to_path_buf)
}

fn sample_target_payloads(version: &str) -> BTreeMap<ReleaseArtifactTarget, Vec<u8>> {
    let mut map = BTreeMap::new();
    for target in ReleaseArtifactTarget::all_six() {
        map.insert(
            target,
            format!("AXION_SIGNED_BINARY::{version}::{target:?}").into_bytes(),
        );
    }
    map
}

#[test]
fn tst_020_01_packaging_artifacts_ed25519_signing_sbom_and_unsigned_gate()
-> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();

    // 1. Verify all 3-OS packaging descriptors and release workflow exist in repository.
    for target in ReleaseArtifactTarget::all_six() {
        let rel = target.descriptor_rel_path();
        assert!(
            root.join(rel).is_file(),
            "packaging descriptor missing for {target:?}: {rel}"
        );
    }
    let release_yml = fs::read_to_string(root.join(".github/workflows/release.yml"))?;
    assert!(release_yml.contains("UNSIGNED-INTERNAL-ONLY"));
    assert!(release_yml.contains("CycloneDX"));
    assert!(release_yml.contains("WINDOWS_SIGN_CERT_PFX"));
    assert!(release_yml.contains("APPLE_NOTARY_KEY"));

    // 2. Reproducible CycloneDX 1.5 SBOM generated from real workspace Cargo.lock (NFR-020-01..02).
    let lock_path = root.join("Cargo.lock");
    let (sbom_a, json_a) = generate_cyclonedx_sbom_from_cargo_lock(&lock_path, "0.1.0")?;
    let (sbom_b, json_b) = generate_cyclonedx_sbom_from_cargo_lock(&lock_path, "0.1.0")?;
    assert_eq!(sbom_a, sbom_b);
    assert_eq!(sbom_a.bom_format, "CycloneDX");
    assert_eq!(sbom_a.spec_version, "1.5");
    assert!(sbom_a.components.len() >= 100);
    assert_eq!(
        json_a, json_b,
        "SBOM must be byte-identical across reproducible builds"
    );
    assert_eq!(sha256_hex(json_a.as_bytes()), sha256_hex(json_b.as_bytes()));
    assert!(
        sbom_a
            .components
            .iter()
            .any(|c| c.name == "axion-core" && c.purl.starts_with("pkg:cargo/axion-core@"))
    );

    // 3. Full signed 3-OS release bundle with real Ed25519 keypair + Authenticode + Apple notarization.
    let keypair = generate_ed25519_keypair("axion-release-2026-v1")?;
    let creds = SigningCredentials {
        windows_authenticode_thumbprint: Some("AUTH-THUMBPRINT-SHA256-DEMO".to_string()),
        apple_notarization_ticket: Some("APPLE-NOTARY-TICKET-2026".to_string()),
        update_manifest_keypair: Some(keypair.clone()),
    };
    let payloads = sample_target_payloads("0.1.0");
    let signed = build_release_bundle(&root, "0.1.0", "2026-12-02T12:00:00Z", &payloads, &creds)?;

    assert!(!signed.public_release_blocked);
    assert!(signed.block_reason.is_none());
    assert_eq!(signed.manifest.body.artifacts.len(), 6);
    assert_eq!(
        signed.manifest.body.sbom_sha256_hex,
        sha256_hex(signed.sbom_json.as_bytes())
    );
    for art in &signed.manifest.body.artifacts {
        match art.target {
            ReleaseArtifactTarget::WindowsMsi => {
                assert!(matches!(
                    art.signature_state,
                    ArtifactSignatureState::SignedAuthenticode { .. }
                ));
            }
            ReleaseArtifactTarget::MacOsNotarizedDmg => {
                assert!(matches!(
                    art.signature_state,
                    ArtifactSignatureState::SignedAndNotarizedApple { .. }
                ));
            }
            _ => {
                assert!(matches!(
                    art.signature_state,
                    ArtifactSignatureState::SignedEd25519Linux { .. }
                ));
            }
        }
    }

    // Cryptographic Ed25519 signature verification passes against pinned public key.
    let mut pinned = BTreeMap::new();
    pinned.insert(keypair.key_id.clone(), keypair.public_key_bytes);
    verify_release_manifest(&signed.manifest, &pinned, &BTreeSet::new(), "0.1.0")?;

    // 4. REQ-020-01 §8 Fallback: absent signing secrets -> UNSIGNED-INTERNAL-ONLY + public release blocked.
    let unsigned = build_release_bundle(
        &root,
        "0.1.0",
        "2026-12-02T12:00:00Z",
        &payloads,
        &SigningCredentials::default(),
    )?;
    assert!(unsigned.public_release_blocked);
    assert!(
        unsigned
            .block_reason
            .as_deref()
            .unwrap_or("")
            .contains(UNSIGNED_INTERNAL_LABEL)
    );
    assert_eq!(unsigned.manifest.body.artifacts.len(), 6);
    for art in &unsigned.manifest.body.artifacts {
        assert!(art.filename.contains(UNSIGNED_INTERNAL_LABEL));
        assert_eq!(art.build_label, UNSIGNED_INTERNAL_LABEL);
        assert!(matches!(
            art.signature_state,
            ArtifactSignatureState::UnsignedInternalOnly { .. }
        ));
    }

    Ok(())
}

#[test]
fn tst_020_02_verified_update_atomic_rollback_optin_telemetry_and_local_crash_review()
-> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let dir = tempdir()?;
    let install_dir = dir.path().join("install");
    fs::create_dir_all(&install_dir)?;
    let bin_name = "axion-app";
    let v1_bytes = b"AXION_INSTALLED_V0_1_0".to_vec();
    fs::write(install_dir.join(bin_name), &v1_bytes)?;

    let keypair = generate_ed25519_keypair("axion-release-2026-v1")?;
    let creds = SigningCredentials {
        windows_authenticode_thumbprint: Some("AUTH-WIN-OK".to_string()),
        apple_notarization_ticket: Some("APPLE-NOTARY-OK".to_string()),
        update_manifest_keypair: Some(keypair.clone()),
    };
    let updater = SignedManifestUpdater::with_pinned_key(
        keypair.key_id.clone(),
        keypair.public_key_bytes.clone(),
    );
    let ok_pre = UpdatePreconditions {
        online: true,
        available_disk_bytes: 500_000_000,
        required_disk_bytes: 50_000_000,
    };

    // 1. Verified signed update v0.1.0 -> v0.2.0 succeeds atomically.
    let v2_payloads = sample_target_payloads("0.2.0");
    let v2_bundle =
        build_release_bundle(&root, "0.2.0", "2026-12-02T12:10:00Z", &v2_payloads, &creds)?;
    let v2_bin = &v2_payloads[&ReleaseArtifactTarget::LinuxAppImage];
    let outcome_v2 = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.1.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &v2_bundle.manifest,
            payload_bytes: v2_bin,
            preconditions: ok_pre,
        },
        |installed_path| {
            let bytes = fs::read(installed_path).map_err(|e| e.to_string())?;
            if bytes == *v2_bin {
                Ok(())
            } else {
                Err("unexpected binary contents".to_string())
            }
        },
    )?;
    assert_eq!(
        outcome_v2,
        UpdateOutcome::Installed {
            from_version: "0.1.0".to_string(),
            to_version: "0.2.0".to_string(),
            active_sha256: sha256_hex(v2_bin),
        }
    );
    assert_eq!(fs::read(install_dir.join(bin_name))?, *v2_bin);

    // 2. Failed post-install health check on v0.3.0 rolls back atomically to v0.2.0 (NFR-020-04).
    let v3_payloads = sample_target_payloads("0.3.0");
    let v3_bundle =
        build_release_bundle(&root, "0.3.0", "2026-12-02T12:20:00Z", &v3_payloads, &creds)?;
    let v3_bin = &v3_payloads[&ReleaseArtifactTarget::LinuxAppImage];
    let outcome_v3 = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &v3_bundle.manifest,
            payload_bytes: v3_bin,
            preconditions: ok_pre,
        },
        |_installed_path| Err("post-install smoke health check crashed with exit 139".to_string()),
    )?;
    match outcome_v3 {
        UpdateOutcome::RolledBack {
            restored_version,
            failed_version,
            active_sha256,
            ..
        } => {
            assert_eq!(restored_version, "0.2.0");
            assert_eq!(failed_version, "0.3.0");
            assert_eq!(active_sha256, sha256_hex(v2_bin));
        }
        other => panic!("expected automatic rollback, got {other:?}"),
    }
    assert_eq!(
        fs::read(install_dir.join(bin_name))?,
        *v2_bin,
        "active binary must be byte-identical to v0.2.0 after rollback"
    );

    // 3. Simulated crash mid-update (§7) recovers previous binary on restart.
    fs::write(install_dir.join("axion-app.bak"), v2_bin)?;
    fs::write(install_dir.join(bin_name), b"PARTIAL_CRASHED_V0_3_0")?;
    let crashed_journal = UpdateJournalRecord {
        from_version: "0.2.0".to_string(),
        to_version: "0.3.0".to_string(),
        binary_name: bin_name.to_string(),
        backup_filename: "axion-app.bak".to_string(),
        phase: UpdateJournalPhase::Swapped,
        last_error: None,
    };
    fs::write(
        install_dir.join("update-journal.json"),
        serde_json::to_string_pretty(&crashed_journal)?,
    )?;
    let recovered = SignedManifestUpdater::recover_interrupted_update(&install_dir)?
        .ok_or("expected journal record")?;
    assert_eq!(recovered.phase, UpdateJournalPhase::RolledBack);
    assert_eq!(fs::read(install_dir.join(bin_name))?, *v2_bin);

    // 4. Telemetry is OFF by default (0 bytes sent) and inspectable JSON when opted in (NFR-020-03).
    let mut telemetry = TelemetryClient::default();
    assert!(!telemetry.is_enabled());
    let mut props = BTreeMap::new();
    props.insert("milestone".to_string(), "m11".to_string());
    let queued_while_off = telemetry.record_event(TelemetryEvent {
        event_name: "app_started".to_string(),
        app_version: "0.2.0".to_string(),
        os: "linux".to_string(),
        properties: props.clone(),
    })?;
    assert!(!queued_while_off);
    let mut sink_calls = 0usize;
    let bytes_off = telemetry.flush_to_sink(|_| {
        sink_calls += 1;
        Ok(())
    })?;
    assert_eq!(bytes_off, 0);
    assert_eq!(sink_calls, 0);
    assert_eq!(telemetry.bytes_emitted(), 0);

    // Opt in -> secret rejected, clean payload inspectable before send.
    telemetry.set_opt_in(true);
    let mut bad_props = BTreeMap::new();
    bad_props.insert("token".to_string(), "sk-live-secret-99999".to_string());
    let secret_err = telemetry.record_event(TelemetryEvent {
        event_name: "leaky_event".to_string(),
        app_version: "0.2.0".to_string(),
        os: "linux".to_string(),
        properties: bad_props,
    });
    assert!(matches!(
        secret_err,
        Err(ReleaseError::SecretDetectedInTelemetry(_))
    ));

    assert!(telemetry.record_event(TelemetryEvent {
        event_name: "update_verified".to_string(),
        app_version: "0.2.0".to_string(),
        os: "linux".to_string(),
        properties: props,
    })?);
    let inspected = telemetry.inspect_pending_payload()?;
    assert!(inspected.contains("\"telemetry_enabled\": true"));
    assert!(inspected.contains("update_verified"));
    let mut captured_payload = String::new();
    let sent = telemetry.flush_to_sink(|p| {
        captured_payload = p.to_string();
        Ok(())
    })?;
    assert!(sent > 0);
    assert_eq!(captured_payload, inspected);

    // 5. Crash reports redact secrets and remain strictly local until reviewed & approved.
    let reporter = LocalCrashReporter::new(dir.path().join("crashes"));
    let (mut crash, crash_path) = reporter.capture_local(
        "crash-2026-001",
        "0.2.0",
        "linux",
        "panic while calling provider with sk-super-secret-abc123",
        "frame 0: auth=Bearer my_jwt_secret_xyz\nframe 1: key=AIzaSySecretKey999",
    )?;
    assert!(crash_path.is_file());
    assert!(!crash.user_reviewed_and_approved);
    assert!(!crash.submitted);
    assert!(crash.redacted_secret_count >= 3);
    let on_disk = fs::read_to_string(&crash_path)?;
    assert!(!on_disk.contains("sk-super-secret-abc123"));
    assert!(!on_disk.contains("my_jwt_secret_xyz"));
    assert!(!on_disk.contains("AIzaSySecretKey999"));
    assert!(on_disk.contains("[REDACTED]"));

    let blocked_send = reporter.submit_after_review(&mut crash, |_| Ok(()));
    assert!(matches!(
        blocked_send,
        Err(ReleaseError::CrashReviewRequired { .. })
    ));
    assert!(!crash.submitted);

    crash.user_reviewed_and_approved = true;
    let mut sent_crash = String::new();
    let crash_bytes = reporter.submit_after_review(&mut crash, |p| {
        sent_crash = p.to_string();
        Ok(())
    })?;
    assert!(crash_bytes > 0);
    assert!(crash.submitted);
    assert!(!sent_crash.contains("sk-super-secret-abc123"));

    Ok(())
}

#[test]
fn tst_020_03_tampered_update_and_revoked_key_refused_preserving_current_version()
-> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let dir = tempdir()?;
    let install_dir = dir.path().join("install");
    fs::create_dir_all(&install_dir)?;
    let bin_name = "axion-app";
    let current_bytes = b"AXION_CURRENT_GOOD_V0_2_0".to_vec();
    fs::write(install_dir.join(bin_name), &current_bytes)?;

    let keypair = generate_ed25519_keypair("axion-release-2026-v1")?;
    let creds = SigningCredentials {
        windows_authenticode_thumbprint: Some("AUTH-WIN-OK".to_string()),
        apple_notarization_ticket: Some("APPLE-NOTARY-OK".to_string()),
        update_manifest_keypair: Some(keypair.clone()),
    };
    let mut updater = SignedManifestUpdater::with_pinned_key(
        keypair.key_id.clone(),
        keypair.public_key_bytes.clone(),
    );
    let ok_pre = UpdatePreconditions {
        online: true,
        available_disk_bytes: 500_000_000,
        required_disk_bytes: 50_000_000,
    };

    let payloads = sample_target_payloads("0.3.0");
    let bundle = build_release_bundle(&root, "0.3.0", "2026-12-02T12:30:00Z", &payloads, &creds)?;
    let good_bin = &payloads[&ReleaseArtifactTarget::LinuxAppImage];

    // 1. Tampered payload binary (1 byte flipped) -> refused + current version preserved + manual fallback.
    let mut tampered_bin = good_bin.clone();
    tampered_bin[0] ^= 0xFF;
    let (primary, fallback) = apply_update_with_fallback(
        &updater,
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &bundle.manifest,
            payload_bytes: &tampered_bin,
            preconditions: ok_pre,
        },
        |_| Ok(()),
    );
    assert!(matches!(primary, Err(ReleaseError::DigestMismatch { .. })));
    assert_eq!(
        fs::read(install_dir.join(bin_name))?,
        current_bytes,
        "current version must remain untouched after tampered update refusal"
    );
    match fallback {
        UpdateOutcome::ManualFallbackRequired {
            current_version,
            manual_download_url,
            expected_sha256,
            ..
        } => {
            assert_eq!(current_version, "0.2.0");
            assert!(manual_download_url.starts_with("https://github.com/0xFE1C/AXION/releases/"));
            assert!(expected_sha256.is_some());
        }
        other => panic!("expected ManualFallbackRequired, got {other:?}"),
    }

    // 2. Tampered Ed25519 signature -> refused, current version preserved.
    let mut bad_sig_manifest = bundle.manifest.clone();
    let replacement = if bad_sig_manifest.ed25519_signature_hex.starts_with('0') {
        "1"
    } else {
        "0"
    };
    bad_sig_manifest
        .ed25519_signature_hex
        .replace_range(0..1, replacement);
    let sig_err = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &bad_sig_manifest,
            payload_bytes: good_bin,
            preconditions: ok_pre,
        },
        |_| Ok(()),
    );
    assert!(matches!(sig_err, Err(ReleaseError::SignatureInvalid(_))));
    assert_eq!(fs::read(install_dir.join(bin_name))?, current_bytes);

    // 3. Version downgrade (signed v0.1.0 offered while on v0.2.0) -> refused.
    let mut downgrade_body = bundle.manifest.body.clone();
    downgrade_body.app_version = "0.1.0".to_string();
    let downgrade_manifest = sign_release_manifest(&downgrade_body, &keypair)?;
    let dg_err = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &downgrade_manifest,
            payload_bytes: good_bin,
            preconditions: ok_pre,
        },
        |_| Ok(()),
    );
    assert!(matches!(dg_err, Err(ReleaseError::DowngradeRefused { .. })));
    assert_eq!(fs::read(install_dir.join(bin_name))?, current_bytes);

    // 4. Offline & Disk-full edge cases (§7) -> refused cleanly without mutating install.
    let offline_err = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &bundle.manifest,
            payload_bytes: good_bin,
            preconditions: UpdatePreconditions {
                online: false,
                available_disk_bytes: 500_000_000,
                required_disk_bytes: 50_000_000,
            },
        },
        |_| Ok(()),
    );
    assert!(matches!(offline_err, Err(ReleaseError::Offline { .. })));

    let disk_err = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &bundle.manifest,
            payload_bytes: good_bin,
            preconditions: UpdatePreconditions {
                online: true,
                available_disk_bytes: 1_000,
                required_disk_bytes: 50_000_000,
            },
        },
        |_| Ok(()),
    );
    assert!(matches!(
        disk_err,
        Err(ReleaseError::InsufficientDiskSpace { .. })
    ));

    // 5. Revoked signing key (§7) -> refused cleanly, current version preserved.
    updater.revoked_key_ids.insert(keypair.key_id);
    let rev_err = updater.apply_update(
        &UpdateInstallRequest {
            install_dir: &install_dir,
            binary_name: bin_name,
            current_version: "0.2.0",
            target: ReleaseArtifactTarget::LinuxAppImage,
            manifest: &bundle.manifest,
            payload_bytes: good_bin,
            preconditions: ok_pre,
        },
        |_| Ok(()),
    );
    assert!(matches!(
        rev_err,
        Err(ReleaseError::SigningKeyRevoked { .. })
    ));
    assert_eq!(fs::read(install_dir.join(bin_name))?, current_bytes);

    Ok(())
}

fn decode_pem_spki_last_32(pem: &str) -> Vec<u8> {
    let b64: String = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .map(str::trim)
        .collect();
    let mut table = [255u8; 256];
    for (idx, ch) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[usize::from(*ch)] = idx as u8;
    }
    let mut out = Vec::with_capacity((b64.len() / 4) * 3);
    let bytes = b64.as_bytes();
    for chunk in bytes.as_chunks::<4>().0 {
        let a = u32::from(table[usize::from(chunk[0])]);
        let b = u32::from(table[usize::from(chunk[1])]);
        let c = if chunk[2] == b'=' {
            0
        } else {
            u32::from(table[usize::from(chunk[2])])
        };
        let d = if chunk[3] == b'=' {
            0
        } else {
            u32::from(table[usize::from(chunk[3])])
        };
        let word = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((word >> 16) & 0xff) as u8);
        if chunk[2] != b'=' {
            out.push(((word >> 8) & 0xff) as u8);
        }
        if chunk[3] != b'=' {
            out.push((word & 0xff) as u8);
        }
    }
    out[out.len() - 32..].to_vec()
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn tst_020_04_production_pinned_ed25519_key_matches_packaging_pem_and_rejects_untrusted()
-> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let keys_dir = root.join("packaging/keys");
    let pub_pem = fs::read_to_string(keys_dir.join("axion-release-2026-v1.pub.pem"))?;

    // Ensure no private key material exists anywhere inside packaging/.
    fn assert_no_private_keys_under(dir: &Path) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                assert_no_private_keys_under(&path)?;
            } else if let Ok(text) = fs::read_to_string(&path) {
                assert!(
                    !text.contains("BEGIN PRIVATE KEY")
                        && !text.contains("BEGIN ENCRYPTED PRIVATE KEY"),
                    "private key header forbidden in repository file: {}",
                    path.display()
                );
            }
        }
        Ok(())
    }
    assert_no_private_keys_under(&root.join("packaging"))?;

    let updater = SignedManifestUpdater::production_default()?;
    let pinned_bytes = updater
        .pinned_public_keys
        .get(PRODUCTION_UPDATE_KEY_ID)
        .ok_or("missing pinned production key")?;
    assert_eq!(pinned_bytes.len(), 32);
    assert_eq!(hex_lower(pinned_bytes), PRODUCTION_UPDATE_PUBLIC_KEY_HEX);

    let pem_raw_32 = decode_pem_spki_last_32(&pub_pem);
    assert_eq!(pem_raw_32, *pinned_bytes);

    // An unrelated ephemeral key claiming PRODUCTION_UPDATE_KEY_ID must be rejected.
    let rogue_key = generate_ed25519_keypair(PRODUCTION_UPDATE_KEY_ID)?;
    let rogue_creds = SigningCredentials {
        windows_authenticode_thumbprint: Some("AUTH".to_string()),
        apple_notarization_ticket: Some("NOTARY".to_string()),
        update_manifest_keypair: Some(rogue_key),
    };
    let payloads = sample_target_payloads("0.2.0");
    let rogue_bundle = build_release_bundle(
        &root,
        "0.2.0",
        "2026-12-03T00:00:00Z",
        &payloads,
        &rogue_creds,
    )?;
    let err = verify_release_manifest(
        &rogue_bundle.manifest,
        &updater.pinned_public_keys,
        &updater.revoked_key_ids,
        "0.1.0",
    );
    assert!(matches!(err, Err(ReleaseError::SignatureInvalid(_))));
    Ok(())
}
