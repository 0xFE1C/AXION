//! Per-model capability descriptors, UI model-chip projections, and pre-flight request guards
//! (`REQ-004-02`, `AC-004-02`, `AC-004-10`, `ADR-0006`).

use crate::ir::CanonicalRequest;
use crate::{ProviderError, WireProtocol};
use axion_storage::schema::ReasoningEffort;
use serde::{Deserialize, Serialize};

/// Per-million-token USD pricing used for estimated message & session cost meters (`REQ-004-04`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelPricing {
    pub input_usd_per_mtok: f64,
    pub output_usd_per_mtok: f64,
    pub cache_read_usd_per_mtok: f64,
    pub cache_write_usd_per_mtok: f64,
}

/// Discovered or recorded capabilities for a model (`REQ-004-02`, `ADR-0006`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelCapabilities {
    pub model_id: String,
    /// `false` when metadata is absent; UI must render `"unknown"` with a test action rather than
    /// advertising unsupported capabilities (`REQ-004-02` blocked path).
    pub known: bool,
    pub tools: bool,
    pub vision: bool,
    pub reasoning_effort_supported: bool,
    pub context_window: Option<u32>,
    pub caching: bool,
    pub streaming: bool,
    /// Enforces `AC-004-10` (ADR-0006): when `true`, sending tools together with a non-`Off`
    /// reasoning effort over `WireProtocol::OpenAiChatCompletions` is unavailable and refused.
    pub chat_completions_tools_require_none_reasoning: bool,
    pub pricing: Option<ModelPricing>,
}

impl ModelCapabilities {
    /// Returns an honest unknown-capability descriptor that advertises no unverified features.
    #[must_use]
    pub fn unknown(model_id: impl Into<String>) -> Self {
        Self {
            model_id: model_id.into(),
            known: false,
            tools: false,
            vision: false,
            reasoning_effort_supported: false,
            context_window: None,
            caching: false,
            streaming: false,
            chat_completions_tools_require_none_reasoning: false,
            pricing: None,
        }
    }

    /// Formats the context window compactly for the model chip (e.g. `"200k"`, `"1M"`).
    #[must_use]
    pub fn context_badge(&self) -> Option<String> {
        let ctx = self.context_window?;
        if ctx >= 1_000_000 {
            Some(format!("{}M", ctx / 1_000_000))
        } else if ctx >= 1_000 {
            Some(format!("{}k", ctx / 1_000))
        } else {
            Some(format!("{ctx}"))
        }
    }

    /// Builds a UI model-chip projection reflecting known capabilities, unknown fallback, and
    /// `AC-004-10` tool/reasoning-effort availability for the active wire protocol and effort.
    #[must_use]
    pub fn chip_view(
        &self,
        protocol: WireProtocol,
        reasoning_effort: ReasoningEffort,
        tools_requested: bool,
    ) -> ModelChipView {
        if !self.known {
            return ModelChipView {
                model_id: self.model_id.clone(),
                badges: vec!["unknown".to_string()],
                is_unknown: true,
                needs_test_action: true,
                tool_effort_unavailable_reason: None,
            };
        }

        let mut badges = Vec::new();
        if let Some(ctx) = self.context_badge() {
            badges.push(ctx);
        }
        if self.tools {
            badges.push("Tools".to_string());
        }
        if self.vision {
            badges.push("Vision".to_string());
        }
        if self.reasoning_effort_supported {
            badges.push("Reasoning".to_string());
        }
        if self.caching {
            badges.push("Cache".to_string());
        }
        if self.streaming {
            badges.push("Stream".to_string());
        }

        let tool_effort_unavailable_reason = if protocol == WireProtocol::OpenAiChatCompletions
            && self.chat_completions_tools_require_none_reasoning
            && tools_requested
            && reasoning_effort != ReasoningEffort::Off
        {
            badges.push("Tools+Effort Unavailable".to_string());
            Some(format!(
                "{} on Chat Completions cannot combine tools with {:?} reasoning effort; set reasoning effort to Off or switch to OpenAI Responses.",
                self.model_id, reasoning_effort
            ))
        } else {
            None
        };

        ModelChipView {
            model_id: self.model_id.clone(),
            badges,
            is_unknown: false,
            needs_test_action: false,
            tool_effort_unavailable_reason,
        }
    }
}

/// Pure UI projection consumed by the composer model chip (`AC-004-02`, `AC-004-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelChipView {
    pub model_id: String,
    pub badges: Vec<String>,
    pub is_unknown: bool,
    pub needs_test_action: bool,
    pub tool_effort_unavailable_reason: Option<String>,
}

/// Resolves per-model capabilities from optional discovered metadata or recorded catalog entries.
/// Unrecognized models return [`ModelCapabilities::unknown`] rather than guessing (`REQ-004-02`).
#[must_use]
pub fn resolve_model_capabilities(
    model_id: &str,
    discovered: Option<&ModelCapabilities>,
) -> ModelCapabilities {
    if let Some(caps) = discovered {
        return caps.clone();
    }
    let normalized = model_id.trim().to_ascii_lowercase();
    let short = normalized.rsplit('/').next().unwrap_or(&normalized);

    if short.starts_with("gpt-5.4") {
        return ModelCapabilities {
            model_id: model_id.to_string(),
            known: true,
            tools: true,
            vision: true,
            reasoning_effort_supported: true,
            context_window: Some(1_000_000),
            caching: true,
            streaming: true,
            // ADR-0006 / AC-004-10: GPT-5.4 Chat Completions rejects tools with non-none effort.
            chat_completions_tools_require_none_reasoning: true,
            pricing: Some(ModelPricing {
                input_usd_per_mtok: 2.50,
                output_usd_per_mtok: 15.00,
                cache_read_usd_per_mtok: 0.25,
                cache_write_usd_per_mtok: 2.50,
            }),
        };
    }

    if short.starts_with("gpt-5") || short.starts_with("o3") || short.starts_with("o4") {
        return ModelCapabilities {
            model_id: model_id.to_string(),
            known: true,
            tools: true,
            vision: true,
            reasoning_effort_supported: true,
            context_window: Some(400_000),
            caching: true,
            streaming: true,
            chat_completions_tools_require_none_reasoning: false,
            pricing: Some(ModelPricing {
                input_usd_per_mtok: 2.00,
                output_usd_per_mtok: 10.00,
                cache_read_usd_per_mtok: 0.20,
                cache_write_usd_per_mtok: 2.00,
            }),
        };
    }

    if short.starts_with("gpt-4o") {
        return ModelCapabilities {
            model_id: model_id.to_string(),
            known: true,
            tools: true,
            vision: true,
            reasoning_effort_supported: false,
            context_window: Some(128_000),
            caching: true,
            streaming: true,
            chat_completions_tools_require_none_reasoning: false,
            pricing: Some(ModelPricing {
                input_usd_per_mtok: 2.50,
                output_usd_per_mtok: 10.00,
                cache_read_usd_per_mtok: 1.25,
                cache_write_usd_per_mtok: 2.50,
            }),
        };
    }

    if short.starts_with("claude-sonnet-4") || short.starts_with("claude-opus-4") {
        let is_opus = short.starts_with("claude-opus-4");
        return ModelCapabilities {
            model_id: model_id.to_string(),
            known: true,
            tools: true,
            vision: true,
            reasoning_effort_supported: true,
            context_window: Some(200_000),
            caching: true,
            streaming: true,
            chat_completions_tools_require_none_reasoning: false,
            pricing: Some(ModelPricing {
                input_usd_per_mtok: if is_opus { 15.0 } else { 3.0 },
                output_usd_per_mtok: if is_opus { 75.0 } else { 15.0 },
                cache_read_usd_per_mtok: if is_opus { 1.5 } else { 0.30 },
                cache_write_usd_per_mtok: if is_opus { 18.75 } else { 3.75 },
            }),
        };
    }

    if short.starts_with("gemini-2.5") || short.starts_with("gemini-2.0") {
        let is_pro = short.contains("pro");
        return ModelCapabilities {
            model_id: model_id.to_string(),
            known: true,
            tools: true,
            vision: true,
            reasoning_effort_supported: short.starts_with("gemini-2.5"),
            context_window: Some(1_000_000),
            caching: true,
            streaming: true,
            chat_completions_tools_require_none_reasoning: false,
            pricing: Some(ModelPricing {
                input_usd_per_mtok: if is_pro { 1.25 } else { 0.15 },
                output_usd_per_mtok: if is_pro { 10.0 } else { 0.60 },
                cache_read_usd_per_mtok: if is_pro { 0.31 } else { 0.0375 },
                cache_write_usd_per_mtok: if is_pro { 1.25 } else { 0.15 },
            }),
        };
    }

    if short.starts_with("qwen2.5-coder") || short.starts_with("llama3") {
        return ModelCapabilities {
            model_id: model_id.to_string(),
            known: true,
            tools: true,
            vision: false,
            reasoning_effort_supported: false,
            context_window: Some(32_768),
            caching: false,
            streaming: true,
            chat_completions_tools_require_none_reasoning: false,
            pricing: None, // Local / Ollama models have no metered USD pricing ("cost unknown").
        };
    }

    ModelCapabilities::unknown(model_id)
}

/// Pre-flight request capability guard executed before sending any wire request (`AC-004-10`).
pub fn validate_request_capabilities(
    protocol: WireProtocol,
    caps: &ModelCapabilities,
    req: &CanonicalRequest,
) -> Result<(), ProviderError> {
    if protocol == WireProtocol::OpenAiChatCompletions
        && caps.chat_completions_tools_require_none_reasoning
        && !req.tools.is_empty()
        && req.reasoning_effort != ReasoningEffort::Off
    {
        return Err(ProviderError::CapabilityMissing(format!(
            "model '{}' over OpenAI Chat Completions cannot use tools with {:?} reasoning effort (AC-004-10); switch to OpenAI Responses or set reasoning effort to Off",
            req.model_id, req.reasoning_effort
        )));
    }

    if caps.known && !caps.tools && !req.tools.is_empty() {
        return Err(ProviderError::CapabilityMissing(format!(
            "model '{}' does not support tool calls",
            req.model_id
        )));
    }

    Ok(())
}
