//! Anthropic Messages wire adapter (`/v1/messages`).
//!
//! Preserves structured content blocks, extended thinking (`thinking` + `signature`),
//! and explicit `cache_control: { "type": "ephemeral" }` prompt caching (`INV-013`).

use crate::ProviderError;
use crate::ir::{
    CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole, ProviderEndpoint,
    UsageMetrics,
};
use crate::keychain::SecretStore;
use crate::openai_chat::map_http_status_with_headers;
use crate::sse::SseParser;
use axion_storage::schema::ReasoningEffort;
use futures_util::StreamExt;
use reqwest::Client;
use serde_json::{Value, json};
use tokio::sync::mpsc;

/// Default Anthropic protocol version header per `api.yaml`.
pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Translates [`CanonicalRequest`] into a native Anthropic `/v1/messages` JSON payload.
#[must_use]
pub fn build_anthropic_payload(req: &CanonicalRequest) -> Value {
    let mut wire_messages = Vec::new();

    for msg in &req.messages {
        if msg.role == MessageRole::System {
            continue;
        }
        let role_str = match msg.role {
            MessageRole::Assistant => "assistant",
            MessageRole::User | MessageRole::Tool | MessageRole::System => "user",
        };
        let mut blocks: Vec<Value> = msg
            .parts
            .iter()
            .map(|part| match part {
                ContentPart::Text { text } => json!({ "type": "text", "text": text }),
                ContentPart::ImageBase64 {
                    mime_type,
                    data_base64,
                } => json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": mime_type,
                        "data": data_base64
                    }
                }),
                ContentPart::Thinking { text, signature } => {
                    let mut obj = json!({ "type": "thinking", "thinking": text });
                    if let Some(sig) = signature
                        && let Some(m) = obj.as_object_mut()
                    {
                        m.insert("signature".to_string(), json!(sig));
                    }
                    obj
                }
                ContentPart::ToolCall {
                    tool_call_id,
                    tool_name,
                    arguments_json,
                } => {
                    let parsed_input =
                        serde_json::from_str::<Value>(arguments_json).unwrap_or_else(|_| json!({}));
                    json!({
                        "type": "tool_use",
                        "id": tool_call_id,
                        "name": tool_name,
                        "input": parsed_input
                    })
                }
                ContentPart::ToolResult {
                    tool_call_id,
                    content,
                    is_error,
                    ..
                } => json!({
                    "type": "tool_result",
                    "tool_use_id": tool_call_id,
                    "content": content,
                    "is_error": is_error
                }),
                ContentPart::Opaque {
                    provider_tag,
                    payload_json,
                } => json!({
                    "type": "text",
                    "text": format!("[opaque:{provider_tag}] {payload_json}")
                }),
            })
            .collect();

        if msg.cache_breakpoint
            && let Some(last) = blocks.last_mut()
            && let Some(obj) = last.as_object_mut()
        {
            obj.insert("cache_control".to_string(), json!({"type": "ephemeral"}));
        }

        wire_messages.push(json!({
            "role": role_str,
            "content": blocks
        }));
    }

    let max_tokens = req.max_output_tokens.unwrap_or(8192);
    let mut body = json!({
        "model": req.model_id,
        "max_tokens": max_tokens,
        "messages": wire_messages,
        "stream": req.stream,
    });

    if let Some(map) = body.as_object_mut() {
        if let Some(ref sys) = req.system_prompt {
            if req.system_cache_control {
                map.insert(
                    "system".to_string(),
                    json!([{
                        "type": "text",
                        "text": sys,
                        "cache_control": { "type": "ephemeral" }
                    }]),
                );
            } else {
                map.insert("system".to_string(), json!(sys));
            }
        }

        if !req.tools.is_empty() {
            let tools: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "input_schema": t.input_schema
                    })
                })
                .collect();
            map.insert("tools".to_string(), Value::Array(tools));
        }

        let thinking_budget = req.reasoning_budget_tokens.or(match req.reasoning_effort {
            ReasoningEffort::Off => None,
            ReasoningEffort::Low => Some(1024),
            ReasoningEffort::Medium => Some(4096),
            ReasoningEffort::High => Some(8192),
            ReasoningEffort::Max => Some(16384),
        });
        if let Some(budget) = thinking_budget
            && budget > 0
        {
            map.insert(
                "thinking".to_string(),
                json!({
                    "type": "enabled",
                    "budget_tokens": budget
                }),
            );
        } else if let Some(temp) = req.temperature {
            map.insert("temperature".to_string(), json!(temp));
        }
    }

    body
}

/// Streams an Anthropic `/v1/messages` invocation into `tx`.
pub async fn stream_anthropic_messages(
    client: &Client,
    endpoint: &ProviderEndpoint,
    secrets: &dyn SecretStore,
    req: &CanonicalRequest,
    tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
) -> Result<(), ProviderError> {
    let base = endpoint.base_url.trim_end_matches('/');
    let url = if base.ends_with("/v1") {
        format!("{base}/messages")
    } else {
        format!("{base}/v1/messages")
    };

    let payload = build_anthropic_payload(req);
    let mut builder = client
        .post(&url)
        .header("anthropic-version", ANTHROPIC_VERSION)
        .json(&payload);

    if let Some(ref secret_ref) = endpoint.secret_ref
        && let Some(api_key) = secrets.get_secret(secret_ref)?
    {
        builder = builder.header("x-api-key", api_key);
    }
    for (k, v) in &endpoint.custom_headers {
        builder = builder.header(k, v);
    }

    let response = builder
        .send()
        .await
        .map_err(|err| ProviderError::Network(err.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let headers = response.headers().clone();
        let err_body = response.text().await.unwrap_or_default();
        return Err(map_http_status_with_headers(status, &headers, &err_body));
    }

    let mut parser = SseParser::default();
    let mut byte_stream = response.bytes_stream();
    let mut usage = UsageMetrics::default();
    let mut stop_reason = String::from("end_turn");

    while let Some(chunk_res) = byte_stream.next().await {
        let chunk = chunk_res.map_err(|err| ProviderError::Network(err.to_string()))?;
        for frame in parser.push_chunk(&chunk) {
            match parse_anthropic_frame(
                frame.event.as_deref(),
                &frame.data,
                &mut usage,
                &mut stop_reason,
            ) {
                Ok(events) => {
                    for ev in events {
                        let _ = tx.send(Ok(ev)).await;
                    }
                }
                Err(err) => {
                    let _ = tx.send(Err(err)).await;
                }
            }
        }
    }

    if let Some(frame) = parser.finish() {
        match parse_anthropic_frame(
            frame.event.as_deref(),
            &frame.data,
            &mut usage,
            &mut stop_reason,
        ) {
            Ok(events) => {
                for ev in events {
                    let _ = tx.send(Ok(ev)).await;
                }
            }
            Err(err) => {
                let _ = tx.send(Err(err)).await;
            }
        }
    }

    let _ = tx.send(Ok(CanonicalStreamEvent::Usage(usage))).await;
    let _ = tx
        .send(Ok(CanonicalStreamEvent::Completed { stop_reason }))
        .await;
    Ok(())
}

/// Parses one Anthropic Messages SSE frame into canonical events.
///
/// Malformed JSON, `error` events, and unknown event/delta types return
/// [`ProviderError::ProtocolMismatch`] with the raw payload preserved (S-08 / AC-004-09).
pub fn parse_anthropic_frame(
    event_hint: Option<&str>,
    raw_data: &str,
    usage: &mut UsageMetrics,
    stop_reason: &mut String,
) -> Result<Vec<CanonicalStreamEvent>, ProviderError> {
    let val: Value = serde_json::from_str(raw_data).map_err(|err| {
        ProviderError::ProtocolMismatch(format!("anthropic malformed JSON ({err}); raw={raw_data}"))
    })?;
    let evt_name = event_hint
        .or_else(|| val.get("type").and_then(Value::as_str))
        .unwrap_or_default();

    let mut out = Vec::new();
    match evt_name {
        "message_start" => {
            if let Some(msg) = val.get("message") {
                if let Some(id) = msg.get("id").and_then(Value::as_str) {
                    out.push(CanonicalStreamEvent::ResponseId(id.to_string()));
                }
                if let Some(u) = msg.get("usage") {
                    usage.input_tokens =
                        u32::try_from(u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0))
                            .unwrap_or(u32::MAX);
                    usage.cache_read_tokens = u32::try_from(
                        u.get("cache_read_input_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    )
                    .unwrap_or(0);
                    usage.cache_creation_tokens = u32::try_from(
                        u.get("cache_creation_input_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    )
                    .unwrap_or(0);
                }
            }
        }
        "content_block_start" => {
            let idx =
                usize::try_from(val.get("index").and_then(Value::as_u64).unwrap_or(0)).unwrap_or(0);
            if let Some(block) = val.get("content_block")
                && block.get("type").and_then(Value::as_str) == Some("tool_use")
            {
                let id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                out.push(CanonicalStreamEvent::ToolCallStart {
                    index: idx,
                    tool_call_id: id,
                    tool_name: name,
                });
            }
        }
        "content_block_delta" => {
            let idx =
                usize::try_from(val.get("index").and_then(Value::as_u64).unwrap_or(0)).unwrap_or(0);
            if let Some(delta) = val.get("delta") {
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = delta.get("text").and_then(Value::as_str) {
                            out.push(CanonicalStreamEvent::TextDelta(t.to_string()));
                        }
                    }
                    Some("thinking_delta") => {
                        if let Some(t) = delta.get("thinking").and_then(Value::as_str) {
                            out.push(CanonicalStreamEvent::ReasoningDelta(t.to_string()));
                        }
                    }
                    Some("signature_delta") => {
                        if let Some(sig) = delta.get("signature").and_then(Value::as_str) {
                            out.push(CanonicalStreamEvent::ThinkingSignature(sig.to_string()));
                        }
                    }
                    Some("input_json_delta") => {
                        if let Some(partial) = delta.get("partial_json").and_then(Value::as_str) {
                            out.push(CanonicalStreamEvent::ToolCallArgsDelta {
                                index: idx,
                                arguments_delta: partial.to_string(),
                            });
                        }
                    }
                    other => {
                        return Err(ProviderError::ProtocolMismatch(format!(
                            "anthropic unmappable delta type '{other:?}'; raw={raw_data}"
                        )));
                    }
                }
            }
        }
        "message_delta" => {
            if let Some(delta) = val.get("delta")
                && let Some(reason) = delta.get("stop_reason").and_then(Value::as_str)
            {
                *stop_reason = reason.to_string();
            }
            if let Some(u) = val.get("usage") {
                usage.output_tokens =
                    u32::try_from(u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0))
                        .unwrap_or(u32::MAX);
            }
        }
        "ping" | "content_block_stop" | "message_stop" => {}
        "error" => {
            return Err(ProviderError::ProtocolMismatch(format!(
                "anthropic inline error event; raw={raw_data}"
            )));
        }
        other => {
            return Err(ProviderError::ProtocolMismatch(format!(
                "anthropic unmappable event '{other}'; raw={raw_data}"
            )));
        }
    }
    Ok(out)
}
