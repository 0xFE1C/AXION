//! Integration tests for `T007`: Canonical AI IR, OS Keychain isolation (`INV-012`),
//! and OpenAI Chat Completions SSE streaming + error mapping.

use axion_providers::WireProtocol;
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderConfigInput, ProviderEndpoint, ToolSpec,
};
use axion_providers::keychain::{
    MemorySecretStore, SecretStore, canonical_secret_ref, save_provider_with_secret,
};
use axion_providers::openai_chat::{stream_openai_chat, test_openai_compatible_connection};
use axion_storage::AxionStore;
use axion_storage::schema::ReasoningEffort;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

async fn spawn_mock_http_server(
    raw_http_response: String,
) -> Result<(String, tokio::task::JoinHandle<()>), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            let mut req_buf = [0u8; 4096];
            let _ = socket.read(&mut req_buf).await;
            let _ = socket.write_all(raw_http_response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    Ok((format!("http://{addr}/v1"), handle))
}

#[test]
fn keychain_isolation_stores_zero_plaintext_secrets_in_redb()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let db_path = dir.path().join("providers.redb");
    let store = AxionStore::open_and_migrate(&db_path)?;
    let secrets = MemorySecretStore::default();

    let raw_secret = "sk-live-super-secret-token-987654321";
    let record = save_provider_with_secret(
        &store,
        &secrets,
        ProviderConfigInput {
            provider_id: "omniroute".to_string(),
            display_name: "OmniRoute".to_string(),
            is_builtin: false,
            enabled: true,
            base_url: "http://localhost:20128/v1/".to_string(),
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: Some(raw_secret.to_string()),
            custom_headers: BTreeMap::new(),
        },
    )?;

    assert_eq!(
        record.secret_ref.as_deref(),
        Some(canonical_secret_ref("omniroute").as_str())
    );
    assert_eq!(
        secrets.get_secret(&canonical_secret_ref("omniroute"))?,
        Some(raw_secret.to_string())
    );

    // Ensure raw secret bytes NEVER appear in the redb file on disk (INV-012).
    drop(store);
    let raw_db_bytes = fs::read(&db_path)?;
    assert!(
        !raw_db_bytes
            .windows(raw_secret.len())
            .any(|w| w == raw_secret.as_bytes()),
        "raw API key leaked into redb database file!"
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_streams_reasoning_text_tools_and_usage_losslessly()
-> Result<(), Box<dyn std::error::Error>> {
    let sse_body = concat!(
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"reasoning_content\":\"Checking graph...\"}}]}\n\n",
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hello \"}}]}\n\n",
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"AXION\"}}]}\n\n",
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"get_slice\",\"arguments\":\"{\\\"sym\\\"\"}}]}}]}\n\n",
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\":\\\"Foo\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[],\"usage\":{\"prompt_tokens\":120,\"completion_tokens\":45,\"completion_tokens_details\":{\"reasoning_tokens\":12}}}\n\n",
        "data: [DONE]\n\n"
    );
    let http = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );

    let (base_url, server) = spawn_mock_http_server(http).await?;
    let secrets = MemorySecretStore::default();
    secrets.set_secret("axion.provider.deepseek", "test-key")?;

    let endpoint = ProviderEndpoint {
        provider_id: "deepseek".to_string(),
        display_name: "DeepSeek".to_string(),
        base_url,
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: Some("axion.provider.deepseek".to_string()),
        custom_headers: BTreeMap::new(),
    };

    let req = CanonicalRequest {
        provider_id: "deepseek".to_string(),
        model_id: "deepseek-v4.1-flash".to_string(),
        system_prompt: Some("You are AXION.".to_string()),
        system_cache_control: false,
        previous_response_id: None,
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: "Say hi".to_string(),
            }],
            cache_breakpoint: false,
        }],
        tools: vec![ToolSpec {
            name: "get_slice".to_string(),
            description: "Fetch symbol slice".to_string(),
            input_schema: json!({"type":"object","properties":{"sym":{"type":"string"}}}),
        }],
        reasoning_effort: ReasoningEffort::High,
        reasoning_budget_tokens: None,
        max_output_tokens: Some(1024),
        temperature: Some(0.2),
        stream: true,
        background: false,
    };

    let client = reqwest::Client::new();
    let (tx, mut rx) = mpsc::channel(32);
    stream_openai_chat(&client, &endpoint, &secrets, &req, tx).await?;
    server.await?;

    let mut text = String::new();
    let mut reasoning = String::new();
    let mut tool_args = String::new();
    let mut saw_usage = false;
    let mut stop_reason = String::new();

    while let Some(item) = rx.recv().await {
        match item? {
            CanonicalStreamEvent::TextDelta(t) => text.push_str(&t),
            CanonicalStreamEvent::ReasoningDelta(r) => reasoning.push_str(&r),
            CanonicalStreamEvent::ToolCallArgsDelta {
                arguments_delta, ..
            } => tool_args.push_str(&arguments_delta),
            CanonicalStreamEvent::Usage(u) => {
                assert_eq!(u.input_tokens, 120);
                assert_eq!(u.output_tokens, 45);
                assert_eq!(u.reasoning_tokens, 12);
                saw_usage = true;
            }
            CanonicalStreamEvent::Completed { stop_reason: sr } => stop_reason = sr,
            _ => {}
        }
    }

    assert_eq!(reasoning, "Checking graph...");
    assert_eq!(text, "Hello AXION");
    assert_eq!(tool_args, "{\"sym\":\"Foo\"}");
    assert!(saw_usage);
    assert_eq!(stop_reason, "tool_calls");
    Ok(())
}

#[tokio::test]
async fn openai_chat_maps_401_and_429_and_discovers_models()
-> Result<(), Box<dyn std::error::Error>> {
    let client = reqwest::Client::new();
    let secrets = MemorySecretStore::default();

    // 1. HTTP 401 -> AXION_ERR_GW_AUTH (non-retryable)
    let body_401 = "{\"error\":\"invalid_api_key\"}";
    let (url_401, h1) = spawn_mock_http_server(format!(
        "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body_401.len(),
        body_401
    ))
    .await?;
    let ep_401 = ProviderEndpoint {
        provider_id: "openai".to_string(),
        display_name: "OpenAI".to_string(),
        base_url: url_401,
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: None,
        custom_headers: BTreeMap::new(),
    };
    let req = CanonicalRequest {
        provider_id: "openai".to_string(),
        model_id: "gpt-4o".to_string(),
        system_prompt: None,
        system_cache_control: false,
        previous_response_id: None,
        messages: vec![],
        tools: vec![],
        reasoning_effort: ReasoningEffort::Off,
        reasoning_budget_tokens: None,
        max_output_tokens: None,
        temperature: None,
        stream: true,
        background: false,
    };
    let (tx, _rx) = mpsc::channel(4);
    let err_401 = stream_openai_chat(&client, &ep_401, &secrets, &req, tx)
        .await
        .err()
        .ok_or("expected 401 error")?;
    h1.await?;
    assert_eq!(err_401.code(), "AXION_ERR_GW_AUTH");
    assert!(!err_401.is_retryable());

    // 2. HTTP 429 -> AXION_ERR_GW_RATE_LIMIT (retryable)
    let body_429 = "{\"error\":\"rate_limit_exceeded\"}";
    let (url_429, h2) = spawn_mock_http_server(format!(
        "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body_429.len(),
        body_429
    ))
    .await?;
    let mut ep_429 = ep_401.clone();
    ep_429.base_url = url_429;
    let (tx2, _rx2) = mpsc::channel(4);
    let err_429 = stream_openai_chat(&client, &ep_429, &secrets, &req, tx2)
        .await
        .err()
        .ok_or("expected 429 error")?;
    h2.await?;
    assert_eq!(err_429.code(), "AXION_ERR_GW_RATE_LIMIT");
    assert!(err_429.is_retryable());

    // 3. Test connection model discovery
    let models_body = "{\"data\":[{\"id\":\"deepseek-v4.1-flash\"},{\"id\":\"qwen3-coder\"}]}";
    let (url_models, h3) = spawn_mock_http_server(format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        models_body.len(),
        models_body
    ))
    .await?;
    let mut ep_models = ep_401;
    ep_models.base_url = url_models;
    let probe = test_openai_compatible_connection(&client, &ep_models, &secrets).await;
    h3.await?;
    assert!(probe.ok);
    assert_eq!(
        probe.discovered_models,
        vec!["deepseek-v4.1-flash".to_string(), "qwen3-coder".to_string()]
    );
    Ok(())
}
