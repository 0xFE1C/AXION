//! Feature 023 — Degradation and Continuity acceptance suite (`TST-023-01`..`TST-023-04`,
//! `AC-023-01`..`AC-023-04`, `NFR-023-01`..`04`, `ADR-0025`).
//!
//! All tests run deterministically against local loopback servers (remote & Ollama-compatible),
//! temporary Git workspaces, and injectable hardware probes — zero live vendor logins or keys.

#![allow(clippy::expect_used)]

use axion_core::permissions::{EgressAllowlist, PermissionPolicy};
use axion_providers::WireProtocol;
use axion_providers::capabilities::ModelCapabilities;
use axion_providers::capability_file::ConnectionLevel;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{CanonicalMessage, ContentPart, MessageRole, ProviderEndpoint};
use axion_providers::keychain::{MemorySecretStore, SecretStore as _};
use axion_services::checkpoints::WorkspaceCheckpointManager;
use axion_services::degradation::{
    ConnectivityState, DegradationBannerState, HostHardwareInfo, LocalContinuationOffer,
    OfflineToolOutcome, QueuedTurnStatus, RetryBackoffPolicy, TurnQueue,
    execute_offline_aware_tool, list_queued_offline_tool_actions, probe_local_ollama,
    retry_queued_turns_on_reconnect, switch_session_mid_flight,
};
use axion_services::sandbox::{SandboxPolicy, SandboxedExecutor};
use axion_services::tools::{NativeToolRegistry, ToolDispatchOutcome};
use axion_storage::schema::{EpisodicEventKind, EpisodicEventRecord, IdBytes, PermissionTier};
use axion_storage::{AxionStore, now_ms};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

async fn spawn_http_server(
    status_line: &'static str,
    content_type: &'static str,
    body: String,
    expected_requests: usize,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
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

fn fixture_sse() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("providers")
        .join("openai_chat_completions.sse");
    std::fs::read_to_string(path).expect("read openai_chat_completions.sse")
}

#[tokio::test]
async fn tst_023_01_all_providers_fail_queues_turn_and_offers_local_continuation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("axion.redb");
    let session_id: IdBytes = [23u8; 16];

    {
        let store = AxionStore::open_and_migrate(&db_path).expect("open store");
        let queue = TurnQueue::new(&store, RetryBackoffPolicy::default());

        // All remote providers failed -> persist turn in durable TurnQueue with duplicate suppression.
        let (q1, inserted) = queue
            .enqueue(
                session_id,
                "turn-key-001",
                "openai",
                "gpt-4o",
                "Summarize the workspace diff",
                "all L0-L5 levels failed: HTTP 503 with Bearer sk-secret-must-redact-999999",
            )
            .expect("enqueue");
        assert!(inserted);
        assert_eq!(q1.status, QueuedTurnStatus::Pending);
        assert!(
            q1.last_error
                .as_deref()
                .is_some_and(|e| e.contains("[REDACTED]") && !e.contains("sk-secret-must-redact"))
        );

        // Duplicate idempotency_key suppressed (`ADR-0025`).
        let (q_dup, dup_inserted) = queue
            .enqueue(
                session_id,
                "turn-key-001",
                "openai",
                "gpt-4o",
                "Summarize the workspace diff",
                "duplicate retry",
            )
            .expect("duplicate enqueue");
        assert!(!dup_inserted);
        assert_eq!(q_dup.queue_id, q1.queue_id);
    }

    // Reopen redb to prove queued turns survive app close/restart (`023/spec.md` §7, `NFR-023-01`).
    let store = AxionStore::open_and_migrate(&db_path).expect("reopen store");
    let queue = TurnQueue::new(&store, RetryBackoffPolicy::default());
    let active = queue
        .list_active_for_session(session_id)
        .expect("list active");
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].prompt_text, "Summarize the workspace diff");

    // 1. Healthy loopback Ollama server -> offers local continuation (`AC-023-01`).
    let (ollama_url, h_ollama) = spawn_http_server(
        "200 OK",
        "application/json",
        r#"{"models":[{"name":"qwen2.5-coder:7b"},{"name":"llama3.2:3b"}]}"#.into(),
        1,
    )
    .await;
    let healthy_hw = HostHardwareInfo {
        cpu_cores: 8,
        available_ram_mib: 12_288,
    };
    let offer = probe_local_ollama(&ollama_url, healthy_hw, Duration::from_secs(2)).await;
    let _ = h_ollama.await;
    match &offer {
        LocalContinuationOffer::Available {
            recommended_model,
            available_models,
            ..
        } => {
            assert_eq!(recommended_model, "qwen2.5-coder:7b");
            assert_eq!(available_models.len(), 2);
        }
        other => panic!("expected Available local offer, got {other:?}"),
    }

    let banner = DegradationBannerState::build(
        ConnectivityState::Offline,
        "All remote providers unreachable",
        &offer,
        active.len(),
        false,
    );
    assert!(banner.active, "NFR-023-03 degradation must be visible");
    assert!(banner.can_continue_locally);
    assert_eq!(banner.queued_count, 1);

    // 2. OOM guard edge case (`023/spec.md` §7): low RAM -> HardwareInsufficient, queue intact.
    let low_ram = HostHardwareInfo {
        cpu_cores: 4,
        available_ram_mib: 1_536,
    };
    let oom_offer = probe_local_ollama(&ollama_url, low_ram, Duration::from_secs(1)).await;
    assert!(matches!(
        oom_offer,
        LocalContinuationOffer::HardwareInsufficient { .. }
    ));

    // 3. REQ-023-01 §8: no local model running -> NotConfigured with setup guidance, queue intact.
    let closed = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let closed_port = closed.local_addr().expect("addr").port();
    drop(closed);
    let missing_offer = probe_local_ollama(
        &format!("http://127.0.0.1:{closed_port}"),
        healthy_hw,
        Duration::from_secs(1),
    )
    .await;
    assert!(matches!(
        missing_offer,
        LocalContinuationOffer::NotConfigured { ref setup_guidance, .. }
            if setup_guidance.contains("ollama")
    ));
    assert_eq!(
        queue
            .list_active_for_session(session_id)
            .expect("queue still intact")
            .len(),
        1
    );
}

#[test]
fn tst_023_02_mid_session_switch_preserves_history_checkpoints_and_marks_lossy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws = tempfile::tempdir().expect("workspace");
    std::fs::write(ws.path().join("lib.rs"), "pub fn v() -> u32 { 1 }\n").expect("write");

    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("store");
    let session_id: IdBytes = [24u8; 16];

    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 1,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: "Inspect screenshot and edit lib.rs".into(),
                attachments: vec![],
            },
            token_estimate: 10,
            git_ref: None,
            artifact_path: None,
        })
        .expect("user event");
    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 2,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::ToolInvocation {
                call_id: "c1".into(),
                tool_name: "fs_read".into(),
                args_json: r#"{"path":"lib.rs"}"#.into(),
            },
            token_estimate: 8,
            git_ref: None,
            artifact_path: None,
        })
        .expect("tool call");
    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 3,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::ToolResult {
                call_id: "c1".into(),
                tool_name: "fs_read".into(),
                ok: true,
                output_json: r#"{"content":"pub fn v() -> u32 { 1 }"}"#.into(),
            },
            token_estimate: 10,
            git_ref: None,
            artifact_path: None,
        })
        .expect("tool result");

    let _cp = WorkspaceCheckpointManager::capture_before_mutation(
        &store,
        session_id,
        ws.path(),
        "pre-edit lib.rs",
        &["lib.rs".to_string()],
    )
    .expect("checkpoint");

    // Canonical messages containing vision + thinking + opaque provider block.
    let canonical = vec![
        CanonicalMessage {
            role: MessageRole::User,
            parts: vec![
                ContentPart::Text {
                    text: "Check UI mockup".into(),
                },
                ContentPart::ImageBase64 {
                    mime_type: "image/png".into(),
                    data_base64: "iVBORw0KGgo=".into(),
                },
            ],
            cache_breakpoint: false,
        },
        CanonicalMessage {
            role: MessageRole::Assistant,
            parts: vec![
                ContentPart::Thinking {
                    text: "Analyzing contrast ratios...".into(),
                    signature: Some("sig-anthropic-xyz".into()),
                },
                ContentPart::Opaque {
                    provider_tag: "anthropic_citation".into(),
                    payload_json: r#"{"cite":1}"#.into(),
                },
            ],
            cache_breakpoint: false,
        },
    ];

    // Target model lacks vision & reasoning -> lossy conversions MUST be marked & original preserved!
    let target_caps = ModelCapabilities {
        model_id: "qwen2.5-coder:7b".into(),
        known: true,
        tools: true,
        vision: false,
        reasoning_effort_supported: false,
        context_window: Some(32_768),
        caching: false,
        streaming: true,
        chat_completions_tools_require_none_reasoning: false,
        pricing: None,
    };

    let report = switch_session_mid_flight(
        &store,
        session_id,
        "ollama",
        ConnectionLevel::L2ManualCapture,
        "Local Ollama Fallback",
        &target_caps,
        &canonical,
    )
    .expect("mid-session switch");

    assert!(report.preserved_event_count >= 4);
    assert_eq!(report.preserved_tool_event_count, 2);
    assert_eq!(report.preserved_checkpoint_count, 1);
    assert!(
        !report.handoff.conversions.is_empty(),
        "lossy image/thinking/opaque conversions must be explicitly recorded"
    );

    // REQ-023-02 §8: verbatim original preserved in redb alongside converted view!
    let orig_key = report
        .preserved_original_meta_key
        .expect("original preserved meta key");
    let preserved_raw: String = store
        .get_meta(&orig_key)
        .expect("read meta")
        .expect("preserved json exists");
    assert!(preserved_raw.contains("sig-anthropic-xyz"));
    assert!(preserved_raw.contains("anthropic_citation"));

    // Verify transcript & checkpoints remain intact after switch (plus LOSSY_HANDOFF_MARKED notice).
    let events_after = store.list_events(session_id, 0, 100).expect("events after");
    assert!(events_after.iter().any(|e| matches!(
        e.kind,
        EpisodicEventKind::SystemNotice { ref code, .. } if code == "LOSSY_HANDOFF_MARKED"
    )));
    assert_eq!(
        WorkspaceCheckpointManager::list_checkpoint_ids(&store, session_id)
            .expect("checkpoints")
            .len(),
        1
    );
}

#[test]
fn tst_023_03_offline_mode_runs_local_tools_without_network_and_queues_remote() {
    let ws = tempfile::tempdir().expect("workspace");
    let db_dir = tempfile::tempdir().expect("db");
    let store = AxionStore::open_and_migrate(db_dir.path().join("axion.redb")).expect("store");
    let session_id: IdBytes = [25u8; 16];

    // Seed local Git repo + document + source file.
    std::fs::write(
        ws.path().join("README.md"),
        "# AXION Offline Guide\nLine 2\n",
    )
    .expect("write");
    std::fs::write(ws.path().join("notes.md"), "Offline document spec notes\n").expect("write");
    for args in [
        &["init"][..],
        &["config", "core.autocrlf", "false"][..],
        &["config", "user.name", "AXION"][..],
        &["config", "user.email", "axion@local"][..],
        &["add", "."][..],
        &["commit", "-m", "init"][..],
    ] {
        let out = Command::new("git")
            .args(args)
            .current_dir(ws.path())
            .output()
            .expect("git init");
        assert!(out.status.success());
    }

    // Strict zero-network sandbox (`allowed_domains: []`, `allow_loopback: false`).
    let sandbox = SandboxedExecutor::new(SandboxPolicy::new(
        ws.path().to_path_buf(),
        EgressAllowlist::default(),
    ));
    let policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let registry = NativeToolRegistry::new(5_000, 32_768);

    // 1. File tool offline (`fs_read`).
    let fs_res = execute_offline_aware_tool(
        &registry,
        &store,
        &policy,
        &sandbox,
        None,
        session_id,
        ConnectivityState::Offline,
        "tc-1",
        "fs_read",
        &json!({ "path": "README.md" }),
        true,
    )
    .expect("offline fs_read");
    assert!(matches!(
        fs_res,
        OfflineToolOutcome::ExecutedLocally(ToolDispatchOutcome::Executed { ref output_json, .. })
            if output_json.contains("AXION Offline Guide")
    ));

    // 2. Document tool offline (`document_read`).
    let doc_res = execute_offline_aware_tool(
        &registry,
        &store,
        &policy,
        &sandbox,
        None,
        session_id,
        ConnectivityState::Offline,
        "tc-2",
        "document_read",
        &json!({ "path": "notes.md" }),
        true,
    )
    .expect("offline document_read");
    assert!(matches!(
        doc_res,
        OfflineToolOutcome::ExecutedLocalDocument { ref preview, lines, .. }
            if lines == 1 && preview.contains("Offline document spec notes")
    ));

    // 3. Git tool offline (`git_status`).
    let git_res = execute_offline_aware_tool(
        &registry,
        &store,
        &policy,
        &sandbox,
        None,
        session_id,
        ConnectivityState::Offline,
        "tc-3",
        "git_status",
        &json!({}),
        true,
    )
    .expect("offline git_status");
    assert!(matches!(
        git_res,
        OfflineToolOutcome::ExecutedLocally(ToolDispatchOutcome::Executed { .. })
    ));

    // 4. Terminal tool offline (`shell_exec`).
    let term_res = execute_offline_aware_tool(
        &registry,
        &store,
        &policy,
        &sandbox,
        None,
        session_id,
        ConnectivityState::Offline,
        "tc-4",
        "shell_exec",
        &json!({ "command": "echo offline-terminal-ok" }),
        true,
    )
    .expect("offline shell_exec");
    assert!(matches!(
        term_res,
        OfflineToolOutcome::ExecutedLocally(ToolDispatchOutcome::Executed { ref output_json, .. })
            if output_json.contains("offline-terminal-ok")
    ));

    // 5. REQ-023-03 §8: network-requiring tool (`http_fetch`) offline -> shows offline state + queues action!
    let net_res = execute_offline_aware_tool(
        &registry,
        &store,
        &policy,
        &sandbox,
        None,
        session_id,
        ConnectivityState::Offline,
        "tc-5",
        "http_fetch",
        &json!({ "url": "https://docs.rs/slint" }),
        true,
    )
    .expect("offline http_fetch queued");
    assert!(matches!(
        net_res,
        OfflineToolOutcome::QueuedOffline { ref tool_name, ref offline_notice, .. }
            if tool_name == "http_fetch" && offline_notice.contains("Offline mode")
    ));
    let queued_tools = list_queued_offline_tool_actions(&store).expect("list queued tools");
    assert_eq!(queued_tools.len(), 1);
    assert_eq!(queued_tools[0].tool_name, "http_fetch");
}

#[tokio::test]
async fn tst_023_04_queued_turn_retries_with_backoff_on_reconnect_and_notifies() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("store");
    let session_id: IdBytes = [26u8; 16];

    let policy = RetryBackoffPolicy {
        base_delay_ms: 500,
        max_delay_ms: 8_000,
    };
    let queue = TurnQueue::new(&store, policy);
    let (queued, _) = queue
        .enqueue(
            session_id,
            "reconnect-turn-1",
            "openai",
            "gpt-4o",
            "Complete queued patch review",
            "network lost",
        )
        .expect("enqueue");

    let mem = Arc::new(MemorySecretStore::default());
    mem.set_secret("axion:openai:test", "sk-test-token-123456")
        .expect("seed");
    let gw = AiGateway::new(mem).expect("gateway");

    // 1. Reconnect with expired credential (HTTP 401): REQ-023-04 §8 keeps queue, increases backoff, attaches diagnostics!
    let (health_ok_url, h_health1) =
        spawn_http_server("200 OK", "application/json", r#"{"ok":true}"#.into(), 3).await;
    let (auth_fail_url, h_401) = spawn_http_server(
        "401 Unauthorized",
        "application/json",
        r#"{"error":{"message":"expired token"}}"#.into(),
        1,
    )
    .await;
    let expired_ep = ProviderEndpoint {
        provider_id: "openai".into(),
        display_name: "OpenAI".into(),
        base_url: format!("{auth_fail_url}/v1"),
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: Some("axion:openai:test".into()),
        custom_headers: BTreeMap::new(),
    };

    let t0 = now_ms() + 1_000;
    let failed_notice = retry_queued_turns_on_reconnect(
        &store,
        &queue,
        &gw,
        &expired_ep,
        &health_ok_url,
        t0,
        false,
    )
    .await
    .expect("retry on 401");
    let _ = h_401.await;
    assert!(failed_notice.completed_queue_ids.is_empty());
    assert_eq!(
        failed_notice.still_queued_ids,
        vec![queued.queue_id.clone()]
    );
    assert_eq!(
        failed_notice
            .diagnostics
            .first()
            .and_then(|d| d.failing_step.as_deref()),
        Some("expiry")
    );
    let after_fail = queue
        .list_active_for_session(session_id)
        .expect("still queued");
    assert_eq!(after_fail.len(), 1, "NFR-023-01 turn must NOT be dropped");
    assert_eq!(after_fail[0].attempt_count, 1);
    assert_eq!(after_fail[0].backoff_ms, 500);

    // 2. Calling again BEFORE backoff expires defers retry cleanly (`NFR-023-02`).
    let deferred = retry_queued_turns_on_reconnect(
        &store,
        &queue,
        &gw,
        &expired_ep,
        &health_ok_url,
        t0 + 100,
        false,
    )
    .await
    .expect("deferred retry");
    assert!(deferred.completed_queue_ids.is_empty());
    assert_eq!(deferred.still_queued_ids.len(), 1);

    // 3. After backoff expires with restored healthy provider -> completes automatically & notifies user (`AC-023-04`).
    let (ok_url, h_ok) = spawn_http_server("200 OK", "text/event-stream", fixture_sse(), 1).await;
    let healthy_ep = ProviderEndpoint {
        provider_id: "openai".into(),
        display_name: "OpenAI".into(),
        base_url: format!("{ok_url}/v1"),
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: Some("axion:openai:test".into()),
        custom_headers: BTreeMap::new(),
    };
    let ok_notice = retry_queued_turns_on_reconnect(
        &store,
        &queue,
        &gw,
        &healthy_ep,
        &health_ok_url,
        t0 + 2_000,
        false,
    )
    .await
    .expect("completed retry");
    let _ = h_ok.await;
    let _ = h_health1.await;

    assert_eq!(ok_notice.completed_queue_ids, vec![queued.queue_id]);
    assert!(ok_notice.still_queued_ids.is_empty());
    assert!(
        ok_notice
            .user_notification
            .contains("completed automatically")
    );
    assert!(
        queue
            .list_active_for_session(session_id)
            .expect("queue drained")
            .is_empty()
    );
    let events = store.list_events(session_id, 0, 100).expect("transcript");
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0].kind,
        EpisodicEventKind::AssistantMessage { .. }
    ));
}
