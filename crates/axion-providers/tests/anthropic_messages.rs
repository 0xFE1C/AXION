//! Integration tests for `T008`: Anthropic Messages wire adapter (`/v1/messages`,
//! extended thinking + signatures, ephemeral `cache_control`, and `tool_use` blocks).

use axion_providers::WireProtocol;
use axion_providers::anthropic::{
    ANTHROPIC_VERSION, build_anthropic_payload, stream_anthropic_messages,
};
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint, ToolSpec,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore};
use axion_storage::schema::ReasoningEffort;
use serde_json::json;
use std::collections::BTreeMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};

#[tokio::test]
async fn anthropic_messages_emits_headers_thinking_cache_control_and_parses_sse()
-> Result<(), Box<dyn std::error::Error>> {
    let req = CanonicalRequest {
        provider_id: "anthropic".to_string(),
        model_id: "claude-sonnet-4-5".to_string(),
        system_prompt: Some("Follow AXION AGENTS.md.".to_string()),
        system_cache_control: true,
        previous_response_id: None,
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: "Audit schema.rs".to_string(),
            }],
            cache_breakpoint: true,
        }],
        tools: vec![ToolSpec {
            name: "read_file".to_string(),
            description: "Read a file".to_string(),
            input_schema: json!({"type":"object","properties":{"path":{"type":"string"}}}),
        }],
        reasoning_effort: ReasoningEffort::High,
        reasoning_budget_tokens: Some(4096),
        max_output_tokens: Some(8192),
        temperature: None,
        stream: true,
        background: false,
    };

    // Verify exact wire payload contract.
    let payload = build_anthropic_payload(&req);
    assert_eq!(payload["thinking"]["type"], "enabled");
    assert_eq!(payload["thinking"]["budget_tokens"], 4096);
    assert_eq!(payload["system"][0]["cache_control"]["type"], "ephemeral");
    assert_eq!(
        payload["messages"][0]["content"][0]["cache_control"]["type"],
        "ephemeral"
    );

    // Mock Anthropic /v1/messages SSE stream capturing incoming HTTP headers.
    let sse = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_01\",\"usage\":{\"input_tokens\":300,\"cache_read_input_tokens\":250,\"cache_creation_input_tokens\":50}}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Analyzing redb tables...\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"sig_abc123\"}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Schema verified.\"}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"read_file\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\\\"schema.rs\\\"}\"}}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":88}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n"
    );
    let http = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        sse.len(),
        sse
    );

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let (hdr_tx, hdr_rx) = oneshot::channel::<String>();
    let server = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let _ = hdr_tx.send(String::from_utf8_lossy(&buf[..n]).to_string());
            let _ = sock.write_all(http.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });

    let secrets = MemorySecretStore::default();
    secrets.set_secret("axion.provider.anthropic", "ant-secret-xyz")?;
    let endpoint = ProviderEndpoint {
        provider_id: "anthropic".to_string(),
        display_name: "Anthropic".to_string(),
        base_url: format!("http://{addr}"),
        protocol: WireProtocol::AnthropicMessages,
        secret_ref: Some("axion.provider.anthropic".to_string()),
        custom_headers: BTreeMap::new(),
    };

    let client = reqwest::Client::new();
    let (tx, mut rx) = mpsc::channel(32);
    stream_anthropic_messages(&client, &endpoint, &secrets, &req, tx).await?;
    server.await?;

    let raw_req = hdr_rx.await?;
    assert!(raw_req.contains(&format!("anthropic-version: {ANTHROPIC_VERSION}")));
    assert!(raw_req.contains("x-api-key: ant-secret-xyz"));

    let mut thinking = String::new();
    let mut sig = String::new();
    let mut text = String::new();
    let mut tool_args = String::new();
    let mut cache_read = 0u32;

    while let Some(evt) = rx.recv().await {
        match evt? {
            CanonicalStreamEvent::ReasoningDelta(t) => thinking.push_str(&t),
            CanonicalStreamEvent::ThinkingSignature(s) => sig.push_str(&s),
            CanonicalStreamEvent::TextDelta(t) => text.push_str(&t),
            CanonicalStreamEvent::ToolCallArgsDelta {
                arguments_delta, ..
            } => tool_args.push_str(&arguments_delta),
            CanonicalStreamEvent::Usage(u) => {
                cache_read = u.cache_read_tokens;
                assert_eq!(u.output_tokens, 88);
            }
            _ => {}
        }
    }

    assert_eq!(thinking, "Analyzing redb tables...");
    assert_eq!(sig, "sig_abc123");
    assert_eq!(text, "Schema verified.");
    assert_eq!(tool_args, "{\"path\":\"schema.rs\"}");
    assert_eq!(cache_read, 250);
    Ok(())
}
