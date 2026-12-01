//! Feature 004 (`004-provider-gateway`) acceptance test suite (`AC-004-01`, `AC-004-02`,
//! `AC-004-04`, `AC-004-05`, `AC-004-06`, `AC-004-09`, `AC-004-10`, `NFR-004-01`..`04`).

use axion_providers::WireProtocol;
use axion_providers::accounting::{
    CostEstimate, FallbackProfile, FallbackTarget, RetryPolicy, SessionUsageMeter,
};
use axion_providers::anthropic::build_anthropic_payload;
use axion_providers::capabilities::{
    ModelCapabilities, resolve_model_capabilities, validate_request_capabilities,
};
use axion_providers::gateway::AiGateway;
use axion_providers::gemini::build_gemini_payload;
use axion_providers::handoff::adapt_messages_for_target;
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint, ToolSpec, UsageMetrics,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore};
use axion_providers::mock::DeterministicMockProvider;
use axion_providers::openai_chat::{build_openai_chat_payload, parse_openai_chat_frame};
use axion_providers::openai_responses::build_openai_responses_payload;
use axion_storage::schema::ReasoningEffort;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

async fn spawn_http_server(
    handler: impl Fn(String, usize) -> String + Send + Sync + 'static,
) -> Result<(String, tokio::task::JoinHandle<()>), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let handler = Arc::new(handler);
    let counter = Arc::new(AtomicUsize::new(0));

    let handle = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let h = handler.clone();
            let c = counter.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&buf[..n]).to_string();
                let seq = c.fetch_add(1, Ordering::SeqCst);
                let resp = h(req_str, seq);
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });

    Ok((format!("http://{addr}"), handle))
}

fn sse_http_response(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

fn sample_request(provider_id: &str, model_id: &str) -> CanonicalRequest {
    CanonicalRequest {
        provider_id: provider_id.to_string(),
        model_id: model_id.to_string(),
        system_prompt: Some("You are AXION.".to_string()),
        system_cache_control: false,
        previous_response_id: None,
        messages: vec![CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text {
                text: "Ping provider".to_string(),
            }],
            cache_breakpoint: false,
        }],
        tools: vec![],
        reasoning_effort: ReasoningEffort::Off,
        reasoning_budget_tokens: None,
        max_output_tokens: Some(128),
        temperature: Some(0.2),
        stream: true,
        background: false,
    }
}

async fn collect_text(
    mut rx: mpsc::Receiver<Result<CanonicalStreamEvent, axion_providers::ProviderError>>,
) -> Result<(String, UsageMetrics), axion_providers::ProviderError> {
    let mut text = String::new();
    let mut usage = UsageMetrics::default();
    while let Some(item) = rx.recv().await {
        match item? {
            CanonicalStreamEvent::TextDelta(t) => text.push_str(&t),
            CanonicalStreamEvent::Usage(u) => usage = u,
            _ => {}
        }
    }
    Ok((text, usage))
}

#[tokio::test]
async fn tst_004_01_all_supported_providers_and_custom_relay_stream_through_one_interface()
-> Result<(), Box<dyn std::error::Error>> {
    let seen_relay_header = Arc::new(AtomicUsize::new(0));
    let relay_flag = seen_relay_header.clone();

    let (base_url, server) = spawn_http_server(move |raw_req, _seq| {
        if raw_req
            .to_ascii_lowercase()
            .contains("x-axion-relay: custom-ok")
        {
            relay_flag.fetch_add(1, Ordering::SeqCst);
        }
        let first_line = raw_req.lines().next().unwrap_or("");
        if first_line.contains("/chat/completions") {
            let sse = concat!(
                "data: {\"id\":\"cmpl-1\",\"choices\":[{\"delta\":{\"content\":\"chat-ok\"},\"finish_reason\":\"stop\"}]}\n\n",
                "data: {\"id\":\"cmpl-1\",\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5}}\n\n",
                "data: [DONE]\n\n"
            );
            sse_http_response(sse)
        } else if first_line.contains("/responses") {
            let sse = concat!(
                "event: response.created\n",
                "data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp-1\"}}\n\n",
                "event: response.output_text.delta\n",
                "data: {\"type\":\"response.output_text.delta\",\"delta\":\"responses-ok\"}\n\n",
                "event: response.completed\n",
                "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp-1\",\"status\":\"completed\",\"usage\":{\"input_tokens\":12,\"output_tokens\":6}}}\n\n"
            );
            sse_http_response(sse)
        } else if first_line.contains("/v1/messages") {
            let sse = concat!(
                "event: message_start\n",
                "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg-1\",\"usage\":{\"input_tokens\":14}}}\n\n",
                "event: content_block_delta\n",
                "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"anthropic-ok\"}}\n\n",
                "event: message_delta\n",
                "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":7}}\n\n",
                "event: message_stop\n",
                "data: {\"type\":\"message_stop\"}\n\n"
            );
            sse_http_response(sse)
        } else if first_line.contains(":streamGenerateContent") {
            let sse = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"gemini-ok\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":16,\"candidatesTokenCount\":8}}\n\n";
            sse_http_response(sse)
        } else {
            "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found"
                .to_string()
        }
    })
    .await?;

    let secrets = Arc::new(MemorySecretStore::default());
    secrets.set_secret("axion:test:key", "dummy-test-key")?;
    let gateway = AiGateway::new(secrets)?;

    let mut relay_headers = BTreeMap::new();
    relay_headers.insert("x-axion-relay".to_string(), "custom-ok".to_string());

    let cases = [
        (
            ProviderEndpoint {
                provider_id: "openai-chat".to_string(),
                display_name: "OpenAI Chat".to_string(),
                base_url: format!("{base_url}/v1"),
                protocol: WireProtocol::OpenAiChatCompletions,
                secret_ref: Some("axion:test:key".to_string()),
                custom_headers: BTreeMap::new(),
            },
            "gpt-4o",
            "chat-ok",
        ),
        (
            ProviderEndpoint {
                provider_id: "openai-responses".to_string(),
                display_name: "OpenAI Responses".to_string(),
                base_url: format!("{base_url}/v1"),
                protocol: WireProtocol::OpenAiResponses,
                secret_ref: Some("axion:test:key".to_string()),
                custom_headers: BTreeMap::new(),
            },
            "gpt-5.4",
            "responses-ok",
        ),
        (
            ProviderEndpoint {
                provider_id: "anthropic".to_string(),
                display_name: "Anthropic".to_string(),
                base_url: base_url.clone(),
                protocol: WireProtocol::AnthropicMessages,
                secret_ref: Some("axion:test:key".to_string()),
                custom_headers: BTreeMap::new(),
            },
            "claude-sonnet-4-5",
            "anthropic-ok",
        ),
        (
            ProviderEndpoint {
                provider_id: "google".to_string(),
                display_name: "Gemini".to_string(),
                base_url: base_url.clone(),
                protocol: WireProtocol::GoogleGeminiNative,
                secret_ref: Some("axion:test:key".to_string()),
                custom_headers: BTreeMap::new(),
            },
            "gemini-2.5-pro",
            "gemini-ok",
        ),
        (
            ProviderEndpoint {
                provider_id: "ollama".to_string(),
                display_name: "Ollama Local".to_string(),
                base_url: format!("{base_url}/v1"),
                protocol: WireProtocol::OpenAiChatCompletions,
                secret_ref: None, // Local Ollama needs no API key.
                custom_headers: BTreeMap::new(),
            },
            "qwen2.5-coder",
            "chat-ok",
        ),
        (
            ProviderEndpoint {
                provider_id: "custom-relay".to_string(),
                display_name: "Custom Relay".to_string(),
                base_url: format!("{base_url}/relay/v1"),
                protocol: WireProtocol::OpenAiChatCompletions,
                secret_ref: Some("axion:test:key".to_string()),
                custom_headers: relay_headers,
            },
            "gpt-4o",
            "chat-ok",
        ),
    ];

    for (endpoint, model, expected_text) in cases {
        let req = sample_request(&endpoint.provider_id, model);
        let (tx, rx) = mpsc::channel(32);
        gateway.stream_request(&endpoint, &req, tx).await?;
        let (text, usage) = collect_text(rx).await?;
        assert_eq!(text, expected_text, "mismatch for {}", endpoint.provider_id);
        assert!(usage.input_tokens > 0 && usage.output_tokens > 0);
    }

    assert_eq!(
        seen_relay_header.load(Ordering::SeqCst),
        1,
        "custom relay header was not forwarded"
    );
    server.abort();
    Ok(())
}

#[test]
fn tst_004_02_model_capabilities_and_chip_rendering_with_unknown_fallback() {
    let claude = resolve_model_capabilities("claude-sonnet-4-5", None);
    assert!(claude.known);
    assert!(claude.tools && claude.vision && claude.reasoning_effort_supported && claude.caching);
    let claude_chip =
        claude.chip_view(WireProtocol::AnthropicMessages, ReasoningEffort::High, true);
    assert!(!claude_chip.is_unknown);
    assert!(!claude_chip.needs_test_action);
    assert!(claude_chip.badges.contains(&"200k".to_string()));
    assert!(claude_chip.badges.contains(&"Tools".to_string()));
    assert!(claude_chip.badges.contains(&"Vision".to_string()));
    assert!(claude_chip.badges.contains(&"Reasoning".to_string()));
    assert!(claude_chip.tool_effort_unavailable_reason.is_none());

    // Blocked path (REQ-004-02): unknown model displays "unknown" with test action, no false badges.
    let unknown = resolve_model_capabilities("custom-unregistered-model-v9", None);
    assert!(!unknown.known);
    assert!(!unknown.tools && !unknown.vision && !unknown.reasoning_effort_supported);
    let unknown_chip = unknown.chip_view(
        WireProtocol::OpenAiChatCompletions,
        ReasoningEffort::Off,
        false,
    );
    assert!(unknown_chip.is_unknown);
    assert!(unknown_chip.needs_test_action);
    assert_eq!(unknown_chip.badges, vec!["unknown".to_string()]);

    // Discovered metadata overrides unknown default cleanly.
    let discovered = ModelCapabilities {
        model_id: "custom-unregistered-model-v9".to_string(),
        known: true,
        tools: true,
        vision: false,
        reasoning_effort_supported: false,
        context_window: Some(64_000),
        caching: false,
        streaming: true,
        chat_completions_tools_require_none_reasoning: false,
        pricing: None,
    };
    let resolved = resolve_model_capabilities("custom-unregistered-model-v9", Some(&discovered));
    let chip = resolved.chip_view(
        WireProtocol::OpenAiChatCompletions,
        ReasoningEffort::Off,
        true,
    );
    assert!(!chip.is_unknown);
    assert!(chip.badges.contains(&"64k".to_string()));
    assert!(chip.badges.contains(&"Tools".to_string()));
    assert!(!chip.badges.contains(&"Vision".to_string()));
}

#[tokio::test]
async fn tst_004_04_usage_cost_meters_retry_after_backoff_and_fallback_profile()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Token & USD cost accounting + unknown cost fallback (REQ-004-04).
    let mut meter = SessionUsageMeter::default();
    let claude_caps = resolve_model_capabilities("claude-sonnet-4-5", None);
    let cost_1 = meter.record_turn(
        "anthropic",
        "claude-sonnet-4-5",
        UsageMetrics {
            input_tokens: 1_000_000,
            output_tokens: 100_000,
            cache_read_tokens: 500_000,
            cache_creation_tokens: 0,
            reasoning_tokens: 0,
        },
        claude_caps.pricing.as_ref(),
    );
    match cost_1 {
        CostEstimate::Known { usd } => {
            // 0.5M uncached input ($1.50) + 0.5M cache read ($0.15) + 0.1M output ($1.50) = $3.15
            assert!((usd - 3.15).abs() < 1e-6, "unexpected cost {usd}");
            assert_eq!(cost_1.display_label(), "$3.1500");
        }
        CostEstimate::Unknown => return Err("expected known cost for claude-sonnet-4-5".into()),
    }
    assert_eq!(meter.total_cost().display_label(), "$3.1500");

    let local_caps = resolve_model_capabilities("qwen2.5-coder", None);
    let cost_2 = meter.record_turn(
        "ollama",
        "qwen2.5-coder",
        UsageMetrics {
            input_tokens: 4_000,
            output_tokens: 1_000,
            cache_read_tokens: 0,
            cache_creation_tokens: 0,
            reasoning_tokens: 0,
        },
        local_caps.pricing.as_ref(),
    );
    assert_eq!(cost_2, CostEstimate::Unknown);
    assert_eq!(cost_2.display_label(), "cost unknown");
    assert_eq!(meter.total_cost(), CostEstimate::Unknown);
    assert_eq!(meter.total_input_tokens, 1_004_000);
    assert_eq!(meter.total_output_tokens, 101_000);

    // 2. Live loopback 429 Retry-After backoff + automatic FallbackProfile failover.
    let (primary_url, primary_srv) = spawn_http_server(|_req, seq| {
        if seq == 0 {
            "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0.04\r\nContent-Length: 10\r\nConnection: close\r\n\r\nrate limit".to_string()
        } else {
            "HTTP/1.1 529 Overloaded\r\nContent-Length: 10\r\nConnection: close\r\n\r\noverloaded".to_string()
        }
    })
    .await?;

    let (fallback_url, fallback_srv) = spawn_http_server(|_req, _seq| {
        let sse = concat!(
            "data: {\"id\":\"fb-1\",\"choices\":[{\"delta\":{\"content\":\"served-by-fallback\"},\"finish_reason\":\"stop\"}]}\n\n",
            "data: {\"id\":\"fb-1\",\"choices\":[],\"usage\":{\"prompt_tokens\":25,\"completion_tokens\":9}}\n\n",
            "data: [DONE]\n\n"
        );
        sse_http_response(sse)
    })
    .await?;

    let gateway = AiGateway::new(Arc::new(MemorySecretStore::default()))?;
    let profile = FallbackProfile {
        name: "default-resilient".to_string(),
        targets: vec![
            FallbackTarget {
                endpoint: ProviderEndpoint {
                    provider_id: "primary-openai".to_string(),
                    display_name: "Primary".to_string(),
                    base_url: format!("{primary_url}/v1"),
                    protocol: WireProtocol::OpenAiChatCompletions,
                    secret_ref: None,
                    custom_headers: BTreeMap::new(),
                },
                model_id: "gpt-4o".to_string(),
            },
            FallbackTarget {
                endpoint: ProviderEndpoint {
                    provider_id: "fallback-ollama".to_string(),
                    display_name: "Fallback".to_string(),
                    base_url: format!("{fallback_url}/v1"),
                    protocol: WireProtocol::OpenAiChatCompletions,
                    secret_ref: None,
                    custom_headers: BTreeMap::new(),
                },
                model_id: "qwen2.5-coder".to_string(),
            },
        ],
    };

    let policy = RetryPolicy {
        max_retries: 1,
        base_backoff_ms: 15,
        max_backoff_ms: 500,
    };
    let (tx, rx) = mpsc::channel(32);
    let started = Instant::now();
    let summary = gateway
        .stream_with_retry_and_fallback(
            &profile,
            &sample_request("primary-openai", "gpt-4o"),
            policy,
            tx,
        )
        .await?;
    let elapsed_ms = started.elapsed().as_millis();

    let (text, _usage) = collect_text(rx).await?;
    assert_eq!(text, "served-by-fallback");
    assert!(summary.fallback_used);
    assert_eq!(summary.served_by_provider_id, "fallback-ollama");
    assert_eq!(summary.total_attempts, 3); // 2 primary attempts (429 + 529) + 1 fallback success
    assert_eq!(summary.observed_retry_after_ms, vec![40]);
    assert!(
        summary.observed_delays_ms.iter().any(|&d| d >= 40),
        "expected Retry-After delay >= 40ms, got {:?}",
        summary.observed_delays_ms
    );
    assert!(
        elapsed_ms >= 35,
        "expected real Retry-After wait >= 35ms, elapsed={elapsed_ms}ms"
    );

    meter.record_rate_limit(summary.observed_retry_after_ms.first().copied());
    assert_eq!(meter.rate_limit_hits, 1);
    assert_eq!(meter.last_retry_after_ms, Some(40));

    primary_srv.abort();
    fallback_srv.abort();
    Ok(())
}

#[test]
fn tst_004_05_mid_session_model_switch_preserves_transcript_and_marks_lossy_conversions() {
    let original = vec![
        CanonicalMessage {
            role: MessageRole::User,
            parts: vec![
                ContentPart::Text {
                    text: "Inspect this screenshot".to_string(),
                },
                ContentPart::ImageBase64 {
                    mime_type: "image/png".to_string(),
                    data_base64: "iVBORw0KGgo=".to_string(),
                },
            ],
            cache_breakpoint: true,
        },
        CanonicalMessage {
            role: MessageRole::Assistant,
            parts: vec![
                ContentPart::Thinking {
                    text: "Checking layout spacing before calling tool".to_string(),
                    signature: Some("sig_abc123".to_string()),
                },
                ContentPart::ToolCall {
                    tool_call_id: "call_42".to_string(),
                    tool_name: "read_file".to_string(),
                    arguments_json: "{\"path\":\"ui/theme.slint\"}".to_string(),
                },
                ContentPart::Opaque {
                    provider_tag: "anthropic".to_string(),
                    payload_json: "{\"redacted_thinking\":\"xyz\"}".to_string(),
                },
            ],
            cache_breakpoint: false,
        },
        CanonicalMessage {
            role: MessageRole::Tool,
            parts: vec![ContentPart::ToolResult {
                tool_call_id: "call_42".to_string(),
                tool_name: "read_file".to_string(),
                content: "theme.slint ok".to_string(),
                is_error: false,
            }],
            cache_breakpoint: false,
        },
    ];
    let snapshot_before = original.clone();

    // Switch mid-session from Anthropic to a local text+tools model lacking vision & reasoning.
    let target_caps = resolve_model_capabilities("qwen2.5-coder", None);
    let outcome = adapt_messages_for_target(&original, "ollama", &target_caps);

    // Original transcript must be 100% untouched.
    assert_eq!(original, snapshot_before);
    assert_eq!(outcome.adapted_messages.len(), original.len());

    // Tool call and tool result survive intact across the switch.
    assert!(outcome.adapted_messages[1].parts.iter().any(|p| matches!(
        p,
        ContentPart::ToolCall { tool_call_id, tool_name, .. }
        if tool_call_id == "call_42" && tool_name == "read_file"
    )));
    assert!(outcome.adapted_messages[2].parts.iter().any(|p| matches!(
        p,
        ContentPart::ToolResult { tool_call_id, content, .. }
        if tool_call_id == "call_42" && content == "theme.slint ok"
    )));

    // Image, thinking, and opaque parts are explicitly marked inline and recorded.
    assert_eq!(outcome.conversions.len(), 3);
    let kinds: Vec<&str> = outcome
        .conversions
        .iter()
        .map(|c| c.part_kind.as_str())
        .collect();
    assert_eq!(kinds, vec!["image_base64", "thinking", "opaque"]);
    assert!(!outcome.summarized_handoff_recommended);

    // Blocked path (REQ-004-05): target model with tiny context window offers summarized handoff.
    let mut tiny_caps = target_caps;
    tiny_caps.context_window = Some(32);
    let overflow = adapt_messages_for_target(&original, "ollama", &tiny_caps);
    assert!(overflow.summarized_handoff_recommended);
    assert!(
        overflow
            .summarized_handoff_preview
            .as_deref()
            .is_some_and(|s| s.contains("original transcript preserved intact"))
    );
}

#[test]
fn tst_004_06_canonical_model_survives_provider_swaps_without_rebuild_or_leakage()
-> Result<(), Box<dyn std::error::Error>> {
    let canonical_req = CanonicalRequest {
        provider_id: "canonical".to_string(),
        model_id: "claude-sonnet-4-5".to_string(),
        system_prompt: Some("Canonical system prompt".to_string()),
        system_cache_control: true,
        previous_response_id: None,
        messages: vec![
            CanonicalMessage {
                role: MessageRole::User,
                parts: vec![ContentPart::Text {
                    text: "Analyze Cargo.toml".to_string(),
                }],
                cache_breakpoint: false,
            },
            CanonicalMessage {
                role: MessageRole::Assistant,
                parts: vec![
                    ContentPart::Thinking {
                        text: "Checking workspace members".to_string(),
                        signature: Some("sig_1".to_string()),
                    },
                    ContentPart::ToolCall {
                        tool_call_id: "call_1".to_string(),
                        tool_name: "read_file".to_string(),
                        arguments_json: "{\"path\":\"Cargo.toml\"}".to_string(),
                    },
                    ContentPart::Opaque {
                        provider_tag: "gemini".to_string(),
                        payload_json: "{\"thoughtSignature\":\"ts_1\"}".to_string(),
                    },
                ],
                cache_breakpoint: false,
            },
            CanonicalMessage {
                role: MessageRole::Tool,
                parts: vec![ContentPart::ToolResult {
                    tool_call_id: "call_1".to_string(),
                    tool_name: "read_file".to_string(),
                    content: "[workspace]".to_string(),
                    is_error: false,
                }],
                cache_breakpoint: false,
            },
        ],
        tools: vec![ToolSpec {
            name: "read_file".to_string(),
            description: "Read a workspace file".to_string(),
            input_schema: json!({"type": "object", "properties": {"path": {"type": "string"}}}),
        }],
        reasoning_effort: ReasoningEffort::Medium,
        reasoning_budget_tokens: None,
        max_output_tokens: Some(1024),
        temperature: None,
        stream: true,
        background: false,
    };

    // Every wire adapter serializes the exact same canonical transcript without rebuilding it.
    let p_chat = build_openai_chat_payload(&canonical_req);
    let p_resp = build_openai_responses_payload(&canonical_req);
    let p_ant = build_anthropic_payload(&canonical_req);
    let p_gem = build_gemini_payload(&canonical_req);

    assert!(p_chat.to_string().contains("call_1"));
    assert!(p_resp.to_string().contains("function_call_output"));
    assert!(p_ant.to_string().contains("tool_result"));
    assert!(p_gem.to_string().contains("functionResponse"));

    // NFR-004-01: Stream normalization adds < 5 ms per event (measure 1,000 frames).
    let frame =
        "{\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"tok\"},\"finish_reason\":null}]}";
    let mut stop = String::from("stop");
    let started = Instant::now();
    for _ in 0..1_000 {
        let evs = parse_openai_chat_frame(frame, &mut stop)?;
        assert_eq!(evs.len(), 2); // ResponseId + TextDelta
    }
    let avg_ms = started.elapsed().as_secs_f64() * 1000.0 / 2_000.0;
    println!("NFR-004-01 stream normalization overhead: {avg_ms:.5} ms/event (budget < 5.0 ms)");
    assert!(
        avg_ms < 5.0,
        "NFR-004-01 violated: avg normalization {avg_ms:.4} ms >= 5.0 ms"
    );
    Ok(())
}

#[tokio::test]
async fn tst_004_09_deterministic_mock_provider_completes_e2e_tool_call_turn()
-> Result<(), Box<dyn std::error::Error>> {
    let endpoint = ProviderEndpoint {
        provider_id: "mock".to_string(),
        display_name: "Deterministic Mock".to_string(),
        base_url: "mock://local".to_string(),
        protocol: WireProtocol::OpenAiResponses,
        secret_ref: None,
        custom_headers: BTreeMap::new(),
    };
    let req = sample_request("mock", "gpt-5.4");

    let run_once = || async {
        let mock = DeterministicMockProvider::with_turns(vec![
            DeterministicMockProvider::standard_tool_call_turn(
                "read_file",
                "{\"path\":\"Cargo.toml\"}",
                "Inspecting Cargo.toml...",
            ),
        ]);
        let (tx, mut rx) = mpsc::channel(32);
        AiGateway::stream_via_mock(&mock, &endpoint, &req, tx).await?;
        let mut out = Vec::new();
        while let Some(ev) = rx.recv().await {
            out.push(ev?);
        }
        Ok::<Vec<CanonicalStreamEvent>, axion_providers::ProviderError>(out)
    };

    let run_a = run_once().await?;
    let run_b = run_once().await?;
    assert_eq!(
        run_a, run_b,
        "NFR-004-03: mock provider must be deterministic"
    );
    assert!(run_a.iter().any(|e| matches!(
        e,
        CanonicalStreamEvent::ToolCallStart { tool_name, .. } if tool_name == "read_file"
    )));
    assert!(run_a.iter().any(|e| matches!(
        e,
        CanonicalStreamEvent::Completed { stop_reason } if stop_reason == "tool_calls"
    )));
    Ok(())
}

#[tokio::test]
async fn tst_004_10_gpt54_chat_completions_refuses_tools_with_non_none_reasoning_effort()
-> Result<(), Box<dyn std::error::Error>> {
    let caps = resolve_model_capabilities("gpt-5.4", None);
    assert!(caps.chat_completions_tools_require_none_reasoning);

    // 1. Model chip marks the combination unavailable on Chat Completions + High effort + tools.
    let bad_chip = caps.chip_view(
        WireProtocol::OpenAiChatCompletions,
        ReasoningEffort::High,
        true,
    );
    assert!(bad_chip.tool_effort_unavailable_reason.is_some());
    assert!(
        bad_chip
            .badges
            .contains(&"Tools+Effort Unavailable".to_string())
    );

    // 2. Gateway refuses to send BEFORE touching the network (unreachable port 1 proves pre-flight block).
    let chat_endpoint = ProviderEndpoint {
        provider_id: "openai".to_string(),
        display_name: "OpenAI Chat".to_string(),
        base_url: "http://127.0.0.1:1/v1".to_string(),
        protocol: WireProtocol::OpenAiChatCompletions,
        secret_ref: None,
        custom_headers: BTreeMap::new(),
    };
    let mut bad_req = sample_request("openai", "gpt-5.4");
    bad_req.reasoning_effort = ReasoningEffort::High;
    bad_req.tools = vec![ToolSpec {
        name: "run_test".to_string(),
        description: "Run tests".to_string(),
        input_schema: json!({"type": "object"}),
    }];

    let gateway = AiGateway::new(Arc::new(MemorySecretStore::default()))?;
    let (tx, _rx) = mpsc::channel(8);
    let err = gateway
        .stream_request(&chat_endpoint, &bad_req, tx)
        .await
        .err()
        .ok_or("expected AC-004-10 capability refusal")?;
    assert_eq!(err.code(), "AXION_ERR_GW_CAPABILITY_MISSING");

    // 3. Setting reasoning_effort = Off on Chat Completions passes pre-flight validation.
    let mut off_req = bad_req.clone();
    off_req.reasoning_effort = ReasoningEffort::Off;
    validate_request_capabilities(WireProtocol::OpenAiChatCompletions, &caps, &off_req)?;
    assert!(
        caps.chip_view(
            WireProtocol::OpenAiChatCompletions,
            ReasoningEffort::Off,
            true
        )
        .tool_effort_unavailable_reason
        .is_none()
    );

    // 4. Switching to OpenAI Responses allows tools + High reasoning effort cleanly.
    validate_request_capabilities(WireProtocol::OpenAiResponses, &caps, &bad_req)?;
    assert!(
        caps.chip_view(WireProtocol::OpenAiResponses, ReasoningEffort::High, true)
            .tool_effort_unavailable_reason
            .is_none()
    );
    Ok(())
}
