//! OpenAI Responses wire adapter (`/v1/responses` & `GET /v1/responses/{response_id}`).
//!
//! Preserves item-based I/O, stateful `previous_response_id` continuation,
//! reasoning summaries, function tools, and async `background: true` polling (`INV-013`).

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
use std::time::Duration;
use tokio::sync::mpsc;

/// Builds a native `/v1/responses` JSON payload from Canonical IR.
#[must_use]
pub fn build_openai_responses_payload(req: &CanonicalRequest) -> Value {
    let mut input_items = Vec::new();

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
                        input_items.push(json!({
                            "type": "function_call_output",
                            "call_id": tool_call_id,
                            "output": content,
                        }));
                    }
                }
            }
            MessageRole::Assistant => {
                for part in &msg.parts {
                    match part {
                        ContentPart::Text { text } => {
                            input_items.push(json!({
                                "type": "message",
                                "role": "assistant",
                                "content": [{ "type": "output_text", "text": text }]
                            }));
                        }
                        ContentPart::ToolCall {
                            tool_call_id,
                            tool_name,
                            arguments_json,
                        } => {
                            input_items.push(json!({
                                "type": "function_call",
                                "call_id": tool_call_id,
                                "name": tool_name,
                                "arguments": arguments_json,
                            }));
                        }
                        ContentPart::Opaque {
                            provider_tag,
                            payload_json,
                        } => {
                            input_items.push(json!({
                                "type": "message",
                                "role": "assistant",
                                "content": [{ "type": "output_text", "text": format!("[opaque:{provider_tag}] {payload_json}") }]
                            }));
                        }
                        ContentPart::Thinking { .. }
                        | ContentPart::ImageBase64 { .. }
                        | ContentPart::ToolResult { .. } => {}
                    }
                }
            }
            MessageRole::User | MessageRole::System => {
                let role_str = if msg.role == MessageRole::System {
                    "developer"
                } else {
                    "user"
                };
                let parts: Vec<Value> = msg
                    .parts
                    .iter()
                    .filter_map(|p| match p {
                        ContentPart::Text { text } => Some(json!({
                            "type": "input_text",
                            "text": text
                        })),
                        ContentPart::ImageBase64 {
                            mime_type,
                            data_base64,
                        } => Some(json!({
                            "type": "input_image",
                            "image_url": format!("data:{mime_type};base64,{data_base64}")
                        })),
                        _ => None,
                    })
                    .collect();
                input_items.push(json!({
                    "type": "message",
                    "role": role_str,
                    "content": parts
                }));
            }
        }
    }

    let mut body = json!({
        "model": req.model_id,
        "input": input_items,
        "stream": req.stream && !req.background,
    });

    if let Some(map) = body.as_object_mut() {
        if let Some(ref sys) = req.system_prompt {
            map.insert("instructions".to_string(), json!(sys));
        }
        if let Some(ref prev_id) = req.previous_response_id {
            map.insert("previous_response_id".to_string(), json!(prev_id));
        }
        if req.background {
            map.insert("background".to_string(), json!(true));
        }
        if let Some(max_tok) = req.max_output_tokens {
            map.insert("max_output_tokens".to_string(), json!(max_tok));
        }
        if !req.tools.is_empty() {
            let tools: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({
                        "type": "function",
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema
                    })
                })
                .collect();
            map.insert("tools".to_string(), Value::Array(tools));
        }
        match req.reasoning_effort {
            ReasoningEffort::Off => {}
            ReasoningEffort::Low => {
                map.insert(
                    "reasoning".to_string(),
                    json!({"effort": "low", "summary": "auto"}),
                );
            }
            ReasoningEffort::Medium => {
                map.insert(
                    "reasoning".to_string(),
                    json!({"effort": "medium", "summary": "auto"}),
                );
            }
            ReasoningEffort::High | ReasoningEffort::Max => {
                map.insert(
                    "reasoning".to_string(),
                    json!({"effort": "high", "summary": "detailed"}),
                );
            }
        }
    }

    body
}

/// Executes an OpenAI `/v1/responses` invocation (SSE streaming or async `background` polling).
pub async fn invoke_openai_responses(
    client: &Client,
    endpoint: &ProviderEndpoint,
    secrets: &dyn SecretStore,
    req: &CanonicalRequest,
    tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
) -> Result<(), ProviderError> {
    let base = endpoint.base_url.trim_end_matches('/');
    let url = format!("{base}/responses");
    let payload = build_openai_responses_payload(req);

    let api_key = match endpoint.secret_ref {
        Some(ref secret_ref) => secrets.get_secret(secret_ref)?,
        None => None,
    };

    let mut builder = client.post(&url).json(&payload);
    if let Some(ref key) = api_key {
        builder = builder.bearer_auth(key);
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

    if req.background || !req.stream {
        let mut obj: Value = response
            .json()
            .await
            .map_err(|err| ProviderError::Network(err.to_string()))?;

        let resp_id = obj
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if !resp_id.is_empty() {
            let _ = tx
                .send(Ok(CanonicalStreamEvent::ResponseId(resp_id.clone())))
                .await;
        }

        // Poll GET /v1/responses/{response_id} while queued or in_progress.
        let mut poll_attempts = 0u32;
        while matches!(
            obj.get("status").and_then(Value::as_str),
            Some("queued" | "in_progress")
        ) && !resp_id.is_empty()
            && poll_attempts < 120
        {
            poll_attempts += 1;
            tokio::time::sleep(Duration::from_millis(25)).await;
            let poll_url = format!("{url}/{resp_id}");
            let mut poll_req = client.get(&poll_url);
            if let Some(ref key) = api_key {
                poll_req = poll_req.bearer_auth(key);
            }
            for (k, v) in &endpoint.custom_headers {
                poll_req = poll_req.header(k, v);
            }
            let poll_resp = poll_req
                .send()
                .await
                .map_err(|err| ProviderError::Network(err.to_string()))?;
            let poll_status = poll_resp.status();
            if !poll_status.is_success() {
                let headers = poll_resp.headers().clone();
                let err_body = poll_resp.text().await.unwrap_or_default();
                return Err(map_http_status_with_headers(
                    poll_status,
                    &headers,
                    &err_body,
                ));
            }
            obj = poll_resp
                .json()
                .await
                .map_err(|err| ProviderError::Network(err.to_string()))?;
        }

        emit_completed_response_object(&obj, &tx).await;
        return Ok(());
    }

    // Streaming SSE path.
    let mut parser = SseParser::default();
    let mut byte_stream = response.bytes_stream();
    let mut stop_reason = String::from("completed");

    while let Some(chunk_res) = byte_stream.next().await {
        let chunk = chunk_res.map_err(|err| ProviderError::Network(err.to_string()))?;
        for frame in parser.push_chunk(&chunk) {
            match parse_openai_responses_frame(
                frame.event.as_deref(),
                &frame.data,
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
        match parse_openai_responses_frame(frame.event.as_deref(), &frame.data, &mut stop_reason) {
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

async fn emit_completed_response_object(
    obj: &Value,
    tx: &mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
) {
    if let Some(output) = obj.get("output").and_then(Value::as_array) {
        for (idx, item) in output.iter().enumerate() {
            match item.get("type").and_then(Value::as_str) {
                Some("reasoning") => {
                    if let Some(summaries) = item.get("summary").and_then(Value::as_array) {
                        for s in summaries {
                            if let Some(text) = s.get("text").and_then(Value::as_str) {
                                let _ = tx
                                    .send(Ok(CanonicalStreamEvent::ReasoningDelta(
                                        text.to_string(),
                                    )))
                                    .await;
                            }
                        }
                    }
                }
                Some("message") => {
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for c in content {
                            if let Some(text) = c.get("text").and_then(Value::as_str) {
                                let _ = tx
                                    .send(Ok(CanonicalStreamEvent::TextDelta(text.to_string())))
                                    .await;
                            }
                        }
                    }
                }
                Some("function_call") => {
                    let call_id = item
                        .get("call_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let args = item
                        .get("arguments")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let _ = tx
                        .send(Ok(CanonicalStreamEvent::ToolCallStart {
                            index: idx,
                            tool_call_id: call_id,
                            tool_name: name,
                        }))
                        .await;
                    if !args.is_empty() {
                        let _ = tx
                            .send(Ok(CanonicalStreamEvent::ToolCallArgsDelta {
                                index: idx,
                                arguments_delta: args,
                            }))
                            .await;
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(usage) = obj.get("usage") {
        let _ = tx
            .send(Ok(CanonicalStreamEvent::Usage(parse_responses_usage(
                usage,
            ))))
            .await;
    }

    let status = obj
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("completed")
        .to_string();
    let _ = tx
        .send(Ok(CanonicalStreamEvent::Completed {
            stop_reason: status,
        }))
        .await;
}

/// Parses one OpenAI Responses SSE frame into canonical events.
///
/// Malformed JSON, `error`/`response.failed` events, and unknown event types return
/// [`ProviderError::ProtocolMismatch`] with the raw payload preserved (S-08 / AC-004-09).
pub fn parse_openai_responses_frame(
    event_hint: Option<&str>,
    raw_data: &str,
    stop_reason: &mut String,
) -> Result<Vec<CanonicalStreamEvent>, ProviderError> {
    let val: Value = serde_json::from_str(raw_data).map_err(|err| {
        ProviderError::ProtocolMismatch(format!(
            "openai_responses malformed JSON ({err}); raw={raw_data}"
        ))
    })?;
    let evt = event_hint
        .or_else(|| val.get("type").and_then(Value::as_str))
        .unwrap_or_default();

    let mut out = Vec::new();
    match evt {
        "response.created" => {
            if let Some(id) = val
                .get("response")
                .and_then(|r| r.get("id"))
                .and_then(Value::as_str)
            {
                out.push(CanonicalStreamEvent::ResponseId(id.to_string()));
            }
        }
        "response.output_text.delta" => {
            if let Some(delta) = val.get("delta").and_then(Value::as_str) {
                out.push(CanonicalStreamEvent::TextDelta(delta.to_string()));
            }
        }
        "response.reasoning_summary_text.delta" => {
            if let Some(delta) = val.get("delta").and_then(Value::as_str) {
                out.push(CanonicalStreamEvent::ReasoningDelta(delta.to_string()));
            }
        }
        "response.output_item.added" => {
            let idx = usize::try_from(val.get("output_index").and_then(Value::as_u64).unwrap_or(0))
                .unwrap_or(0);
            if let Some(item) = val.get("item")
                && item.get("type").and_then(Value::as_str) == Some("function_call")
            {
                let call_id = item
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                out.push(CanonicalStreamEvent::ToolCallStart {
                    index: idx,
                    tool_call_id: call_id,
                    tool_name: name,
                });
            }
        }
        "response.function_call_arguments.delta" => {
            let idx = usize::try_from(val.get("output_index").and_then(Value::as_u64).unwrap_or(0))
                .unwrap_or(0);
            if let Some(delta) = val.get("delta").and_then(Value::as_str) {
                out.push(CanonicalStreamEvent::ToolCallArgsDelta {
                    index: idx,
                    arguments_delta: delta.to_string(),
                });
            }
        }
        "response.completed" => {
            if let Some(resp) = val.get("response") {
                if let Some(s) = resp.get("status").and_then(Value::as_str) {
                    *stop_reason = s.to_string();
                }
                if let Some(u) = resp.get("usage") {
                    out.push(CanonicalStreamEvent::Usage(parse_responses_usage(u)));
                }
            }
        }
        "response.in_progress"
        | "response.content_part.added"
        | "response.content_part.done"
        | "response.output_text.done"
        | "response.output_item.done"
        | "response.function_call_arguments.done"
        | "response.reasoning_summary_part.added"
        | "response.reasoning_summary_part.done"
        | "response.reasoning_summary_text.done" => {}
        "error" | "response.failed" => {
            return Err(ProviderError::ProtocolMismatch(format!(
                "openai_responses stream error ({evt}); raw={raw_data}"
            )));
        }
        other => {
            return Err(ProviderError::ProtocolMismatch(format!(
                "openai_responses unmappable event '{other}'; raw={raw_data}"
            )));
        }
    }
    Ok(out)
}

fn parse_responses_usage(u: &Value) -> UsageMetrics {
    UsageMetrics {
        input_tokens: u32::try_from(u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0))
            .unwrap_or(u32::MAX),
        output_tokens: u32::try_from(u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0))
            .unwrap_or(u32::MAX),
        cache_read_tokens: u32::try_from(
            u.get("input_tokens_details")
                .and_then(|d| d.get("cached_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(0),
        cache_creation_tokens: 0,
        reasoning_tokens: u32::try_from(
            u.get("output_tokens_details")
                .and_then(|d| d.get("reasoning_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
        )
        .unwrap_or(0),
    }
}
