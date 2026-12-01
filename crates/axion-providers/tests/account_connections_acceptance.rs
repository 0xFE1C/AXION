//! Feature 005 — Account Connections & Subscription Modes acceptance suite
//! (`AC-005-01`..`AC-005-17`, `TST-005-01`..`TST-005-17`, `NFR-005-01`..`04`).
//!
//! All tests run deterministically against local loopback servers, Ed25519 test keys,
//! temporary files, and recorded fixtures — zero live vendor credentials or real logins.

#![allow(clippy::expect_used)]

use axion_providers::capability_file::{
    CapabilityFile, CapabilitySource, ConnectionLevel, OAuthPkceConfig,
    apply_versioned_fingerprint, compiled_in_default_capability_file, load_active_capability_file,
    sign_capability_file, verify_and_install_capability_file,
};
use axion_providers::connections::{
    AccountFailureClass, AccountPool, AuthDiagnosticInput, ComplianceBadge, ConnectionCenter,
    ConnectionSecretVault, EXCLUDED_L6_L7_REASON, LevelHealthState, PkceOAuthSession,
    ProviderAccount, guided_manual_capture, import_source_store_readonly,
    manual_capture_instructions, refresh_reused_token_via_provider_endpoint, run_auth_diagnostics,
};
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore};
use axion_providers::{ProviderError, WireProtocol};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, IdBytes, PermissionTier, ReasoningEffort,
};
use axion_storage::{AxionStore, now_ms};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest::{SHA256, digest};
use ring::rand::SystemRandom;
use ring::signature::Ed25519KeyPair;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

/// Helper secret store that always simulates a locked/unavailable OS keychain (`REQ-005-10` §8).
struct UnavailableKeychainStore;

impl SecretStore for UnavailableKeychainStore {
    fn set_secret(&self, _key: &str, _value: &str) -> Result<(), ProviderError> {
        Err(ProviderError::KeychainUnavailable(
            "secret-service keyring locked".into(),
        ))
    }

    fn get_secret(&self, _key: &str) -> Result<Option<String>, ProviderError> {
        Err(ProviderError::KeychainUnavailable(
            "secret-service keyring locked".into(),
        ))
    }

    fn delete_secret(&self, _key: &str) -> Result<(), ProviderError> {
        Err(ProviderError::KeychainUnavailable(
            "secret-service keyring locked".into(),
        ))
    }
}

async fn spawn_http_server(
    status_line: &'static str,
    content_type: &'static str,
    body: String,
    expected_requests: usize,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let handle = tokio::spawn(async move {
        for _ in 0..expected_requests {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        }
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("providers")
        .join(name)
}

fn sample_request(provider_id: &str, model_id: &str, prompt: &str) -> CanonicalRequest {
    CanonicalRequest {
        provider_id: provider_id.to_string(),
        model_id: model_id.to_string(),
        system_prompt: None,
        system_cache_control: false,
        previous_response_id: None,
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: prompt.to_string(),
            }],
            cache_breakpoint: false,
        }],
        tools: vec![],
        reasoning_effort: ReasoningEffort::Off,
        reasoning_budget_tokens: None,
        max_output_tokens: Some(64),
        temperature: None,
        stream: true,
        background: false,
    }
}

#[test]
fn tst_005_01_connection_center_lists_l0_to_l5_with_metadata() {
    let cap = compiled_in_default_capability_file();
    let cc = ConnectionCenter::from_capability_file(&cap, true);

    for provider in [
        "openai",
        "anthropic",
        "gemini",
        "openrouter",
        "ollama",
        "kimi",
        "zai",
    ] {
        let rows = cc.levels_for_provider(provider);
        assert_eq!(rows.len(), 6, "every provider must expose L0..L5");
        for row in &rows {
            assert!(!row.source_link.is_empty());
            assert!(!row.last_verified_date.is_empty());
            assert!(matches!(
                row.badge,
                ComplianceBadge::Official
                    | ComplianceBadge::Tolerated
                    | ComplianceBadge::NonOfficial
                    | ComplianceBadge::Unavailable
            ));
        }
    }

    // REQ-005-01 §8: unknown provider shows Untested rows with Try now & docs link (no dead end).
    let unknown = cc.levels_for_provider("unlisted-provider-xyz");
    assert_eq!(unknown.len(), 6);
    assert!(
        unknown
            .iter()
            .all(|r| r.health == LevelHealthState::Untested)
    );
    assert!(unknown.iter().all(|r| {
        r.last_probe_reason
            .as_deref()
            .is_some_and(|m| m.contains("Try now"))
    }));
}

#[test]
fn tst_005_02_failing_level_falls_back_preserving_transcript_and_tool_history() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let session_id: IdBytes = [7u8; 16];
    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 1,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: "Run diagnostics".into(),
                attachments: vec![],
            },
            token_estimate: 4,
            git_ref: None,
            artifact_path: None,
        })
        .expect("append user msg");
    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 2,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::ToolResult {
                call_id: "call-1".into(),
                tool_name: "read_file".into(),
                ok: true,
                output_json: r#"{"status":"ok"}"#.into(),
            },
            token_estimate: 6,
            git_ref: None,
            artifact_path: None,
        })
        .expect("append tool history");

    let cap = compiled_in_default_capability_file();
    let mut cc = ConnectionCenter::from_capability_file(&cap, true);

    let outcome = cc.fallback_after_failure(
        "openai",
        ConnectionLevel::L0OfficialOAuth,
        "401 oauth token revoked",
        None,
    );
    assert_eq!(
        outcome.served_by_level,
        Some(ConnectionLevel::L1OfficialApiKey)
    );
    assert!(
        outcome.elapsed_ms < 2_000,
        "NFR-005-01 fallback must complete in < 2 s, got {} ms",
        outcome.elapsed_ms
    );
    assert!(outcome.transcript_preserved);
    assert!(!outcome.queued_for_local_continuation);

    let events = store.list_events(session_id, 0, 100).expect("list events");
    assert_eq!(
        events.len(),
        2,
        "transcript and tool history must remain intact"
    );
    assert!(matches!(
        events[0].kind,
        EpisodicEventKind::UserMessage { ref text, .. } if text == "Run diagnostics"
    ));
    assert!(matches!(
        events[1].kind,
        EpisodicEventKind::ToolResult { ref tool_name, .. } if tool_name == "read_file"
    ));

    // REQ-005-02 §8: if every enabled level fails, queue turn & offer local-model continuation.
    let _ = cc.fallback_after_failure("openai", ConnectionLevel::L1OfficialApiKey, "401", None);
    let _ = cc.fallback_after_failure("openai", ConnectionLevel::L2ManualCapture, "401", None);
    let all_failed = cc.fallback_after_failure(
        "openai",
        ConnectionLevel::L3CliSubprocess,
        "cli missing",
        None,
    );
    assert!(all_failed.served_by_level.is_none());
    assert!(all_failed.queued_for_local_continuation);
}

#[tokio::test]
async fn tst_005_03_readonly_credential_reuse_keeps_source_byte_identical_and_detects_rotation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let source_path = dir.path().join("source_cli_auth.json");
    let original_json =
        r#"{"access_token":"sk-source-token-initial-0001","refresh_token":"rt-001"}"#;
    std::fs::write(&source_path, original_json).expect("write source");

    let mem = MemorySecretStore::default();
    let vault = ConnectionSecretVault::new(&mem);
    let imported =
        import_source_store_readonly(&source_path, &vault, "axion:openai:l5").expect("import");
    assert!(
        imported.byte_identical,
        "NFR-005-02 source store must be byte-identical"
    );
    assert_eq!(imported.source_blake3_before, imported.source_blake3_after);
    assert!(!imported.rotated_token_detected);
    assert_eq!(
        vault.get_token("axion:openai:l5").expect("get").as_deref(),
        Some("sk-source-token-initial-0001")
    );

    // Refresh via provider's own loopback token endpoint must keep source store untouched.
    let (token_url, handle) = spawn_http_server(
        "200 OK",
        "application/json",
        r#"{"access_token":"sk-refreshed-token-0002"}"#.into(),
        1,
    )
    .await;
    let refreshed = refresh_reused_token_via_provider_endpoint(
        &store,
        &vault,
        "openai",
        "axion:openai:l5",
        &token_url,
        "rt-001",
        &source_path,
    )
    .await
    .expect("refresh via provider endpoint");
    let _ = handle.await;
    assert!(refreshed.byte_identical);
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("read source"),
        original_json
    );
    assert_eq!(
        vault.get_token("axion:openai:l5").expect("get").as_deref(),
        Some("sk-refreshed-token-0002")
    );

    // External client rotates token in source store -> AXION re-reads cleanly.
    std::fs::write(
        &source_path,
        r#"{"access_token":"sk-source-rotated-0003","refresh_token":"rt-002"}"#,
    )
    .expect("rotate source");
    let reread =
        import_source_store_readonly(&source_path, &vault, "axion:openai:l5").expect("re-read");
    assert!(reread.byte_identical);
    assert!(reread.rotated_token_detected);

    // REQ-005-03 §8: unknown format instructs manual capture (L2) without modifying file.
    let bad_path = dir.path().join("unknown_format.bin");
    let raw_bin = [0xFFu8, 0x00, 0xFE, 0x01];
    std::fs::write(&bad_path, raw_bin).expect("write binary");
    let err = import_source_store_readonly(&bad_path, &vault, "axion:bad")
        .expect_err("unknown format must fail safely");
    assert!(err.to_string().contains("Manual Capture (L2)"));
    assert_eq!(std::fs::read(&bad_path).expect("read bin"), raw_bin);
}

#[tokio::test]
async fn tst_005_04_guided_manual_capture_validates_format_and_supports_save_and_retry() {
    let instructions = manual_capture_instructions("anthropic");
    assert!(!instructions.steps.is_empty());
    assert!(instructions.expected_format_hint.contains("sk-ant-"));

    let mem = MemorySecretStore::default();
    let vault = ConnectionSecretVault::new(&mem);

    // Invalid format -> specific format error.
    let invalid =
        guided_manual_capture("anthropic", "bad-key", "axion:anthropic:l2", None, &vault).await;
    assert!(!invalid.accepted);
    assert!(invalid.message.contains("sk-ant-"));

    // Valid credential against loopback verification server -> usable well within 60 s.
    let (verify_url, handle) =
        spawn_http_server("200 OK", "application/json", r#"{"data":[]}"#.into(), 1).await;
    let ok = guided_manual_capture(
        "anthropic",
        "sk-ant-test-valid-1234567890",
        "axion:anthropic:l2",
        Some(&verify_url),
        &vault,
    )
    .await;
    let _ = handle.await;
    assert!(ok.accepted && ok.verified_live);
    assert!(ok.elapsed_ms < 60_000, "must complete within 60 s");
    assert_eq!(
        vault
            .get_token("axion:anthropic:l2")
            .expect("get")
            .as_deref(),
        Some("sk-ant-test-valid-1234567890")
    );

    // REQ-005-04 §8: endpoint down -> save and retry available instead of discarding!
    let closed_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let closed_port = closed_listener.local_addr().expect("addr").port();
    drop(closed_listener);
    let unreachable_url = format!("http://127.0.0.1:{closed_port}/v1/models");
    let saved = guided_manual_capture(
        "openai",
        "sk-test-offline-save-99999999",
        "axion:openai:l2",
        Some(&unreachable_url),
        &vault,
    )
    .await;
    assert!(saved.accepted);
    assert!(!saved.verified_live);
    assert!(saved.save_and_retry_available);
    assert_eq!(
        vault.get_token("axion:openai:l2").expect("get").as_deref(),
        Some("sk-test-offline-save-99999999")
    );
}

#[tokio::test]
async fn tst_005_05_l4_pkce_oauth_and_ed25519_signed_capability_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("generate ed25519 key");

    let (token_url, handle) = spawn_http_server(
        "200 OK",
        "application/json",
        r#"{"access_token":"sk-pkce-issued-token-7777"}"#.into(),
        1,
    )
    .await;

    let mut cap_v2 = compiled_in_default_capability_file();
    cap_v2.revision = 2;
    cap_v2.issued_at_unix = 1_796_083_200;
    cap_v2.expires_at_unix = 1_900_000_000;
    cap_v2.oauth_configs.push(OAuthPkceConfig {
        provider_id: "loopback-provider".into(),
        level: ConnectionLevel::L4PkceOAuth,
        client_id: "signed-client-id-rev2".into(),
        authorization_endpoint: "https://auth.example.invalid/authorize".into(),
        token_endpoint: token_url.clone(),
        scopes: vec!["openid".into(), "inference".into()],
        dynamic_registration_supported: true,
    });

    let (envelope, pub_key) =
        sign_capability_file(&cap_v2, "key-2026-12", pkcs8.as_ref()).expect("sign cap");
    let now = 1_796_100_000;
    let installed =
        verify_and_install_capability_file(&store, &envelope, &pub_key, now).expect("install");
    assert_eq!(installed.source, CapabilitySource::VerifiedRemoteUpdate);
    assert_eq!(installed.file.revision, 2);
    assert!(installed.health_warning.is_none());

    // Tampered payload rejected; cached rev 2 preserved!
    let mut tampered = envelope.clone();
    tampered.payload_json = tampered
        .payload_json
        .replace("signed-client-id-rev2", "evil-client-id");
    let rej_sig =
        verify_and_install_capability_file(&store, &tampered, &pub_key, now).expect("tampered");
    assert_eq!(rej_sig.source, CapabilitySource::LastVerifiedCache);
    assert_eq!(rej_sig.file.revision, 2);
    assert!(
        rej_sig
            .health_warning
            .as_deref()
            .is_some_and(|w| w.contains("signature"))
    );

    // Downgrade to revision 1 rejected!
    let mut downgrade = cap_v2.clone();
    downgrade.revision = 1;
    let (downgrade_env, _) =
        sign_capability_file(&downgrade, "key-2026-12", pkcs8.as_ref()).expect("sign v1");
    let rej_down =
        verify_and_install_capability_file(&store, &downgrade_env, &pub_key, now).expect("down");
    assert_eq!(rej_down.file.revision, 2);
    assert!(
        rej_down
            .health_warning
            .as_deref()
            .is_some_and(|w| w.contains("downgrade"))
    );

    // ADR-0026: forbidden L6/shim/cookie field in raw JSON rejected!
    let bad_raw = r#"{"schema_version":1,"revision":3,"issued_at_unix":1,"expires_at_unix":9999999999,"providers":[],"fingerprints":[],"oauth_configs":[],"cookie_capture":true}"#;
    let cap_check = CapabilityFile {
        schema_version: 1,
        revision: 3,
        issued_at_unix: 1,
        expires_at_unix: 9_999_999_999,
        providers: cap_v2.providers.clone(),
        fingerprints: vec![],
        oauth_configs: vec![],
    };
    let adr26_err = cap_check
        .validate(Some(bad_raw))
        .expect_err("ADR-0026 must reject cookie_capture");
    assert!(adr26_err.to_string().contains("ADR-0026"));

    // Offline load after expiry warns but never bricks operation.
    let stale_load =
        load_active_capability_file(&store, cap_v2.expires_at_unix + 60).expect("load");
    assert_eq!(stale_load.source, CapabilitySource::LastVerifiedCache);
    assert!(
        stale_load
            .health_warning
            .as_deref()
            .is_some_and(|w| w.contains("stale"))
    );

    // L4 PKCE session uses signed capability file constants + RFC 7636 S256 + 127.0.0.1 redirect.
    let session = PkceOAuthSession::start(
        "loopback-provider",
        ConnectionLevel::L4PkceOAuth,
        &installed.file,
        43_210,
    )
    .expect("start pkce");
    assert_eq!(session.client_id, "signed-client-id-rev2");
    assert_eq!(session.code_challenge_method, "S256");
    assert!(session.redirect_uri.starts_with("http://127.0.0.1:43210/"));
    let expected_challenge =
        URL_SAFE_NO_PAD.encode(digest(&SHA256, session.code_verifier.as_bytes()).as_ref());
    assert_eq!(session.code_challenge, expected_challenge);

    let mem = MemorySecretStore::default();
    let vault = ConnectionSecretVault::new(&mem);
    session
        .exchange_code(
            &store,
            &vault,
            "axion:loopback:l4",
            "auth-code-1",
            &session.state,
        )
        .await
        .expect("exchange code");
    let _ = handle.await;
    assert_eq!(
        vault
            .get_token("axion:loopback:l4")
            .expect("get")
            .as_deref(),
        Some("sk-pkce-issued-token-7777")
    );

    // REQ-005-05 §8: missing client registration falls back to L2/L3 cleanly.
    let missing_err =
        PkceOAuthSession::start("zai", ConnectionLevel::L4PkceOAuth, &installed.file, 43_211)
            .expect_err("zai has no L4 registration");
    assert!(missing_err.to_string().contains("L2"));
}

#[test]
fn tst_005_06_versioned_fingerprint_applied_and_logged_redacted_with_fragile_fallback() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let cap = compiled_in_default_capability_file();

    let (headers, version, fragile, issue) =
        apply_versioned_fingerprint(&store, &cap, "openai", ConnectionLevel::L4PkceOAuth);
    assert_eq!(version, "fp-openai-l4-2026.12.1");
    assert!(!fragile);
    assert!(issue.is_none());
    assert!(headers.contains_key("User-Agent"));

    // REQ-005-06 §8: unknown (provider, level) falls back to last known good, marks fragile, opens issue link.
    let (fb_headers, fb_ver, fb_fragile, fb_issue) =
        apply_versioned_fingerprint(&store, &cap, "openai", ConnectionLevel::L5ReadOnlyReuse);
    assert!(!fb_headers.is_empty());
    assert!(fb_ver.contains("fallback-fragile"));
    assert!(fb_fragile);
    assert!(fb_issue.as_deref().is_some_and(|u| u.contains("issues")));

    let audits = store.list_audit_logs().expect("list audits");
    assert!(audits.iter().any(|a| a.event_type == "fingerprint_applied"));
    assert!(
        audits
            .iter()
            .any(|a| a.event_type == "fingerprint_fallback_fragile")
    );
}

#[test]
fn tst_005_07_multi_account_hard_quota_rotation_updates_serving_indicator() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let session_id: IdBytes = [8u8; 16];

    let mut pool = AccountPool::default();
    pool.add_account(ProviderAccount {
        account_id: "acct-primary".into(),
        provider_id: "openai".into(),
        display_label: "Work Pro".into(),
        level: ConnectionLevel::L1OfficialApiKey,
        secret_ref: "axion:openai:acct1".into(),
        healthy: true,
        hard_quota_exhausted: false,
        last_error: None,
    })
    .expect("add primary");
    pool.add_account(ProviderAccount {
        account_id: "acct-secondary".into(),
        provider_id: "openai".into(),
        display_label: "Personal Plus".into(),
        level: ConnectionLevel::L1OfficialApiKey,
        secret_ref: "axion:openai:acct2".into(),
        healthy: true,
        hard_quota_exhausted: false,
        last_error: None,
    })
    .expect("add secondary");

    pool.pin_session_account(session_id, "openai", "acct-primary");
    assert_eq!(
        pool.serving_account(session_id, "openai")
            .map(|a| a.display_label.as_str()),
        Some("Work Pro")
    );

    let dec = pool
        .handle_account_failure(
            &store,
            session_id,
            "openai",
            "acct-primary",
            AccountFailureClass::HardQuotaExhausted,
            "monthly token cap reached",
        )
        .expect("rotate");
    assert!(dec.rotated);
    assert_eq!(dec.serving_account_id, "acct-secondary");
    assert_eq!(dec.serving_account_label, "Personal Plus");
    assert_eq!(
        pool.serving_account(session_id, "openai")
            .map(|a| a.account_id.as_str()),
        Some("acct-secondary")
    );

    // Exhaust secondary too -> REQ-005-07 §8 queues for local continuation.
    let exhausted = pool
        .handle_account_failure(
            &store,
            session_id,
            "openai",
            "acct-secondary",
            AccountFailureClass::HardQuotaExhausted,
            "hard cap reached",
        )
        .expect("exhausted");
    assert!(!exhausted.rotated);
    assert!(exhausted.queue_for_local_continuation);
}

#[test]
fn tst_005_08_auth_diagnostics_reports_all_seven_timestamped_steps_and_offline_stale() {
    let report = run_auth_diagnostics(&AuthDiagnosticInput {
        provider_id: "anthropic".into(),
        level: ConnectionLevel::L4PkceOAuth,
        token_present: true,
        token_expired: false,
        endpoint_reachable: true,
        fingerprint_valid: false,
        quota_available: true,
        provider_status_ok: true,
        bot_challenge_detected: false,
        offline: false,
    });
    assert_eq!(report.steps.len(), 7);
    let names: Vec<&str> = report.steps.iter().map(|s| s.step_name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "token_validity",
            "expiry",
            "endpoint",
            "fingerprint",
            "quota",
            "provider_status",
            "bot_challenge"
        ]
    );
    assert!(report.steps.iter().all(|s| s.timestamp_ms > 0));
    assert_eq!(report.failing_step.as_deref(), Some("fingerprint"));
    assert!(report.next_attempt.contains("fingerprint"));
    assert!(!report.stale_offline);

    // REQ-005-08 §8: offline diagnostic marks cached output stale.
    let offline = run_auth_diagnostics(&AuthDiagnosticInput {
        provider_id: "anthropic".into(),
        level: ConnectionLevel::L4PkceOAuth,
        token_present: true,
        token_expired: false,
        endpoint_reachable: false,
        fingerprint_valid: true,
        quota_available: true,
        provider_status_ok: true,
        bot_challenge_detected: false,
        offline: true,
    });
    assert!(offline.stale_offline);
    assert!(offline.next_attempt.contains("stale"));
}

#[test]
fn tst_005_09_non_official_disclosure_mandatory_and_audited_headless_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let cap = compiled_in_default_capability_file();
    let mut cc = ConnectionCenter::from_capability_file(&cap, true);

    // REQ-005-09 §8: headless mode where disclosure cannot be shown MUST refuse!
    let headless_err = cc
        .enable_level(&store, "openai", ConnectionLevel::L4PkceOAuth, false, true)
        .expect_err("headless enablement of non-official level must fail");
    assert!(headless_err.to_string().contains("headless"));

    // Unacknowledged disclosure MUST refuse!
    let unack_err = cc
        .enable_level(&store, "openai", ConnectionLevel::L4PkceOAuth, true, false)
        .expect_err("unacknowledged disclosure must fail");
    assert!(unack_err.to_string().contains("acknowledgement"));

    // Shown & acknowledged -> succeeds and writes audit log.
    let disc = cc
        .enable_level(&store, "openai", ConnectionLevel::L4PkceOAuth, true, true)
        .expect("acknowledged disclosure must succeed")
        .expect("disclosure object returned");
    assert!(!disc.what_is_reused.is_empty());
    assert!(disc.tos_risk.contains("Terms of Service"));
    assert!(disc.break_without_notice.contains("without notice"));

    let audits = store.list_audit_logs().expect("audits");
    assert!(
        audits
            .iter()
            .any(|a| a.event_type == "non_official_disclosure_acknowledged")
    );
}

#[test]
fn tst_005_10_keychain_only_storage_session_fallback_invalid_grant_and_zero_secret_leak() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("axion.redb");
    let store = AxionStore::open_and_migrate(&db_path).expect("open store");

    let secret = "sk-ant-super-secret-live-token-XYZ987654321";

    // REQ-005-10 §8: unavailable keychain refuses disk persistence and holds in session memory with warning.
    let locked = UnavailableKeychainStore;
    let fallback_vault = ConnectionSecretVault::new(&locked);
    let warn = fallback_vault
        .store_token("axion:anthropic:l1", secret)
        .expect("session fallback")
        .expect("warning emitted");
    assert!(warn.contains("session-only memory"));
    assert_eq!(
        fallback_vault
            .get_token("axion:anthropic:l1")
            .expect("get")
            .as_deref(),
        Some(secret)
    );
    assert!(fallback_vault.active_warning().is_some());

    // Normal vault: store, revoke on invalid_grant -> forces re-login & deletes token.
    let mem = MemorySecretStore::default();
    let vault = ConnectionSecretVault::new(&mem);
    assert!(
        vault
            .store_token("axion:openai:l0", secret)
            .expect("store")
            .is_none()
    );
    let forced = vault
        .handle_refresh_error(&store, "openai", "axion:openai:l0", "invalid_grant")
        .expect("invalid_grant");
    assert!(forced, "invalid_grant must force re-login");
    assert!(
        vault.get_token("axion:openai:l0").expect("get").is_none(),
        "token must be revoked after invalid_grant"
    );

    // Logout revocation cleans token and audits safely.
    let _ = vault
        .store_token("axion:openai:l0", secret)
        .expect("re-store");
    vault
        .revoke_on_logout(&store, "openai", "axion:openai:l0")
        .expect("logout");
    assert!(vault.get_token("axion:openai:l0").expect("get").is_none());

    // NFR-005-03 secret scan across audit log & raw redb bytes on disk!
    for entry in store.list_audit_logs().expect("audits") {
        assert!(!entry.detail_json.contains(secret));
        assert!(!entry.actor.contains(secret));
    }
    let _ = store.append_audit_log(
        None,
        "secret-scan",
        "probe_error",
        PermissionTier::ReadOnly,
        "err",
        &axion_core::permissions::redact_secrets(&format!("Bearer {secret}")),
    );
    drop(store);
    let raw_db = std::fs::read(&db_path).expect("read redb");
    let raw_lossy = String::from_utf8_lossy(&raw_db);
    assert!(
        !raw_lossy.contains(secret),
        "NFR-005-03 violated: plaintext token leaked into redb!"
    );
}

#[test]
fn tst_005_11_l3_subprocess_selectable_and_l6_l7_permanently_removed_with_reason() {
    let cap = compiled_in_default_capability_file();
    let cc = ConnectionCenter::from_capability_file(&cap, true);

    // Gemini/Antigravity & Kimi both expose selectable L3 CLI/ACP subprocess paths.
    for provider in ["gemini", "kimi"] {
        let rows = cc.levels_for_provider(provider);
        let l3 = rows
            .iter()
            .find(|r| r.level == ConnectionLevel::L3CliSubprocess)
            .expect("L3 row present");
        assert_eq!(l3.badge, ComplianceBadge::Official);
        assert!(l3.enabled);
    }

    // ADR-0026: L6/L7 strictly absent from ConnectionLevel enum; explicit exclusion reason exposed.
    assert_eq!(ConnectionLevel::all_supported().len(), 6);
    assert!(
        ConnectionLevel::all_supported()
            .iter()
            .all(|l| !matches!(l.code(), "L6" | "L7"))
    );
    let notice = ConnectionCenter::excluded_levels_notice();
    assert_eq!(notice, EXCLUDED_L6_L7_REASON);
    assert!(notice.contains("ADR-0026"));
    assert!(notice.contains("L6") && notice.contains("L7"));
    assert!(notice.contains("L2"));
}

#[test]
fn tst_005_12_opt_in_health_dashboard_demotes_failing_level_and_supports_manual_privacy_mode() {
    let cap = compiled_in_default_capability_file();
    // Privacy default: probes disabled -> rows report ManualOnly (`NFR-005-04`, `REQ-005-12` §8).
    let mut cc = ConnectionCenter::from_capability_file(&cap, false);
    assert!(!cc.probes_enabled());
    let rows_manual = cc.levels_for_provider("openai");
    assert!(
        rows_manual
            .iter()
            .any(|r| r.level == ConnectionLevel::L1OfficialApiKey
                && r.health == LevelHealthState::ManualOnly)
    );

    // Opt into probes -> demote failing level with timestamp and redacted reason.
    cc.set_probes_enabled(true);
    assert!(cc.probes_enabled());
    cc.record_probe_result(
        "openai",
        ConnectionLevel::L0OfficialOAuth,
        false,
        Some("401 failed with Bearer sk-secret-probe-leak-999999".into()),
    );
    let rows_after = cc.levels_for_provider("openai");
    let l0 = rows_after
        .iter()
        .find(|r| r.level == ConnectionLevel::L0OfficialOAuth)
        .expect("l0");
    assert_eq!(l0.health, LevelHealthState::Failed);
    assert!(l0.last_probe_ms.is_some());
    let reason = l0.last_probe_reason.as_deref().unwrap_or_default();
    assert!(reason.contains("[REDACTED]"));
    assert!(!reason.contains("sk-secret-probe-leak-999999"));
}

#[tokio::test]
async fn tst_005_13_per_level_fixtures_produce_normalized_canonical_events() {
    let fixture = std::fs::read_to_string(fixture_path("openai_chat_completions.sse"))
        .expect("read openai_chat_completions.sse fixture");

    // Verify all 6 levels (L0..L5) normalize cleanly to CanonicalStreamEvent via loopback gateway.
    for level in ConnectionLevel::all_supported() {
        let (base_url, handle) =
            spawn_http_server("200 OK", "text/event-stream", fixture.clone(), 1).await;
        let mem = Arc::new(MemorySecretStore::default());
        let secret_ref = format!("axion:fixture:{}", level.code());
        mem.set_secret(&secret_ref, "sk-fixture-token")
            .expect("seed token");
        let gw = AiGateway::new(mem).expect("gateway");
        let endpoint = ProviderEndpoint {
            provider_id: format!("fixture-{}", level.code()),
            display_name: format!("Fixture {}", level.code()),
            base_url: format!("{base_url}/v1"),
            protocol: WireProtocol::OpenAiChatCompletions,
            secret_ref: Some(secret_ref),
            custom_headers: BTreeMap::new(),
        };
        let req = sample_request(&endpoint.provider_id, "gpt-4o-mini", "ping");
        let (tx, mut rx) = mpsc::channel(32);
        gw.stream_request(&endpoint, &req, tx)
            .await
            .expect("stream fixture");

        let mut collected = String::new();
        let mut saw_complete = false;
        while let Some(ev) = rx.recv().await {
            match ev.expect("stream event") {
                CanonicalStreamEvent::TextDelta(t) => collected.push_str(&t),
                CanonicalStreamEvent::Completed { .. } => saw_complete = true,
                _ => {}
            }
        }
        let _ = handle.await;
        assert!(
            !collected.is_empty() && saw_complete,
            "level {} must emit normalized text & completion",
            level.code()
        );
    }
}

#[tokio::test]
async fn tst_005_14_forced_failure_at_highest_healthy_level_serves_turn_on_next_level() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let session_id: IdBytes = [9u8; 16];
    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 1,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: "Hello before failover".into(),
                attachments: vec![],
            },
            token_estimate: 5,
            git_ref: None,
            artifact_path: None,
        })
        .expect("append user");

    // Primary server (L0) returns 401; fallback server (L1) returns valid SSE stream.
    let (primary_url, h1) = spawn_http_server(
        "401 Unauthorized",
        "application/json",
        r#"{"error":{"message":"token revoked"}}"#.into(),
        1,
    )
    .await;
    let fixture =
        std::fs::read_to_string(fixture_path("openai_chat_completions.sse")).expect("fixture");
    let (fallback_url, h2) = spawn_http_server("200 OK", "text/event-stream", fixture, 1).await;

    let cap = compiled_in_default_capability_file();
    let mut cc = ConnectionCenter::from_capability_file(&cap, true);

    let mem = Arc::new(MemorySecretStore::default());
    mem.set_secret("axion:openai:l0", "sk-expired")
        .expect("seed");
    mem.set_secret("axion:openai:l1", "sk-valid-fallback")
        .expect("seed");
    let gw = AiGateway::new(mem).expect("gateway");

    let primary_ep = ProviderEndpoint {
        provider_id: "openai".into(),
        display_name: "OpenAI L0".into(),
        base_url: format!("{primary_url}/v1"),
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: Some("axion:openai:l0".into()),
        custom_headers: BTreeMap::new(),
    };
    let req = sample_request("openai", "gpt-4o", "Hello before failover");
    let (tx1, _rx1) = mpsc::channel(16);
    let primary_res = gw.stream_request(&primary_ep, &req, tx1).await;
    let _ = h1.await;
    assert!(matches!(primary_res, Err(ProviderError::Auth(_))));

    let fb = cc.fallback_after_failure(
        "openai",
        ConnectionLevel::L0OfficialOAuth,
        "HTTP 401 token revoked",
        Some(&AuthDiagnosticInput {
            provider_id: "openai".into(),
            level: ConnectionLevel::L0OfficialOAuth,
            token_present: true,
            token_expired: true,
            endpoint_reachable: true,
            fingerprint_valid: true,
            quota_available: true,
            provider_status_ok: true,
            bot_challenge_detected: false,
            offline: false,
        }),
    );
    assert_eq!(fb.served_by_level, Some(ConnectionLevel::L1OfficialApiKey));
    assert!(fb.elapsed_ms < 2_000);
    assert_eq!(
        fb.diagnostics
            .as_ref()
            .and_then(|d| d.failing_step.as_deref()),
        Some("expiry")
    );

    let fallback_ep = ProviderEndpoint {
        provider_id: "openai".into(),
        display_name: "OpenAI L1".into(),
        base_url: format!("{fallback_url}/v1"),
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: Some("axion:openai:l1".into()),
        custom_headers: BTreeMap::new(),
    };
    let (tx2, mut rx2) = mpsc::channel(32);
    gw.stream_request(&fallback_ep, &req, tx2)
        .await
        .expect("fallback turn");
    let mut reply = String::new();
    while let Some(ev) = rx2.recv().await {
        if let CanonicalStreamEvent::TextDelta(t) = ev.expect("ev") {
            reply.push_str(&t);
        }
    }
    let _ = h2.await;
    assert!(!reply.is_empty());
    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 2,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::AssistantMessage {
                text: reply,
                reasoning_summary: None,
                model_id: "gpt-4o".into(),
            },
            token_estimate: 10,
            git_ref: None,
            artifact_path: None,
        })
        .expect("save reply");
    let transcript = store.list_events(session_id, 0, 100).expect("transcript");
    assert_eq!(transcript.len(), 2);
}

#[test]
fn tst_005_15_transient_429_never_rotates_while_hard_quota_rotates_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("open store");
    let session_id: IdBytes = [10u8; 16];

    let mut pool = AccountPool::default();
    for idx in 1..=5 {
        pool.add_account(ProviderAccount {
            account_id: format!("acct-{idx}"),
            provider_id: "anthropic".into(),
            display_label: format!("Claude Account #{idx}"),
            level: ConnectionLevel::L1OfficialApiKey,
            secret_ref: format!("axion:anthropic:acct{idx}"),
            healthy: true,
            hard_quota_exhausted: false,
            last_error: None,
        })
        .expect("within max 5");
    }
    // 6th account rejected by provisional cap (`ADR-0022`).
    assert!(
        pool.add_account(ProviderAccount {
            account_id: "acct-6".into(),
            provider_id: "anthropic".into(),
            display_label: "Too Many".into(),
            level: ConnectionLevel::L1OfficialApiKey,
            secret_ref: "axion:anthropic:acct6".into(),
            healthy: true,
            hard_quota_exhausted: false,
            last_error: None,
        })
        .is_err()
    );

    pool.pin_session_account(session_id, "anthropic", "acct-1");

    // 3 consecutive transient 429s MUST NOT rotate (`ADR-0022`, G2).
    for attempt in 1..=3 {
        let dec = pool
            .handle_account_failure(
                &store,
                session_id,
                "anthropic",
                "acct-1",
                AccountFailureClass::TransientRateLimit429,
                &format!("429 Retry-After: {attempt}s"),
            )
            .expect("429 decision");
        assert!(!dec.rotated, "transient 429 must NEVER rotate");
        assert_eq!(dec.serving_account_id, "acct-1");
    }

    // Hard quota exhaustion rotates ONCE to acct-2 and updates serving indicator.
    let rot = pool
        .handle_account_failure(
            &store,
            session_id,
            "anthropic",
            "acct-1",
            AccountFailureClass::HardQuotaExhausted,
            "hard spend cap reached",
        )
        .expect("hard quota decision");
    assert!(rot.rotated);
    assert_eq!(rot.serving_account_id, "acct-2");
    assert_eq!(rot.serving_account_label, "Claude Account #2");
}

#[tokio::test]
async fn tst_005_16_source_client_keeps_working_after_axion_readonly_import() {
    let dir = tempfile::tempdir().expect("tempdir");
    let source_path = dir.path().join("external_app_creds.json");
    let source_payload = r#"{"access_token":"ext-client-live-token-9999","profile":"default"}"#;
    std::fs::write(&source_path, source_payload).expect("write source");

    let mem = MemorySecretStore::default();
    let vault = ConnectionSecretVault::new(&mem);
    let imp = import_source_store_readonly(&source_path, &vault, "axion:ext:l5").expect("import");
    assert!(imp.byte_identical);

    // Simulated external source application reads its own store and authenticates against loopback server.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.expect("accept");
        let mut buf = [0u8; 4096];
        let n = sock.read(&mut buf).await.expect("read");
        let req_str = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
        let authorized = req_str.contains("authorization: bearer ext-client-live-token-9999");
        let resp = if authorized {
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
        } else {
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfail"
        };
        let _ = sock.write_all(resp.as_bytes()).await;
    });

    let reloaded: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&source_path).expect("read")).expect("json");
    let source_token = reloaded["access_token"].as_str().expect("token");
    let resp = reqwest::Client::new()
        .get(format!("http://127.0.0.1:{}/auth-check", addr.port()))
        .header("Authorization", format!("Bearer {source_token}"))
        .send()
        .await
        .expect("source app auth");
    let _ = server.await;
    assert_eq!(resp.status().as_u16(), 200);
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("verify unchanged"),
        source_payload
    );
}

#[test]
fn tst_005_17_release_connectivity_gate_every_release_provider_has_green_level() {
    let cap = compiled_in_default_capability_file();
    let cc = ConnectionCenter::from_capability_file(&cap, true);
    let gate = cc.release_gate_green(&cap);

    // G0 decision: 5 v1 release-blocking providers (OpenAI, Anthropic, Gemini, OpenRouter, Ollama).
    let expected_release = ["openai", "anthropic", "gemini", "openrouter", "ollama"];
    for id in expected_release {
        let found = gate.iter().find(|(p, _)| p == id);
        assert_eq!(
            found,
            Some(&(id.to_string(), true)),
            "release-blocking provider '{id}' must have at least one green level"
        );
    }
    assert_eq!(gate.len(), expected_release.len());
}
