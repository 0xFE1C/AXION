//! Token/cost accounting, `Retry-After` backoff policy, and fallback profiles
//! (`REQ-004-04`, `AC-004-04`, `ADR-0006`).

use crate::capabilities::ModelPricing;
use crate::ir::{ProviderEndpoint, UsageMetrics};
use reqwest::header::{HeaderMap, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Estimated monetary cost for a message or session (`REQ-004-04`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum CostEstimate {
    /// Estimated USD cost computed from known per-million-token pricing.
    Known { usd: f64 },
    /// Pricing is unavailable (e.g. local Ollama or unrecognized model); UI shows `"cost unknown"`.
    Unknown,
}

impl CostEstimate {
    /// Formats the estimate for UI status meters (`"$0.0042"` or `"cost unknown"`).
    #[must_use]
    pub fn display_label(&self) -> String {
        match self {
            Self::Known { usd } => format!("${usd:.4}"),
            Self::Unknown => "cost unknown".to_string(),
        }
    }
}

/// Computes estimated USD cost from normalized [`UsageMetrics`] and optional [`ModelPricing`].
#[must_use]
pub fn estimate_usage_cost(usage: &UsageMetrics, pricing: Option<&ModelPricing>) -> CostEstimate {
    let Some(p) = pricing else {
        return CostEstimate::Unknown;
    };
    let uncached_input = usage.input_tokens.saturating_sub(usage.cache_read_tokens);
    let input_cost = (f64::from(uncached_input) / 1_000_000.0) * p.input_usd_per_mtok;
    let cache_read_cost =
        (f64::from(usage.cache_read_tokens) / 1_000_000.0) * p.cache_read_usd_per_mtok;
    let cache_write_cost =
        (f64::from(usage.cache_creation_tokens) / 1_000_000.0) * p.cache_write_usd_per_mtok;
    let output_cost = (f64::from(usage.output_tokens) / 1_000_000.0) * p.output_usd_per_mtok;
    CostEstimate::Known {
        usd: input_cost + cache_read_cost + cache_write_cost + output_cost,
    }
}

/// Per-message accounting snapshot recorded by [`SessionUsageMeter`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageUsageRecord {
    pub provider_id: String,
    pub model_id: String,
    pub usage: UsageMetrics,
    pub cost: CostEstimate,
}

/// Cumulative token, cost, and rate-limit meter for a single session (`AC-004-04`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionUsageMeter {
    pub messages: Vec<MessageUsageRecord>,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_cache_read_tokens: u64,
    pub total_cache_creation_tokens: u64,
    pub total_reasoning_tokens: u64,
    pub known_cost_usd: f64,
    pub has_unknown_cost_turn: bool,
    pub rate_limit_hits: u32,
    pub last_retry_after_ms: Option<u64>,
}

impl SessionUsageMeter {
    /// Records one completed message's usage & cost into the session meter.
    pub fn record_turn(
        &mut self,
        provider_id: impl Into<String>,
        model_id: impl Into<String>,
        usage: UsageMetrics,
        pricing: Option<&ModelPricing>,
    ) -> CostEstimate {
        let cost = estimate_usage_cost(&usage, pricing);
        self.total_input_tokens = self
            .total_input_tokens
            .saturating_add(u64::from(usage.input_tokens));
        self.total_output_tokens = self
            .total_output_tokens
            .saturating_add(u64::from(usage.output_tokens));
        self.total_cache_read_tokens = self
            .total_cache_read_tokens
            .saturating_add(u64::from(usage.cache_read_tokens));
        self.total_cache_creation_tokens = self
            .total_cache_creation_tokens
            .saturating_add(u64::from(usage.cache_creation_tokens));
        self.total_reasoning_tokens = self
            .total_reasoning_tokens
            .saturating_add(u64::from(usage.reasoning_tokens));

        match cost {
            CostEstimate::Known { usd } => self.known_cost_usd += usd,
            CostEstimate::Unknown => self.has_unknown_cost_turn = true,
        }

        self.messages.push(MessageUsageRecord {
            provider_id: provider_id.into(),
            model_id: model_id.into(),
            usage,
            cost,
        });
        cost
    }

    /// Records an observed rate-limit event and its parsed `Retry-After` delay if present.
    pub fn record_rate_limit(&mut self, retry_after_ms: Option<u64>) {
        self.rate_limit_hits = self.rate_limit_hits.saturating_add(1);
        self.last_retry_after_ms = retry_after_ms;
    }

    /// Returns cumulative session cost (`CostEstimate::Unknown` when any turn lacked pricing or
    /// no priced turns have been recorded yet).
    #[must_use]
    pub fn total_cost(&self) -> CostEstimate {
        if self.messages.is_empty() || self.has_unknown_cost_turn {
            CostEstimate::Unknown
        } else {
            CostEstimate::Known {
                usd: self.known_cost_usd,
            }
        }
    }
}

/// Parses an HTTP `Retry-After` header (integer/fractional seconds or millisecond header
/// `retry-after-ms`) into milliseconds (`AC-004-04`).
#[must_use]
pub fn parse_retry_after_header(headers: &HeaderMap) -> Option<u64> {
    if let Some(raw_ms) = headers
        .get("retry-after-ms")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        && let Ok(ms) = raw_ms.parse::<u64>()
    {
        return Some(ms);
    }
    let raw = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(secs) = raw.parse::<u64>() {
        return Some(secs.saturating_mul(1000));
    }
    if let Ok(secs_f) = raw.parse::<f64>()
        && secs_f.is_finite()
        && secs_f >= 0.0
    {
        let ms = (secs_f * 1000.0).round();
        if ms >= 0.0 && ms <= (u64::MAX as f64) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return Some(ms as u64);
        }
    }
    None
}

/// Bounded exponential backoff policy honoring server-provided `Retry-After` delays (`AC-004-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_backoff_ms: 250,
            max_backoff_ms: 8_000,
        }
    }
}

impl RetryPolicy {
    /// Computes the delay before retry `attempt` (`0`-indexed), preferring `retry_after_ms` when
    /// provided by the upstream server and clamping to `max_backoff_ms`.
    #[must_use]
    pub fn delay_for(&self, attempt: u32, retry_after_ms: Option<u64>) -> Duration {
        let shift = attempt.min(16);
        let exp = self
            .base_backoff_ms
            .saturating_mul(1u64.checked_shl(shift).unwrap_or(u64::MAX));
        let chosen = match retry_after_ms {
            Some(server_ms) => server_ms.max(exp),
            None => exp,
        };
        Duration::from_millis(chosen.min(self.max_backoff_ms))
    }
}

/// Target `(endpoint, model_id)` pair inside an ordered fallback chain (`REQ-004-04`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackTarget {
    pub endpoint: ProviderEndpoint,
    pub model_id: String,
}

/// Ordered list of provider/model targets tried in sequence when retries exhaust (`AC-004-04`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackProfile {
    pub name: String,
    pub targets: Vec<FallbackTarget>,
}

/// Execution telemetry returned by [`crate::gateway::AiGateway::stream_with_retry_and_fallback`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayAttemptSummary {
    pub served_by_provider_id: String,
    pub served_by_model_id: String,
    pub total_attempts: u32,
    pub fallback_used: bool,
    pub observed_retry_after_ms: Vec<u64>,
    pub observed_delays_ms: Vec<u64>,
}
