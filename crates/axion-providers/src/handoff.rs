//! Lossless mid-session model/provider handoff and explicit part degradation
//! (`REQ-004-05`, `REQ-004-06`, `AC-004-05`, `AC-004-06`, `ADR-0006`).
//!
//! Switching model, provider, or auth level mid-session NEVER mutates or rebuilds the canonical
//! transcript. When a target model lacks a capability (e.g. vision, reasoning blocks, opaque
//! provider-specific part) or a sufficient context window, the adapter produces a target view with
//! inline degradation markers and/or a summarized handoff preview while recording every loss.

use crate::capabilities::ModelCapabilities;
use crate::ir::{CanonicalMessage, ContentPart, MessageRole};
use serde::{Deserialize, Serialize};

/// One recorded lossy conversion produced during a mid-session model/provider switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LossyConversion {
    pub message_index: usize,
    pub part_kind: String,
    pub reason: String,
    pub inline_marker: String,
}

/// Non-mutating result of adapting a canonical transcript for a target provider/model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffOutcome {
    pub target_provider_id: String,
    pub target_model_id: String,
    pub adapted_messages: Vec<CanonicalMessage>,
    pub conversions: Vec<LossyConversion>,
    pub estimated_tokens: u32,
    pub summarized_handoff_recommended: bool,
    pub summarized_handoff_preview: Option<String>,
}

/// Rough deterministic token estimator (~4 chars per token) for pre-flight context window checks.
#[must_use]
pub fn estimate_messages_tokens(messages: &[CanonicalMessage]) -> u32 {
    let mut chars = 0usize;
    for msg in messages {
        chars = chars.saturating_add(16);
        for part in &msg.parts {
            match part {
                ContentPart::Text { text } => chars = chars.saturating_add(text.len()),
                ContentPart::Thinking { text, signature } => {
                    chars = chars
                        .saturating_add(text.len())
                        .saturating_add(signature.as_ref().map_or(0, String::len));
                }
                ContentPart::ImageBase64 { .. } => {
                    // Vision tokens are bounded (~1024 tokens ≈ 4096 chars) regardless of base64 length.
                    chars = chars.saturating_add(4096);
                }
                ContentPart::ToolCall {
                    tool_name,
                    arguments_json,
                    ..
                } => {
                    chars = chars
                        .saturating_add(tool_name.len())
                        .saturating_add(arguments_json.len());
                }
                ContentPart::ToolResult {
                    tool_name, content, ..
                } => {
                    chars = chars
                        .saturating_add(tool_name.len())
                        .saturating_add(content.len());
                }
                ContentPart::Opaque {
                    provider_tag,
                    payload_json,
                } => {
                    chars = chars
                        .saturating_add(provider_tag.len())
                        .saturating_add(payload_json.len());
                }
            }
        }
    }
    u32::try_from(chars.div_ceil(4)).unwrap_or(u32::MAX)
}

/// Adapts `original` canonical messages for `target_provider_id` and `target_caps` without
/// mutating `original`, recording every lossy part degradation inline (`AC-004-05`, `AC-004-06`).
#[must_use]
pub fn adapt_messages_for_target(
    original: &[CanonicalMessage],
    target_provider_id: &str,
    target_caps: &ModelCapabilities,
) -> HandoffOutcome {
    let mut adapted_messages = Vec::with_capacity(original.len());
    let mut conversions = Vec::new();

    for (idx, msg) in original.iter().enumerate() {
        let mut new_parts = Vec::with_capacity(msg.parts.len());
        for part in &msg.parts {
            match part {
                ContentPart::ImageBase64 { mime_type, .. }
                    if target_caps.known && !target_caps.vision =>
                {
                    let marker = format!(
                        "[Lossy conversion: image ({mime_type}) degraded to text because '{}' does not support vision]",
                        target_caps.model_id
                    );
                    conversions.push(LossyConversion {
                        message_index: idx,
                        part_kind: "image_base64".to_string(),
                        reason: format!("target model '{}' lacks vision", target_caps.model_id),
                        inline_marker: marker.clone(),
                    });
                    new_parts.push(ContentPart::Text { text: marker });
                }
                ContentPart::Thinking { text, .. }
                    if target_caps.known && !target_caps.reasoning_effort_supported =>
                {
                    let snippet: String = text.chars().take(120).collect();
                    let marker = format!(
                        "[Lossy conversion: reasoning block flattened for '{}' — {snippet}]",
                        target_caps.model_id
                    );
                    conversions.push(LossyConversion {
                        message_index: idx,
                        part_kind: "thinking".to_string(),
                        reason: format!(
                            "target model '{}' does not preserve native reasoning blocks",
                            target_caps.model_id
                        ),
                        inline_marker: marker.clone(),
                    });
                    new_parts.push(ContentPart::Text { text: marker });
                }
                ContentPart::ToolCall {
                    tool_call_id,
                    tool_name,
                    arguments_json,
                } if target_caps.known && !target_caps.tools => {
                    let marker = format!(
                        "[Lossy conversion: tool_call {tool_name}({tool_call_id})={arguments_json}]"
                    );
                    conversions.push(LossyConversion {
                        message_index: idx,
                        part_kind: "tool_call".to_string(),
                        reason: format!("target model '{}' lacks tool calls", target_caps.model_id),
                        inline_marker: marker.clone(),
                    });
                    new_parts.push(ContentPart::Text { text: marker });
                }
                ContentPart::ToolResult {
                    tool_call_id,
                    tool_name,
                    content,
                    is_error,
                } if target_caps.known && !target_caps.tools => {
                    let status = if *is_error { "error" } else { "ok" };
                    let marker = format!(
                        "[Lossy conversion: tool_result {tool_name}({tool_call_id}, {status}): {content}]"
                    );
                    conversions.push(LossyConversion {
                        message_index: idx,
                        part_kind: "tool_result".to_string(),
                        reason: format!("target model '{}' lacks tool calls", target_caps.model_id),
                        inline_marker: marker.clone(),
                    });
                    new_parts.push(ContentPart::Text { text: marker });
                }
                ContentPart::Opaque {
                    provider_tag,
                    payload_json,
                } if !provider_tag.eq_ignore_ascii_case(target_provider_id) => {
                    let preview: String = payload_json.chars().take(120).collect();
                    let marker = format!(
                        "[Lossy conversion: opaque '{provider_tag}' part degraded for '{target_provider_id}': {preview}]"
                    );
                    conversions.push(LossyConversion {
                        message_index: idx,
                        part_kind: "opaque".to_string(),
                        reason: format!(
                            "opaque part from '{provider_tag}' is unsupported by '{target_provider_id}'"
                        ),
                        inline_marker: marker.clone(),
                    });
                    new_parts.push(ContentPart::Text { text: marker });
                }
                other => new_parts.push(other.clone()),
            }
        }

        let role = if msg.role == MessageRole::Tool && target_caps.known && !target_caps.tools {
            MessageRole::User
        } else {
            msg.role
        };

        adapted_messages.push(CanonicalMessage {
            role,
            parts: new_parts,
            cache_breakpoint: msg.cache_breakpoint && (!target_caps.known || target_caps.caching),
        });
    }

    let estimated_tokens = estimate_messages_tokens(&adapted_messages);
    let summarized_handoff_recommended = target_caps
        .context_window
        .is_some_and(|ctx| estimated_tokens > ctx);
    let summarized_handoff_preview = if summarized_handoff_recommended {
        Some(build_handoff_summary(
            original,
            target_caps.model_id.as_str(),
            estimated_tokens,
            target_caps.context_window.unwrap_or(0),
        ))
    } else {
        None
    };

    HandoffOutcome {
        target_provider_id: target_provider_id.to_string(),
        target_model_id: target_caps.model_id.clone(),
        adapted_messages,
        conversions,
        estimated_tokens,
        summarized_handoff_recommended,
        summarized_handoff_preview,
    }
}

fn build_handoff_summary(
    original: &[CanonicalMessage],
    target_model: &str,
    estimated_tokens: u32,
    target_context_window: u32,
) -> String {
    let mut tool_calls = 0usize;
    let mut user_turns = 0usize;
    let mut assistant_turns = 0usize;
    for msg in original {
        match msg.role {
            MessageRole::User => user_turns += 1,
            MessageRole::Assistant => assistant_turns += 1,
            _ => {}
        }
        for p in &msg.parts {
            if matches!(p, ContentPart::ToolCall { .. }) {
                tool_calls += 1;
            }
        }
    }
    format!(
        "Summarized handoff to {target_model} (history ~{estimated_tokens} tokens exceeds {target_context_window}-token window; original transcript preserved intact: {user_turns} user turns, {assistant_turns} assistant turns, {tool_calls} tool calls)."
    )
}
