//! Feature 024 — Provider Connection Playbooks acceptance suite
//! (`AC-024-01`, `AC-024-02`, `AC-024-03`, `AC-024-04`, `AC-024-06`, `AC-024-07`,
//! `NFR-024-01`..`04`, `TST-024-01`..`04`, `TST-024-06`..`07`).
//!
//! All streaming and verification tests use local loopback servers and synthetic token-free
//! fixtures — zero live vendor logins or real API keys.

#![allow(clippy::expect_used)]

use axion_providers::WireProtocol;
use axion_providers::capability_file::compiled_in_default_capability_file;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore as _};
use axion_providers::playbooks::{PlaybookRegistry, verify_playbook_endpoint_bounded};
use axion_storage::schema::ReasoningEffort;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

fn playbooks_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(".specs")
        .join("plan")
        .join("providers")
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

async fn spawn_sse_server(body: String) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    let handle = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

#[test]
fn tst_024_01_all_playbooks_have_required_sections_and_l0_l5_matrix() {
    let cap = compiled_in_default_capability_file();
    let registry =
        PlaybookRegistry::load_from_dir(&playbooks_dir(), cap.revision).expect("load playbooks");

    assert_eq!(
        registry.playbooks.len(),
        9,
        "expected all 9 supported provider playbooks"
    );
    assert_eq!(
        registry.capability_revision, cap.revision,
        "NFR-024-04 playbooks must be versioned with the capability file"
    );

    for pb in &registry.playbooks {
        assert_eq!(pb.capability_revision, cap.revision);
        if let Err(errs) = pb.validate_required_sections() {
            panic!(
                "playbook '{}' failed section validation: {errs:?}",
                pb.file_name
            );
        }
        // NFR-024-01: verified within 30 days before release date (2026-12-01).
        assert!(
            pb.is_fresh_within_days("2026-12-15", 30),
            "playbook '{}' last_verified_date '{}' should be fresh within 30 days",
            pb.file_name,
            pb.last_verified_date
        );
    }
}

#[test]
fn tst_024_02_kimi_and_zai_only_api_device_cli_exclude_cookies() {
    let cap = compiled_in_default_capability_file();
    let registry =
        PlaybookRegistry::load_from_dir(&playbooks_dir(), cap.revision).expect("load playbooks");

    let kimi = registry.get("kimi").expect("kimi playbook");
    assert!(
        !kimi.release_blocking,
        "Kimi must not be release-blocking in v1"
    );
    assert!(
        kimi.matrix_rows
            .iter()
            .any(|r| r.level == "L2" && r.status.contains("official")),
        "Kimi must mark Moonshot API (L2) official"
    );
    assert!(
        kimi.matrix_rows
            .iter()
            .any(|r| r.level == "L0" && r.technique.to_ascii_lowercase().contains("device")),
        "Kimi must support Kimi Code device flow (L0)"
    );
    assert!(
        kimi.matrix_rows
            .iter()
            .any(|r| r.level == "L3" && r.technique.to_ascii_lowercase().contains("cli/acp")),
        "Kimi must support Kimi Code CLI/ACP (L3)"
    );
    assert!(
        kimi.disclosure_summary
            .to_ascii_lowercase()
            .contains("excluded"),
        "Kimi disclosure must explicitly exclude web/cookie capture"
    );

    let zai = registry.get("zai").expect("zai playbook");
    assert!(
        !zai.release_blocking,
        "Z.ai must not be release-blocking in v1"
    );
    assert!(
        zai.matrix_rows
            .iter()
            .any(|r| r.level == "L2" && r.status.contains("official")),
        "Z.ai must mark GLM API (L2) official"
    );
    assert!(
        zai.disclosure_summary
            .to_ascii_lowercase()
            .contains("glm api is the only supported path"),
        "Z.ai disclosure must explicitly state GLM API is the only supported path"
    );
    assert!(
        zai.raw_markdown.to_ascii_lowercase().contains("excluded"),
        "Z.ai playbook must explicitly exclude cookie/JWT capture"
    );
}

#[tokio::test]
async fn tst_024_03_moonshot_and_glm_fixtures_stream_normalized_events() {
    for (provider_id, model_id, fixture_file, expected_text) in [
        (
            "kimi",
            "kimi-k3.1-pro",
            "kimi_moonshot_chat.sse",
            "Moonshot Kimi K3.1 stream normalized OK.",
        ),
        (
            "zai",
            "glm-5.3",
            "zai_glm_chat.sse",
            "Z.ai GLM-5.3 API stream normalized OK.",
        ),
    ] {
        let sse = std::fs::read_to_string(fixture_path(fixture_file)).expect("read fixture");
        let (base_url, handle) = spawn_sse_server(sse).await;

        let mem = Arc::new(MemorySecretStore::default());
        let secret_ref = format!("axion:{provider_id}:fixture");
        mem.set_secret(&secret_ref, "sk-synthetic-fixture-key-123456")
            .expect("seed secret");
        let gw = AiGateway::new(mem).expect("gateway");

        let endpoint = ProviderEndpoint {
            provider_id: provider_id.into(),
            display_name: provider_id.into(),
            base_url: format!("{base_url}/v1"),
            protocol: WireProtocol::OpenAiChatCompletions,
            secret_ref: Some(secret_ref),
            custom_headers: BTreeMap::new(),
        };
        let req = CanonicalRequest {
            provider_id: provider_id.into(),
            model_id: model_id.into(),
            system_prompt: None,
            system_cache_control: false,
            previous_response_id: None,
            messages: vec![CanonicalMessage {
                role: MessageRole::User,
                parts: vec![ContentPart::Text {
                    text: "Verify stream fixture".into(),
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
        };

        let (tx, mut rx) = mpsc::channel(32);
        gw.stream_request(&endpoint, &req, tx)
            .await
            .expect("stream fixture");

        let mut text = String::new();
        let mut saw_usage = false;
        let mut saw_completed = false;
        while let Some(ev) = rx.recv().await {
            match ev.expect("stream event") {
                CanonicalStreamEvent::TextDelta(t) => text.push_str(&t),
                CanonicalStreamEvent::Usage(_) => saw_usage = true,
                CanonicalStreamEvent::Completed { .. } => saw_completed = true,
                _ => {}
            }
        }
        let _ = handle.await;

        assert_eq!(text, expected_text);
        assert!(
            saw_usage,
            "{provider_id} fixture must produce usage metrics"
        );
        assert!(saw_completed, "{provider_id} fixture must emit Completed");
    }

    // NFR-024-02: bounded verification (< 60 s) reports clean timeout with next action if stalled.
    let stall_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind stall");
    let stall_port = stall_listener.local_addr().expect("addr").port();
    let stall_server = tokio::spawn(async move {
        let (_sock, _) = stall_listener.accept().await.expect("accept");
        tokio::time::sleep(Duration::from_millis(600)).await;
    });
    let timeout_res = verify_playbook_endpoint_bounded(
        "kimi",
        &format!("http://127.0.0.1:{stall_port}/v1/models"),
        Duration::from_millis(120),
    )
    .await;
    let _ = stall_server.await;
    assert!(!timeout_res.ok && timeout_res.timed_out);
    assert!(timeout_res.elapsed_ms < 60_000);
    assert!(timeout_res.next_action.contains("next ladder level"));
}

#[test]
fn tst_024_04_playbooks_pass_secret_scan() {
    let cap = compiled_in_default_capability_file();
    let registry =
        PlaybookRegistry::load_from_dir(&playbooks_dir(), cap.revision).expect("load playbooks");

    for pb in &registry.playbooks {
        let findings = pb.scan_for_secrets();
        assert!(
            findings.is_empty(),
            "NFR-024-03 / AC-024-04 secret scan failed for '{}': {findings:?}",
            pb.file_name
        );
    }

    // Positive scanner check: synthetic leaked key MUST be caught!
    let mut poisoned = registry.playbooks[0].clone();
    poisoned
        .raw_markdown
        .push_str("\nExample: sk-leakedrealkey1234567890abcdef1234\n");
    assert!(
        !poisoned.scan_for_secrets().is_empty(),
        "secret scanner must detect real-length API key tokens"
    );
}

#[test]
fn tst_024_06_antigravity_and_zai_label_prohibited_and_compliant_paths() {
    let cap = compiled_in_default_capability_file();
    let registry =
        PlaybookRegistry::load_from_dir(&playbooks_dir(), cap.revision).expect("load playbooks");

    // Antigravity: token extraction explicitly prohibited; ACP/L3 shown as compliant path.
    let gemini = registry.get("gemini").expect("gemini/antigravity playbook");
    let g_lower = gemini.raw_markdown.to_ascii_lowercase();
    assert!(g_lower.contains("prohibited"));
    assert!(g_lower.contains("agy acp"));
    assert!(
        gemini
            .disclosure_summary
            .to_ascii_lowercase()
            .contains("acp/headless only")
    );
    assert!(
        gemini
            .matrix_rows
            .iter()
            .any(|r| r.level == "L1" && r.status.to_ascii_lowercase().contains("prohibited"))
    );
    assert!(
        gemini
            .matrix_rows
            .iter()
            .any(|r| r.level == "L3" && r.status.to_ascii_lowercase().contains("official"))
    );

    // Z.ai: unauthorized automation/web explicitly prohibited/excluded; GLM API (L2) shown as compliant.
    let zai = registry.get("zai").expect("zai playbook");
    let z_lower = zai.disclosure_summary.to_ascii_lowercase();
    assert!(z_lower.contains("prohibited"));
    assert!(z_lower.contains("glm api"));
    assert!(
        zai.matrix_rows
            .iter()
            .any(|r| r.level == "L2" && r.status.to_ascii_lowercase().contains("official"))
    );
}

#[test]
fn tst_024_07_zero_cookie_jwt_storagestate_or_l6_l7_across_all_playbooks() {
    let cap = compiled_in_default_capability_file();
    let registry =
        PlaybookRegistry::load_from_dir(&playbooks_dir(), cap.revision).expect("load playbooks");

    assert_eq!(registry.playbooks.len(), 9);
    for pb in &registry.playbooks {
        let violations = pb.scan_adr0026_compliance();
        assert!(
            violations.is_empty(),
            "ADR-0026 / AC-024-07 violation in '{}': {violations:?}",
            pb.file_name
        );
    }
}
