//! OpenAI Chat Completions wire adapter (`/v1/chat/completions`).
//!
//! Serves OpenAI, DeepSeek, OpenRouter, Ollama, LM Studio, vLLM, LiteLLM, OmniRoute,
//! and custom OpenAI-compatible gateways.

use crate::ProviderError;
use crate::accounting::parse_retry_after_header;
use crate::ir::{
    CanonicalRequest, CanonicalStreamEvent, ConnectionTestResult, ContentPart, MessageRole,
    ProviderEndpoint, UsageMetrics,
};
use crate::keychain::SecretStore;
use crate::sse::SseParser;
use axion_storage::schema::ReasoningEffort;
use futures_util::StreamExt;
use reqwest::Client;
use reqwest::header::HeaderMap;
use serde_json::{Value, json};
use std::time::Instant;
use tokio::sync::mpsc;

/// Maps upstream HTTP error status codes onto canonical `ProviderError` codes.
pub(crate) fn map_http_status(status: reqwest::StatusCode, body: &str) -> ProviderError {
    map_http_status_with_headers(status, &HeaderMap::new(), body)
}

/// Maps upstream HTTP error status codes and headers (including `Retry-After`) onto `ProviderError`.
pub(crate) fn map_http_status_with_headers(
    status: reqwest::StatusCode,
    headers: &HeaderMap,
    body: &str,
) -> ProviderError {
    let code = status.as_u16();
    match code {
        401 | 403 => ProviderError::Auth(format!("HTTP {code}: {body}")),
        402 => ProviderError::SpendCap(format!("HTTP 402: {body}")),
        429 => ProviderError::RateLimit {
            message: format!("HTTP 429: {body}"),
            retry_after_ms: parse_retry_after_header(headers),
        },
        503 | 529 => ProviderError::Overloaded(format!("HTTP {code}: {body}")),
        400 | 404 | 405 | 413 | 415 | 422 => {
            ProviderError::ProtocolMismatch(format!("HTTP {code}: {body}"))
        }
        _ => ProviderError::Network(format!("HTTP {code}: {body}")),
    }
}

/// Builds the wire JSON request for `/v1/chat/completions` from Canonical IR.
#[must_use]
pub fn build_openai_chat_payload(req: &CanonicalRequest) -> Value {
    let mut wire_messages = Vec::new();
    if let Some(ref sys) = req.system_prompt {
        wire_messages.push(json!({
            "role": "system",
            "content": sys,
        }));
    }

    for msg in &req.messages {
        match msg.role {
            MessageRole::Tool => {
                for part in &msg.parts {
                    if let ContentPart::ToolResult {
                        tool_call_id,
                        content,
                        ..
                    } = part
                    {
                        wire_messages.push(json!({
                            "role": "tool",
                            "tool_call_id": tool_call_id,
                            "content": content,
                        }));
                    }
                }
            }
            MessageRole::Assistant => {
                let mut text_buf = String::new();
                let mut tool_calls = Vec::new();
                for part in &msg.parts {
                    match part {
                        ContentPart::Text { text } => text_buf.push_str(text),
                        ContentPart::ToolCall {
                            tool_call_id,
                            tool_name,
                            arguments_json,
                        } => {
                            tool_calls.push(json!({
                                "id": tool_call_id,
                                "type": "function",
                                "function": {
                                    "name": tool_name,
                                    "arguments": arguments_json,
                                }
                            }));
                        }
                        ContentPart::Opaque {
                            provider_tag,
                            payload_json,
                        } => {
                            if !text_buf.is_empty() {
                                text_buf.push('\n');
                            }
                            text_buf.push_str(&format!("[opaque:{provider_tag}] {payload_json}"));
                        }
                        ContentPart::Thinking { .. }
                        | ContentPart::ImageBase64 { .. }
                        | ContentPart::ToolResult { .. } => {}
                    }
                }
                let mut obj = json!({
                    "role": "assistant",
                    "content": if text_buf.is_empty() { Value::Null } else { Value::String(text_buf) }
                });
                if !tool_calls.is_empty()
                    && let Some(map) = obj.as_object_mut()
                {
                    map.insert("tool_calls".to_string(), Value::Array(tool_calls));
                }
                wire_messages.push(obj);
            }
            MessageRole::System | MessageRole::User => {
                let role_str = if msg.role == MessageRole::System {
                    "system"
                } else {
                    "user"
                };
                let has_image = msg
                    .parts
                    .iter()
                    .any(|p| matches!(p, ContentPart::ImageBase64 { .. }));
                if has_image {
                    let parts: Vec<Value> = msg
                        .parts
                        .iter()
                        .filter_map(|p| match p {
                            ContentPart::Text { text } => {
                                Some(json!({"type": "text", "text": text}))
                            }
                            ContentPart::ImageBase64 {
                                mime_type,
                                data_base64,
                            } => Some(json!({
                                "type": "image_url",
                                "image_url": {
                                    "url": format!("data:{mime_type};base64,{data_base64}")
                                }
                            })),
                            _ => None,
                        })
                        .collect();
                    wire_messages.push(json!({"role": role_str, "content": parts}));
                } else {
                    let combined: String = msg
                        .parts
                        .iter()
                        .filter_map(|p| match p {
                            ContentPart::Text { text } => Some(text.as_str()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    wire_messages.push(json!({"role": role_str, "content": combined}));
                }
            }
        }
    }

    let mut body = json!({
        "model": req.model_id,
        "messages": wire_messages,
        "stream": req.stream,
    });

    if let Some(map) = body.as_object_mut() {
        if req.stream {
            map.insert("stream_options".to_string(), json!({"include_usage": true}));
        }
        if !req.tools.is_empty() {
            let tools: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": t.name,
                            "description": t.description,
                            "parameters": t.input_schema,
                        }
                    })
                })
                .collect();
            map.insert("tools".to_string(), Value::Array(tools));
        }
        if let Some(max_tok) = req.max_output_tokens {
            map.insert("max_completion_tokens".to_string(), json!(max_tok));
        }
        if let Some(temp) = req.temperature {
            map.insert("temperature".to_string(), json!(temp));
        }
        match req.reasoning_effort {
            ReasoningEffort::Off => {}
            ReasoningEffort::Low => {
                map.insert("reasoning_effort".to_string(), json!("low"));
            }
            ReasoningEffort::Medium => {
                map.insert("reasoning_effort".to_string(), json!("medium"));
            }
            ReasoningEffort::High | ReasoningEffort::Max => {
                map.insert("reasoning_effort".to_string(), json!("high"));
            }
        }
    }

    body
}

/// Streams a `/v1/chat/completions` invocation into `tx`.
pub async fn stream_openai_chat(
    client: &Client,
    endpoint: &ProviderEndpoint,
    secrets: &dyn SecretStore,
    req: &CanonicalRequest,
    tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
) -> Result<(), ProviderError> {
    let url = format!(
        "{}/chat/completions",
        endpoint.base_url.trim_end_matches('/')
    );
    let payload = build_openai_chat_payload(req);

    let mut builder = client.post(&url).json(&payload);
    if let Some(ref secret_ref) = endpoint.secret_ref
        && let Some(api_key) = secrets.get_secret(secret_ref)?
    {
        builder = builder.bearer_auth(api_key);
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
    let mut final_stop_reason = String::from("stop");

    while let Some(chunk_res) = byte_stream.next().await {
        let chunk = chunk_res.map_err(|err| ProviderError::Network(err.to_string()))?;
        for frame in parser.push_chunk(&chunk) {
            if frame.data.trim() == "[DONE]" {
                let _ = tx
                    .send(Ok(CanonicalStreamEvent::Completed {
                        stop_reason: final_stop_reason.clone(),
                    }))
                    .await;
                return Ok(());
            }
            match parse_openai_chat_frame(&frame.data, &mut final_stop_reason) {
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

    if let Some(frame) = parser.finish()
        && frame.data.trim() != "[DONE]"
    {
        match parse_openai_chat_frame(&frame.data, &mut final_stop_reason) {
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

    let _ = tx
        .send(Ok(CanonicalStreamEvent::Completed {
            stop_reason: final_stop_reason,
        }))
        .await;
    Ok(())
}

/// Parses one OpenAI Chat Completions SSE `data:` JSON payload into canonical events.
///
/// Malformed JSON, inline upstream `error` objects, and unmappable payloads surface as
/// [`ProviderError::ProtocolMismatch`] carrying the raw payload (S-08 / AC-004-09).
pub fn parse_openai_chat_frame(
    raw_data: &str,
    final_stop_reason: &mut String,
) -> Result<Vec<CanonicalStreamEvent>, ProviderError> {
    let val: Value = serde_json::from_str(raw_data).map_err(|err| {
        ProviderError::ProtocolMismatch(format!(
            "openai_chat malformed JSON ({err}); raw={raw_data}"
        ))
    })?;

    if val.get("error").is_some() {
        return Err(ProviderError::ProtocolMismatch(format!(
            "openai_chat inline error event; raw={raw_data}"
        )));
    }

    let mut out = Vec::new();
    let mut recognized = false;

    if let Some(id) = val.get("id").and_then(Value::as_str) {
        recognized = true;
        out.push(CanonicalStreamEvent::ResponseId(id.to_string()));
    }

    if let Some(choices) = val.get("choices").and_then(Value::as_array) {
        recognized = true;
        for choice in choices {
            if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
                *final_stop_reason = reason.to_string();
            }
            if let Some(delta) = choice.get("delta") {
                if let Some(reasoning) = delta
                    .get("reasoning_content")
                    .or_else(|| delta.get("reasoning"))
                    .and_then(Value::as_str)
                    && !reasoning.is_empty()
                {
                    out.push(CanonicalStreamEvent::ReasoningDelta(reasoning.to_string()));
                }
                if let Some(content) = delta.get("content").and_then(Value::as_str)
                    && !content.is_empty()
                {
                    out.push(CanonicalStreamEvent::TextDelta(content.to_string()));
                }
                if let Some(tool_calls) = delta.get("tool_calls").and_then(Value::as_array) {
                    for tc in tool_calls {
                        let idx =
                            usize::try_from(tc.get("index").and_then(Value::as_u64).unwrap_or(0))
                                .unwrap_or(0);
                        let fn_obj = tc.get("function");
                        if let Some(id) = tc.get("id").and_then(Value::as_str) {
                            let name = fn_obj
                                .and_then(|f| f.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string();
                            out.push(CanonicalStreamEvent::ToolCallStart {
                                index: idx,
                                tool_call_id: id.to_string(),
                                tool_name: name,
                            });
                        }
                        if let Some(args) = fn_obj
                            .and_then(|f| f.get("arguments"))
                            .and_then(Value::as_str)
                            && !args.is_empty()
                        {
                            out.push(CanonicalStreamEvent::ToolCallArgsDelta {
                                index: idx,
                                arguments_delta: args.to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    if let Some(usage) = val.get("usage")
        && usage.is_object()
    {
        recognized = true;
        let input_tokens = u32::try_from(
            usage
                .get("prompt_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(u32::MAX);
        let output_tokens = u32::try_from(
            usage
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(u32::MAX);
        let cache_read_tokens = u32::try_from(
            usage
                .get("prompt_tokens_details")
                .and_then(|d| d.get("cached_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(0);
        let reasoning_tokens = u32::try_from(
            usage
                .get("completion_tokens_details")
                .and_then(|d| d.get("reasoning_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(0);
        out.push(CanonicalStreamEvent::Usage(UsageMetrics {
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_creation_tokens: 0,
            reasoning_tokens,
        }));
    }

    if !recognized {
        return Err(ProviderError::ProtocolMismatch(format!(
            "openai_chat unmappable frame; raw={raw_data}"
        )));
    }

    Ok(out)
}

/// Probes an OpenAI-compatible or local Ollama endpoint (`GET /models`), returning latency & models.
pub async fn test_openai_compatible_connection(
    client: &Client,
    endpoint: &ProviderEndpoint,
    secrets: &dyn SecretStore,
) -> ConnectionTestResult {
    let started = Instant::now();
    let url = format!("{}/models", endpoint.base_url.trim_end_matches('/'));
    let mut builder = client.get(&url);

    if let Some(ref secret_ref) = endpoint.secret_ref {
        match secrets.get_secret(secret_ref) {
            Ok(Some(key)) => {
                builder = builder.bearer_auth(key);
            }
            Ok(None) => {}
            Err(err) => {
                return ConnectionTestResult {
                    provider_id: endpoint.provider_id.clone(),
                    model_id: None,
                    ok: false,
                    latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                    discovered_models: vec![],
                    error_code: Some(err.code().to_string()),
                    error_message: Some(err.to_string()),
                };
            }
        }
    }

    for (k, v) in &endpoint.custom_headers {
        builder = builder.header(k, v);
    }

    let response = match builder.send().await {
        Ok(resp) => resp,
        Err(err) => {
            return ConnectionTestResult {
                provider_id: endpoint.provider_id.clone(),
                model_id: None,
                ok: false,
                latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                discovered_models: vec![],
                error_code: Some("AXION_ERR_GW_NETWORK".to_string()),
                error_message: Some(err.to_string()),
            };
        }
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);

    if !status.is_success() {
        let mapped = map_http_status(status, &body);
        return ConnectionTestResult {
            provider_id: endpoint.provider_id.clone(),
            model_id: None,
            ok: false,
            latency_ms,
            discovered_models: vec![],
            error_code: Some(mapped.code().to_string()),
            error_message: Some(mapped.to_string()),
        };
    }

    let discovered_models = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| {
            v.get("data")
                .or_else(|| v.get("models"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| {
                            m.get("id")
                                .or_else(|| m.get("name"))
                                .and_then(Value::as_str)
                                .map(ToString::to_string)
                        })
                        .collect::<Vec<_>>()
                })
        })
        .unwrap_or_default();

    ConnectionTestResult {
        provider_id: endpoint.provider_id.clone(),
        model_id: None,
        ok: true,
        latency_ms,
        discovered_models,
        error_code: None,
        error_message: None,
    }
}
