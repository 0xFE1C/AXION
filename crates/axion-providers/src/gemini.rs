//! Google Gemini Native wire adapter (`/v1beta/models/{model}:streamGenerateContent?alt=sse`).
//!
//! Preserves `systemInstruction`, multimodal `inlineData`, `functionDeclarations`,
//! and `thinkingConfig.thinkingBudget` (`INV-013`).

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

/// Translates [`CanonicalRequest`] into a native Gemini `streamGenerateContent` payload.
#[must_use]
pub fn build_gemini_payload(req: &CanonicalRequest) -> Value {
    let mut contents = Vec::new();

    for msg in &req.messages {
        if msg.role == MessageRole::System {
            continue;
        }
        let role = match msg.role {
            MessageRole::Assistant => "model",
            MessageRole::User | MessageRole::Tool | MessageRole::System => "user",
        };
        let parts: Vec<Value> = msg
            .parts
            .iter()
            .filter_map(|p| match p {
                ContentPart::Text { text } => Some(json!({ "text": text })),
                ContentPart::ImageBase64 {
                    mime_type,
                    data_base64,
                } => Some(json!({
                    "inlineData": {
                        "mimeType": mime_type,
                        "data": data_base64
                    }
                })),
                ContentPart::ToolCall {
                    tool_name,
                    arguments_json,
                    ..
                } => {
                    let args =
                        serde_json::from_str::<Value>(arguments_json).unwrap_or_else(|_| json!({}));
                    Some(json!({
                        "functionCall": {
                            "name": tool_name,
                            "args": args
                        }
                    }))
                }
                ContentPart::ToolResult {
                    tool_name, content, ..
                } => {
                    let response_val = serde_json::from_str::<Value>(content)
                        .unwrap_or_else(|_| json!({ "output": content }));
                    Some(json!({
                        "functionResponse": {
                            "name": tool_name,
                            "response": response_val
                        }
                    }))
                }
                ContentPart::Opaque {
                    provider_tag,
                    payload_json,
                } => Some(json!({
                    "text": format!("[opaque:{provider_tag}] {payload_json}")
                })),
                ContentPart::Thinking { .. } => None,
            })
            .collect();
        contents.push(json!({ "role": role, "parts": parts }));
    }

    let mut body = json!({ "contents": contents });
    if let Some(map) = body.as_object_mut() {
        if let Some(ref sys) = req.system_prompt {
            map.insert(
                "systemInstruction".to_string(),
                json!({ "parts": [{ "text": sys }] }),
            );
        }

        if !req.tools.is_empty() {
            let decls: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema
                    })
                })
                .collect();
            map.insert(
                "tools".to_string(),
                json!([{ "functionDeclarations": decls }]),
            );
        }

        let mut gen_cfg = serde_json::Map::new();
        if let Some(max_tok) = req.max_output_tokens {
            gen_cfg.insert("maxOutputTokens".to_string(), json!(max_tok));
        }
        if let Some(temp) = req.temperature {
            gen_cfg.insert("temperature".to_string(), json!(temp));
        }
        let budget = req.reasoning_budget_tokens.or(match req.reasoning_effort {
            ReasoningEffort::Off => None,
            ReasoningEffort::Low => Some(1024),
            ReasoningEffort::Medium => Some(4096),
            ReasoningEffort::High => Some(8192),
            ReasoningEffort::Max => Some(16384),
        });
        if let Some(b) = budget {
            gen_cfg.insert("thinkingConfig".to_string(), json!({ "thinkingBudget": b }));
        }
        if !gen_cfg.is_empty() {
            map.insert("generationConfig".to_string(), Value::Object(gen_cfg));
        }
    }

    body
}

/// Streams a Gemini Native `streamGenerateContent?alt=sse` invocation into `tx`.
pub async fn stream_gemini_native(
    client: &Client,
    endpoint: &ProviderEndpoint,
    secrets: &dyn SecretStore,
    req: &CanonicalRequest,
    tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
) -> Result<(), ProviderError> {
    let base = endpoint.base_url.trim_end_matches('/');
    let url = format!(
        "{base}/v1beta/models/{}:streamGenerateContent?alt=sse",
        req.model_id
    );
    let payload = build_gemini_payload(req);

    let mut builder = client.post(&url).json(&payload);
    if let Some(ref secret_ref) = endpoint.secret_ref
        && let Some(api_key) = secrets.get_secret(secret_ref)?
    {
        builder = builder.header("x-goog-api-key", api_key);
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
    let mut stop_reason = String::from("STOP");
    let mut tool_idx = 0usize;

    while let Some(chunk_res) = byte_stream.next().await {
        let chunk = chunk_res.map_err(|err| ProviderError::Network(err.to_string()))?;
        for frame in parser.push_chunk(&chunk) {
            match parse_gemini_frame(&frame.data, &mut tool_idx, &mut stop_reason) {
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
        match parse_gemini_frame(&frame.data, &mut tool_idx, &mut stop_reason) {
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
        .send(Ok(CanonicalStreamEvent::Completed { stop_reason }))
        .await;
    Ok(())
}

/// Parses one Google Gemini Native SSE `data:` JSON payload into canonical events.
///
/// Malformed JSON, inline `error` objects, and unmappable frames return
/// [`ProviderError::ProtocolMismatch`] with the raw payload preserved (S-08 / AC-004-09).
pub fn parse_gemini_frame(
    raw_data: &str,
    tool_idx: &mut usize,
    stop_reason: &mut String,
) -> Result<Vec<CanonicalStreamEvent>, ProviderError> {
    let val: Value = serde_json::from_str(raw_data).map_err(|err| {
        ProviderError::ProtocolMismatch(format!("gemini malformed JSON ({err}); raw={raw_data}"))
    })?;

    if val.get("error").is_some() {
        return Err(ProviderError::ProtocolMismatch(format!(
            "gemini inline error event; raw={raw_data}"
        )));
    }

    let mut out = Vec::new();
    let mut recognized = false;

    if let Some(candidates) = val.get("candidates").and_then(Value::as_array) {
        recognized = true;
        for cand in candidates {
            if let Some(reason) = cand.get("finishReason").and_then(Value::as_str) {
                *stop_reason = reason.to_string();
            }
            if let Some(parts) = cand
                .get("content")
                .and_then(|c| c.get("parts"))
                .and_then(Value::as_array)
            {
                for part in parts {
                    let is_thought = part
                        .get("thought")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if let Some(sig) = part.get("thoughtSignature").and_then(Value::as_str)
                        && !sig.is_empty()
                    {
                        out.push(CanonicalStreamEvent::ThinkingSignature(sig.to_string()));
                    }
                    if let Some(text) = part.get("text").and_then(Value::as_str)
                        && !text.is_empty()
                    {
                        if is_thought {
                            out.push(CanonicalStreamEvent::ReasoningDelta(text.to_string()));
                        } else {
                            out.push(CanonicalStreamEvent::TextDelta(text.to_string()));
                        }
                    }
                    if let Some(fc) = part.get("functionCall") {
                        let name = fc
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                        let args = fc
                            .get("args")
                            .map(ToString::to_string)
                            .unwrap_or_else(|| "{}".to_string());
                        let call_id = format!("gemini_call_{}", *tool_idx);
                        out.push(CanonicalStreamEvent::ToolCallStart {
                            index: *tool_idx,
                            tool_call_id: call_id,
                            tool_name: name,
                        });
                        out.push(CanonicalStreamEvent::ToolCallArgsDelta {
                            index: *tool_idx,
                            arguments_delta: args,
                        });
                        *tool_idx += 1;
                    }
                }
            }
        }
    }

    if let Some(meta) = val.get("usageMetadata") {
        recognized = true;
        let input_tokens = u32::try_from(
            meta.get("promptTokenCount")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(u32::MAX);
        let output_tokens = u32::try_from(
            meta.get("candidatesTokenCount")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(u32::MAX);
        let reasoning_tokens = u32::try_from(
            meta.get("thoughtsTokenCount")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(0);
        let cache_read_tokens = u32::try_from(
            meta.get("cachedContentTokenCount")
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
            "gemini unmappable frame; raw={raw_data}"
        )));
    }

    Ok(out)
}
