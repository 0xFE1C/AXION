//! Feature 022 (`022-custom-adapters`) Acceptance Suite
//! (`TST-022-01`..`TST-022-04`, `AC-022-01`..`AC-022-04`, `NFR-022-01`..`04`).

use axion_providers::custom_adapter::{
    CustomAdapterDefinition, CustomAdapterEngine, LiveTestStep, prefill_wire_it_yourself,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore};
use axion_storage::AxionStore;
use serde_json::json;
use std::collections::BTreeMap;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_mock_sse_server(
    status_line: &'static str,
    content_type: &'static str,
    body: &'static str,
) -> Result<String, Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        if let Ok((mut stream, _)) = listener.accept().await {
            let mut req_buf = [0u8; 4096];
            let _ = stream.read(&mut req_buf).await;
            let resp = format!(
                "{status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });
    Ok(format!("http://127.0.0.1:{}/v1/chat", addr.port()))
}

#[tokio::test]
async fn tst_022_01_custom_adapter_live_test_streams_and_names_failing_step()
-> Result<(), Box<dyn std::error::Error>> {
    let sse_body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"from custom adapter!\"}}]}\n\n",
        "data: [DONE]\n\n"
    );
    let url = spawn_mock_sse_server("HTTP/1.1 200 OK", "text/event-stream", sse_body).await?;

    let secrets = MemorySecretStore::default();
    secrets.set_secret("axion.provider.custom.demo", "sk-test-custom-key-987654")?;

    let def = CustomAdapterDefinition {
        schema_version: 1,
        adapter_id: "demo".into(),
        provider_id: "openai".into(),
        display_name: "Demo Custom Adapter".into(),
        base_url: url,
        method: "POST".into(),
        header_templates: BTreeMap::from([
            ("Authorization".into(), "Bearer {{api_key}}".into()),
            ("Content-Type".into(), "application/json".into()),
        ]),
        body_template: json!({
            "model": "{{model}}",
            "stream": true,
            "messages": [{"role": "user", "content": "{{prompt}}"}]
        }),
        response_text_path: "choices.0.message.content".into(),
        stream_event_text_path: "choices.0.delta.content".into(),
        stream_done_sentinel: Some("[DONE]".into()),
        secret_ref: Some("axion.provider.custom.demo".into()),
        timeout_ms: 5_000,
        docs_url: None,
    };

    let engine = CustomAdapterEngine::new();
    let ok_report = engine
        .run_live_test(&def, &secrets, "custom-v1", "Say hi")
        .await;
    assert!(ok_report.ok, "expected live test OK: {ok_report:?}");
    assert_eq!(ok_report.streamed_text, "Hello from custom adapter!");
    assert!(ok_report.failing_step.is_none());

    // Failure case 1: HTTP 401 names `HttpStatus` step and supplies prefill fallback (`AC-022-01`).
    let fail_url = spawn_mock_sse_server(
        "HTTP/1.1 401 Unauthorized",
        "application/json",
        "{\"error\":\"bad key\"}",
    )
    .await?;
    let mut bad_auth_def = def.clone();
    bad_auth_def.base_url = fail_url;
    let fail_report = engine
        .run_live_test(&bad_auth_def, &secrets, "custom-v1", "Say hi")
        .await;
    assert!(!fail_report.ok);
    assert_eq!(fail_report.failing_step, Some(LiveTestStep::HttpStatus));
    assert!(fail_report.prefill_fallback.is_some());

    // Failure case 2: Malicious script template rejected at `Validate` without crashing (`NFR-022-02`, `NFR-022-03`).
    let mut evil_def = def;
    evil_def.body_template = json!({ "prompt": "eval(process.exit(1))" });
    let evil_report = engine
        .run_live_test(&evil_def, &secrets, "custom-v1", "Say hi")
        .await;
    assert!(!evil_report.ok);
    assert_eq!(evil_report.failing_step, Some(LiveTestStep::Validate));

    Ok(())
}

#[test]
fn tst_022_02_custom_adapter_export_strips_secrets_and_roundtrips()
-> Result<(), Box<dyn std::error::Error>> {
    let def_with_embedded_secrets = CustomAdapterDefinition {
        schema_version: 1,
        adapter_id: "shareable-kimi".into(),
        provider_id: "kimi".into(),
        display_name: "Shareable Kimi Adapter".into(),
        base_url: "https://api.moonshot.ai/v1/chat/completions?api_key=sk-proj-secretValue123456"
            .into(),
        method: "POST".into(),
        header_templates: BTreeMap::from([
            (
                "Authorization".into(),
                "Bearer sk-ant-secretHeaderToken999999".into(),
            ),
            ("X-Custom-Header".into(), "axion-test".into()),
        ]),
        body_template: json!({
            "model": "{{model}}",
            "token": "ghp_secretBodyToken1234567890",
            "messages": [{"role": "user", "content": "{{prompt}}"}]
        }),
        response_text_path: "choices.0.message.content".into(),
        stream_event_text_path: "choices.0.delta.content".into(),
        stream_done_sentinel: Some("[DONE]".into()),
        secret_ref: Some("axion.provider.custom.shareable-kimi".into()),
        timeout_ms: 10_000,
        docs_url: Some("https://platform.moonshot.ai/docs".into()),
    };

    let exported = def_with_embedded_secrets.export_json_redacted()?;
    assert!(exported.requires_secret_reentry);
    assert!(exported.stripped_secret_fields.len() >= 3);

    // Zero secrets present in exported JSON (`AC-022-02`, `NFR-022-01`).
    assert!(!exported.json.contains("sk-proj-secretValue123456"));
    assert!(!exported.json.contains("sk-ant-secretHeaderToken999999"));
    assert!(!exported.json.contains("ghp_secretBodyToken1234567890"));
    assert!(exported.json.contains("Bearer {{api_key}}"));

    // Import back -> equivalent secret-free adapter.
    let (imported, extra_stripped) =
        CustomAdapterDefinition::import_json_validated(&exported.json)?;
    assert!(extra_stripped.is_empty());
    assert_eq!(imported.adapter_id, "shareable-kimi");
    assert_eq!(imported.provider_id, "kimi");
    assert_eq!(imported.secret_ref, None);
    assert_eq!(
        imported
            .header_templates
            .get("Authorization")
            .map(String::as_str),
        Some("Bearer {{api_key}}")
    );

    Ok(())
}

#[test]
fn tst_022_03_broken_builtin_prefills_last_known_good_template()
-> Result<(), Box<dyn std::error::Error>> {
    let anthropic = prefill_wire_it_yourself("anthropic");
    assert!(!anthropic.used_closest_provider_fallback);
    assert_eq!(
        anthropic.definition.base_url,
        "https://api.anthropic.com/v1/messages"
    );
    assert_eq!(anthropic.definition.stream_event_text_path, "delta.text");
    assert!(anthropic.definition.validate().is_ok());

    let zai = prefill_wire_it_yourself("zai");
    assert!(!zai.used_closest_provider_fallback);
    assert!(zai.definition.base_url.contains("api.z.ai"));

    // REQ-022-03 §8 fallback: unknown provider starts from closest template & links docs.
    let unknown = prefill_wire_it_yourself("token-harbor");
    assert!(unknown.used_closest_provider_fallback);
    assert!(unknown.docs_url.starts_with("https://"));
    assert!(unknown.definition.validate().is_ok());

    Ok(())
}

#[tokio::test]
async fn tst_022_04_custom_adapter_persists_and_streams_across_restart()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let db_path = dir.path().join("f022-restart.redb");
    let secrets = MemorySecretStore::default();

    let sse_body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Persisted \"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Stream OK\"}}]}\n\n",
        "data: [DONE]\n\n"
    );
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        // Serve 2 sequential connections: pre-restart & post-restart.
        for _ in 0..2 {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut req_buf = [0u8; 4096];
                let _ = stream.read(&mut req_buf).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse_body}",
                    sse_body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        }
    });
    let url = format!("http://127.0.0.1:{}/v1/chat/completions", addr.port());

    let mut prefill = prefill_wire_it_yourself("kimi").definition;
    prefill.adapter_id = "my-custom-kimi".into();
    prefill.base_url = url;

    // Session 1: save custom adapter (API key goes ONLY to SecretStore, never redb) and stream.
    {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let saved = CustomAdapterEngine::save_adapter(
            &store,
            &secrets,
            prefill,
            Some("sk-custom-restart-key-123456"),
        )?;
        let engine = CustomAdapterEngine::new();
        let rep1 = engine
            .run_live_test(&saved, &secrets, "kimi-k2", "Ping 1")
            .await;
        assert!(rep1.ok);
        assert_eq!(rep1.streamed_text, "Persisted Stream OK");
    }

    // Confirm zero plaintext secret in redb database file (`NFR-022-01`).
    let raw_db = std::fs::read(&db_path)?;
    assert!(
        !raw_db
            .windows("sk-custom-restart-key-123456".len())
            .any(|w| w == b"sk-custom-restart-key-123456"),
        "custom adapter secret must never appear on disk in redb"
    );

    // Session 2 (simulated app restart): reopen redb, reload adapter, stream again (`AC-022-04`).
    {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let loaded = CustomAdapterEngine::load_adapter(&store, "my-custom-kimi")?
            .ok_or("custom adapter missing after restart")?;
        let engine = CustomAdapterEngine::new();
        let rep2 = engine
            .run_live_test(&loaded, &secrets, "kimi-k2", "Ping 2")
            .await;
        assert!(rep2.ok);
        assert_eq!(rep2.streamed_text, "Persisted Stream OK");
    }

    Ok(())
}
