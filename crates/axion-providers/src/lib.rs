//! AXION multi-provider, multi-protocol AI Gateway & OS Keychain boundary.
//!
//! Implements the Canonical AI IR and four native wire protocol adapters defined
//! in `.agent/specs/03-contracts/api.yaml` (Section B).

pub mod anthropic;
pub mod gateway;
pub mod gemini;
pub mod ir;
pub mod keychain;
pub mod openai_chat;
pub mod openai_responses;
pub mod sse;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Supported native wire protocols for AXION's AI Gateway (`INV-013`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireProtocol {
    /// OpenAI Chat Completions (`/v1/chat/completions`).
    OpenAiChatCompletions,
    /// Anthropic Messages (`/v1/messages` with content blocks, thinking, `cache_control`).
    AnthropicMessages,
    /// OpenAI Responses (`/v1/responses` stateful items, reasoning, background polling).
    OpenAiResponses,
    /// Google Gemini Native (`/v1beta/models/{model}:streamGenerateContent?alt=sse`).
    GoogleGeminiNative,
}

/// Canonical typed errors emitted by `axion-providers`, mapped to `AXION_ERR_GW_*`.
#[derive(Debug, Error)]
pub enum ProviderError {
    /// OS Keychain locked or unavailable (`AXION_ERR_KEYCHAIN_UNAVAILABLE`).
    #[error("OS keychain unavailable: {0}")]
    KeychainUnavailable(String),

    /// Upstream HTTP 401/403 authentication failure (`AXION_ERR_GW_AUTH`).
    #[error("provider authentication rejected: {0}")]
    Auth(String),

    /// Upstream HTTP 429 rate limit (`AXION_ERR_GW_RATE_LIMIT`).
    #[error("provider rate limited: {0}")]
    RateLimit(String),

    /// Wire format mismatch (`AXION_ERR_GW_PROTOCOL_MISMATCH`).
    #[error("wire protocol mismatch: {0}")]
    ProtocolMismatch(String),

    /// Transport or DNS/TLS failure (`AXION_ERR_GW_NETWORK`).
    #[error("provider network error: {0}")]
    Network(String),

    /// Requested feature unsupported by selected model (`AXION_ERR_GW_CAPABILITY_MISSING`).
    #[error("model capability missing: {0}")]
    CapabilityMissing(String),
}

impl ProviderError {
    /// Returns the canonical `AXION_ERR_*` code from `domain-types.md`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::KeychainUnavailable(_) => "AXION_ERR_KEYCHAIN_UNAVAILABLE",
            Self::Auth(_) => "AXION_ERR_GW_AUTH",
            Self::RateLimit(_) => "AXION_ERR_GW_RATE_LIMIT",
            Self::ProtocolMismatch(_) => "AXION_ERR_GW_PROTOCOL_MISMATCH",
            Self::Network(_) => "AXION_ERR_GW_NETWORK",
            Self::CapabilityMissing(_) => "AXION_ERR_GW_CAPABILITY_MISSING",
        }
    }

    /// Indicates whether the Hyper-Harness may retry this failure with backoff.
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::KeychainUnavailable(_) | Self::RateLimit(_) | Self::Network(_)
        )
    }
}
