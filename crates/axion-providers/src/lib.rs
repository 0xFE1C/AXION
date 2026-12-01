//! AXION multi-provider, multi-protocol AI Gateway & OS Keychain boundary (`Feature 004`, `ADR-0006`).
//!
//! Implements the Canonical AI IR, capability descriptors, usage/cost accounting, `Retry-After`
//! backoff + fallback profiles, lossless mid-session handoff, deterministic mock provider, and
//! four native wire protocol adapters.

pub mod accounting;
pub mod anthropic;
pub mod capabilities;
pub mod capability_file;
pub mod connections;
pub mod custom_adapter;
pub mod gateway;
pub mod gemini;
pub mod handoff;
pub mod ir;
pub mod keychain;
pub mod mock;
pub mod openai_chat;
pub mod openai_responses;
pub mod playbooks;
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

    /// Upstream HTTP 402 billing/spend-cap limit (`AXION_ERR_GW_SPEND_CAP`).
    #[error("provider spend cap or quota reached: {0}")]
    SpendCap(String),

    /// Upstream HTTP 429 rate limit with optional `Retry-After` delay (`AXION_ERR_GW_RATE_LIMIT`).
    #[error("provider rate limited: {message}")]
    RateLimit {
        message: String,
        retry_after_ms: Option<u64>,
    },

    /// Upstream HTTP 503/529 overload (`AXION_ERR_GW_OVERLOADED`).
    #[error("provider overloaded: {0}")]
    Overloaded(String),

    /// Wire format mismatch or HTTP 400/413/422 error (`AXION_ERR_GW_PROTOCOL_MISMATCH`).
    #[error("wire protocol mismatch: {0}")]
    ProtocolMismatch(String),

    /// Transport or DNS/TLS/5xx failure (`AXION_ERR_GW_NETWORK`).
    #[error("provider network error: {0}")]
    Network(String),

    /// Requested feature unsupported by selected model (`AXION_ERR_GW_CAPABILITY_MISSING`).
    #[error("model capability missing: {0}")]
    CapabilityMissing(String),

    /// Declarative configuration, adapter template, or capability file rejected (`AXION_ERR_GW_INVALID_CONFIG`).
    #[error("invalid provider configuration: {0}")]
    InvalidConfig(String),
}

impl ProviderError {
    /// Returns the canonical `AXION_ERR_*` code from `domain-types.md`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::KeychainUnavailable(_) => "AXION_ERR_KEYCHAIN_UNAVAILABLE",
            Self::Auth(_) => "AXION_ERR_GW_AUTH",
            Self::SpendCap(_) => "AXION_ERR_GW_SPEND_CAP",
            Self::RateLimit { .. } => "AXION_ERR_GW_RATE_LIMIT",
            Self::Overloaded(_) => "AXION_ERR_GW_OVERLOADED",
            Self::ProtocolMismatch(_) => "AXION_ERR_GW_PROTOCOL_MISMATCH",
            Self::Network(_) => "AXION_ERR_GW_NETWORK",
            Self::CapabilityMissing(_) => "AXION_ERR_GW_CAPABILITY_MISSING",
            Self::InvalidConfig(_) => "AXION_ERR_GW_INVALID_CONFIG",
        }
    }

    /// Indicates whether the gateway may retry this failure with backoff.
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::KeychainUnavailable(_)
                | Self::RateLimit { .. }
                | Self::Overloaded(_)
                | Self::Network(_)
        )
    }

    /// Returns the server-supplied `Retry-After` delay in milliseconds if present.
    #[must_use]
    pub const fn retry_after_ms(&self) -> Option<u64> {
        match self {
            Self::RateLimit { retry_after_ms, .. } => *retry_after_ms,
            _ => None,
        }
    }
}
