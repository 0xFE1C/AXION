//! Canonical protocol-agnostic AI Intermediate Representation (`api.yaml` Section B).

use crate::WireProtocol;
use axion_storage::schema::{ApiProtocol, ReasoningEffort};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maps storage [`ApiProtocol`] to gateway [`WireProtocol`].
#[must_use]
pub const fn from_storage_protocol(proto: ApiProtocol) -> WireProtocol {
    match proto {
        ApiProtocol::OpenAiChatCompletions => WireProtocol::OpenAiChatCompletions,
        ApiProtocol::AnthropicMessages => WireProtocol::AnthropicMessages,
        ApiProtocol::OpenAiResponses => WireProtocol::OpenAiResponses,
        ApiProtocol::GoogleGeminiNative => WireProtocol::GoogleGeminiNative,
    }
}

/// Maps gateway [`WireProtocol`] to storage [`ApiProtocol`].
#[must_use]
pub const fn to_storage_protocol(proto: WireProtocol) -> ApiProtocol {
    match proto {
        WireProtocol::OpenAiChatCompletions => ApiProtocol::OpenAiChatCompletions,
        WireProtocol::AnthropicMessages => ApiProtocol::AnthropicMessages,
        WireProtocol::OpenAiResponses => ApiProtocol::OpenAiResponses,
        WireProtocol::GoogleGeminiNative => ApiProtocol::GoogleGeminiNative,
    }
}

/// Role of a message inside [`CanonicalRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

/// Lossless multimodal & tool content block preserved across all 4 wire adapters (`INV-013`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContentPart {
    Text {
        text: String,
    },
    ImageBase64 {
        mime_type: String,
        data_base64: String,
    },
    Thinking {
        text: String,
        signature: Option<String>,
    },
    ToolCall {
        tool_call_id: String,
        tool_name: String,
        arguments_json: String,
    },
    ToolResult {
        tool_call_id: String,
        tool_name: String,
        content: String,
        is_error: bool,
    },
    /// Opaque provider-specific part preserved in canonical history without leaking provider
    /// Rust types (`ADR-0006`); degraded to text with a visible marker when switching providers.
    Opaque {
        provider_tag: String,
        payload_json: String,
    },
}

/// Single conversation message in Canonical IR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalMessage {
    pub role: MessageRole,
    pub parts: Vec<ContentPart>,
    /// Marks explicit ephemeral prompt cache breakpoint (Anthropic `cache_control`).
    pub cache_breakpoint: bool,
}

/// Protocol-agnostic tool definition passed to any wire adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

/// Unified LLM invocation payload translated by all 4 wire adapters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanonicalRequest {
    pub provider_id: String,
    pub model_id: String,
    pub system_prompt: Option<String>,
    pub system_cache_control: bool,
    /// Stateful continuation handle for OpenAI `/v1/responses`.
    pub previous_response_id: Option<String>,
    pub messages: Vec<CanonicalMessage>,
    pub tools: Vec<ToolSpec>,
    pub reasoning_effort: ReasoningEffort,
    pub reasoning_budget_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub stream: bool,
    /// Enables async background polling on OpenAI `/v1/responses`.
    pub background: bool,
}

/// Normalized token accounting returned at stream completion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageMetrics {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub cache_read_tokens: u32,
    pub cache_creation_tokens: u32,
    pub reasoning_tokens: u32,
}

/// Normalized streaming event emitted by every wire protocol adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CanonicalStreamEvent {
    /// Opaque provider response handle (e.g. OpenAI Responses `resp_*` ID).
    ResponseId(String),
    /// Incremental assistant text token(s).
    TextDelta(String),
    /// Incremental extended thinking / reasoning summary token(s).
    ReasoningDelta(String),
    /// Cryptographic thinking signature (Anthropic extended thinking).
    ThinkingSignature(String),
    /// Beginning of a tool invocation.
    ToolCallStart {
        index: usize,
        tool_call_id: String,
        tool_name: String,
    },
    /// Incremental JSON arguments fragment for an open tool invocation.
    ToolCallArgsDelta {
        index: usize,
        arguments_delta: String,
    },
    /// Final or updated token usage metrics.
    Usage(UsageMetrics),
    /// Terminal event with stop reason (e.g. `"stop"`, `"tool_calls"`, `"end_turn"`).
    Completed { stop_reason: String },
}

/// Runtime provider endpoint configuration passed to wire adapters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderEndpoint {
    pub provider_id: String,
    pub display_name: String,
    pub base_url: String,
    pub protocol: WireProtocol,
    pub secret_ref: Option<String>,
    pub custom_headers: BTreeMap<String, String>,
}

/// Write-only input payload for upserting a provider from Onboarding or Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfigInput {
    pub provider_id: String,
    pub display_name: String,
    pub is_builtin: bool,
    pub enabled: bool,
    pub base_url: String,
    pub protocol: WireProtocol,
    /// Write-only secret routed strictly to OS Keychain; NEVER persisted in `redb`.
    pub api_key_write_only: Option<String>,
    pub custom_headers: BTreeMap<String, String>,
}

/// Live connection probe result surfaced in Onboarding Step 2 & Settings -> Model Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub provider_id: String,
    pub model_id: Option<String>,
    pub ok: bool,
    pub latency_ms: u64,
    pub discovered_models: Vec<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
}

/// Built-in preset provider definition for quick onboarding & Settings setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderPreset {
    pub provider_id: &'static str,
    pub display_name: &'static str,
    pub default_base_url: &'static str,
    pub default_protocol: WireProtocol,
    pub requires_api_key: bool,
}

/// Canonical built-in provider presets supported out-of-the-box (`REQ-GW-01`).
#[must_use]
pub const fn builtin_provider_presets() -> &'static [ProviderPreset] {
    &[
        ProviderPreset {
            provider_id: "openai",
            display_name: "OpenAI",
            default_base_url: "https://api.openai.com/v1",
            default_protocol: WireProtocol::OpenAiResponses,
            requires_api_key: true,
        },
        ProviderPreset {
            provider_id: "anthropic",
            display_name: "Anthropic",
            default_base_url: "https://api.anthropic.com",
            default_protocol: WireProtocol::AnthropicMessages,
            requires_api_key: true,
        },
        ProviderPreset {
            provider_id: "google",
            display_name: "Google Gemini",
            default_base_url: "https://generativelanguage.googleapis.com",
            default_protocol: WireProtocol::GoogleGeminiNative,
            requires_api_key: true,
        },
        ProviderPreset {
            provider_id: "deepseek",
            display_name: "DeepSeek",
            default_base_url: "https://api.deepseek.com/v1",
            default_protocol: WireProtocol::OpenAiChatCompletions,
            requires_api_key: true,
        },
        ProviderPreset {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            default_base_url: "https://openrouter.ai/api/v1",
            default_protocol: WireProtocol::OpenAiChatCompletions,
            requires_api_key: true,
        },
        ProviderPreset {
            provider_id: "ollama",
            display_name: "Ollama (Local)",
            default_base_url: "http://127.0.0.1:11434/v1",
            default_protocol: WireProtocol::OpenAiChatCompletions,
            requires_api_key: false,
        },
        ProviderPreset {
            provider_id: "lmstudio",
            display_name: "LM Studio (Local)",
            default_base_url: "http://127.0.0.1:1234/v1",
            default_protocol: WireProtocol::OpenAiChatCompletions,
            requires_api_key: false,
        },
        ProviderPreset {
            provider_id: "omniroute",
            display_name: "OmniRoute",
            default_base_url: "http://localhost:20128/v1",
            default_protocol: WireProtocol::OpenAiChatCompletions,
            requires_api_key: true,
        },
    ]
}
