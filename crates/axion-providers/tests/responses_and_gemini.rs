//! Integration tests for `T009`: OpenAI Responses stateful/background polling adapter
//! and Google Gemini Native SSE adapter.

use axion_providers::WireProtocol;
use axion_providers::gemini::{build_gemini_payload, stream_gemini_native};
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint, ToolSpec,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore};
use axion_providers::openai_responses::{build_openai_responses_payload, invoke_openai_responses};
use axion_storage::schema::ReasoningEffort;
use serde_json::json;
use std::collections::BTreeMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

#[tokio::test]
async fn responses_and_gemini_adapters_preserve_protocol_native_features()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. OpenAI Responses: previous_response_id + background = true polling until completed.
    let resp_req = CanonicalRequest {
        provider_id: "openai".to_string(),
        model_id: "o3".to_string(),
        system_prompt: Some("Be precise.".to_string()),
        system_cache_control: false,
        previous_response_id: Some("resp_prev_001".to_string()),
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: "Verify blast radius.".to_string(),
            }],
            cache_breakpoint: false,
        }],
        tools: vec![],
        reasoning_effort: ReasoningEffort::High,
        reasoning_budget_tokens: None,
        max_output_tokens: Some(4096),
        temperature: None,
        stream: true,
        background: true,
    };

    let wire_resp = build_openai_responses_payload(&resp_req);
    assert_eq!(wire_resp["previous_response_id"], "resp_prev_001");
    assert_eq!(wire_resp["background"], true);
    assert_eq!(wire_resp["reasoning"]["effort"], "high");

    // Local two-request mock server: POST returns in_progress, GET poll returns completed.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server = tokio::spawn(async move {
        let first_body = "{\"id\":\"resp_new_99\",\"status\":\"in_progress\",\"output\":[]}";
        let second_body = "{\"id\":\"resp_new_99\",\"status\":\"completed\",\"output\":[{\"type\":\"reasoning\",\"summary\":[{\"type\":\"summary_text\",\"text\":\"Checked 4 callers\"}]},{\"type\":\"message\",\"content\":[{\"type\":\"output_text\",\"text\":\"Safe to refactor.\"}]}],\"usage\":{\"input_tokens\":80,\"output_tokens\":25,\"output_tokens_details\":{\"reasoning_tokens\":10}}}";

        for (i, body) in [first_body, second_body].iter().enumerate() {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&buf[..n]);
                if i == 0 {
                    assert!(req_str.starts_with("POST /v1/responses "));
                } else {
                    assert!(req_str.starts_with("GET /v1/responses/resp_new_99 "));
                }
                let http = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(http.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        }
    });

    let secrets = MemorySecretStore::default();
    secrets.set_secret("axion.provider.openai", "oai-test-key")?;
    let ep_resp = ProviderEndpoint {
        provider_id: "openai".to_string(),
        display_name: "OpenAI".to_string(),
        base_url: format!("http://{addr}/v1"),
        protocol: WireProtocol::OpenAiResponses,
        secret_ref: Some("axion.provider.openai".to_string()),
        custom_headers: BTreeMap::new(),
    };

    let client = reqwest::Client::new();
    let (tx, mut rx) = mpsc::channel(16);
    invoke_openai_responses(&client, &ep_resp, &secrets, &resp_req, tx).await?;
    server.await?;

    let mut resp_id = String::new();
    let mut summary = String::new();
    let mut output_text = String::new();
    while let Some(evt) = rx.recv().await {
        match evt? {
            CanonicalStreamEvent::ResponseId(id) => resp_id = id,
            CanonicalStreamEvent::ReasoningDelta(r) => summary.push_str(&r),
            CanonicalStreamEvent::TextDelta(t) => output_text.push_str(&t),
            _ => {}
        }
    }
    assert_eq!(resp_id, "resp_new_99");
    assert_eq!(summary, "Checked 4 callers");
    assert_eq!(output_text, "Safe to refactor.");

    // 2. Google Gemini Native: systemInstruction, functionDeclarations, thinkingConfig, SSE stream.
    let gem_req = CanonicalRequest {
        provider_id: "google".to_string(),
        model_id: "gemini-2.5-pro".to_string(),
        system_prompt: Some("You are AXION Researcher.".to_string()),
        system_cache_control: false,
        previous_response_id: None,
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: "Cite BibTeX entries".to_string(),
            }],
            cache_breakpoint: false,
        }],
        tools: vec![ToolSpec {
            name: "office_compile".to_string(),
            description: "Compile Typst/LaTeX".to_string(),
            input_schema: json!({"type":"object","properties":{"file":{"type":"string"}}}),
        }],
        reasoning_effort: ReasoningEffort::Medium,
        reasoning_budget_tokens: Some(2048),
        max_output_tokens: Some(4096),
        temperature: Some(0.3),
        stream: true,
        background: false,
    };

    let wire_gem = build_gemini_payload(&gem_req);
    assert_eq!(
        wire_gem["systemInstruction"]["parts"][0]["text"],
        "You are AXION Researcher."
    );
    assert_eq!(
        wire_gem["tools"][0]["functionDeclarations"][0]["name"],
        "office_compile"
    );
    assert_eq!(
        wire_gem["generationConfig"]["thinkingConfig"]["thinkingBudget"],
        2048
    );

    let gem_sse = concat!(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Checking BibTeX...\",\"thought\":true}]}}]}\n\n",
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Compiled cleanly.\"},{\"functionCall\":{\"name\":\"office_compile\",\"args\":{\"file\":\"paper.tex\"}}}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":90,\"candidatesTokenCount\":30,\"thoughtsTokenCount\":14}}\n\n"
    );
    let gem_http = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        gem_sse.len(),
        gem_sse
    );

    let gem_listener = TcpListener::bind("127.0.0.1:0").await?;
    let gem_addr = gem_listener.local_addr()?;
    let gem_server = tokio::spawn(async move {
        if let Ok((mut sock, _)) = gem_listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req_line = String::from_utf8_lossy(&buf[..n]);
            assert!(
                req_line.contains("/v1beta/models/gemini-2.5-pro:streamGenerateContent?alt=sse")
            );
            let _ = sock.write_all(gem_http.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });

    secrets.set_secret("axion.provider.google", "gem-key-123")?;
    let ep_gem = ProviderEndpoint {
        provider_id: "google".to_string(),
        display_name: "Google Gemini".to_string(),
        base_url: format!("http://{gem_addr}"),
        protocol: WireProtocol::GoogleGeminiNative,
        secret_ref: Some("axion.provider.google".to_string()),
        custom_headers: BTreeMap::new(),
    };

    let (tx2, mut rx2) = mpsc::channel(16);
    stream_gemini_native(&client, &ep_gem, &secrets, &gem_req, tx2).await?;
    gem_server.await?;

    let mut gem_thought = String::new();
    let mut gem_text = String::new();
    let mut gem_tool = String::new();
    while let Some(evt) = rx2.recv().await {
        match evt? {
            CanonicalStreamEvent::ReasoningDelta(r) => gem_thought.push_str(&r),
            CanonicalStreamEvent::TextDelta(t) => gem_text.push_str(&t),
            CanonicalStreamEvent::ToolCallStart { tool_name, .. } => gem_tool = tool_name,
            _ => {}
        }
    }
    assert_eq!(gem_thought, "Checking BibTeX...");
    assert_eq!(gem_text, "Compiled cleanly.");
    assert_eq!(gem_tool, "office_compile");
    Ok(())
}
