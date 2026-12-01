//! Deterministic mock provider adapter (`AC-004-09`, `NFR-004-03`, Constitution Art. II.6).
//!
//! Provides a repeatable, zero-network implementation of [`crate::gateway::ProviderStreamPort`]
//! supporting scripted multi-turn responses (reasoning, text, tool calls, usage) and simulated
//! rate-limit/network faults for end-to-end testing.

use crate::ProviderError;
use crate::ir::{CanonicalRequest, CanonicalStreamEvent, ProviderEndpoint, UsageMetrics};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// One deterministic scripted response emitted by [`DeterministicMockProvider`].
#[derive(Debug, Clone)]
pub enum ScriptedTurn {
    /// Emits the listed canonical events in order.
    Events(Vec<CanonicalStreamEvent>),
    /// Fails with a deterministic [`ProviderError`] before emitting events.
    Fail(ProviderErrorKind),
}

/// Cloneable error blueprint for [`ScriptedTurn::Fail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderErrorKind {
    RateLimit {
        message: String,
        retry_after_ms: Option<u64>,
    },
    Network(String),
    Auth(String),
}

impl ProviderErrorKind {
    fn into_error(self) -> ProviderError {
        match self {
            Self::RateLimit {
                message,
                retry_after_ms,
            } => ProviderError::RateLimit {
                message,
                retry_after_ms,
            },
            Self::Network(msg) => ProviderError::Network(msg),
            Self::Auth(msg) => ProviderError::Auth(msg),
        }
    }
}

/// Deterministic offline provider implementing the same streaming contract as [`crate::gateway::AiGateway`].
#[derive(Debug, Clone)]
pub struct DeterministicMockProvider {
    turns: Arc<Mutex<VecDeque<ScriptedTurn>>>,
    recorded_requests: Arc<Mutex<Vec<(String, String)>>>,
}

impl DeterministicMockProvider {
    /// Creates a mock provider preloaded with an ordered queue of scripted turns.
    #[must_use]
    pub fn with_turns(turns: Vec<ScriptedTurn>) -> Self {
        Self {
            turns: Arc::new(Mutex::new(VecDeque::from(turns))),
            recorded_requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Creates a standard deterministic turn that emits reasoning, text, a tool call, usage,
    /// and completion — suitable for `AC-004-09` end-to-end tool-call tests.
    #[must_use]
    pub fn standard_tool_call_turn(
        tool_name: &str,
        arguments_json: &str,
        text: &str,
    ) -> ScriptedTurn {
        ScriptedTurn::Events(vec![
            CanonicalStreamEvent::ResponseId("mock_resp_001".to_string()),
            CanonicalStreamEvent::ReasoningDelta("Evaluating tool call plan...".to_string()),
            CanonicalStreamEvent::TextDelta(text.to_string()),
            CanonicalStreamEvent::ToolCallStart {
                index: 0,
                tool_call_id: "mock_call_001".to_string(),
                tool_name: tool_name.to_string(),
            },
            CanonicalStreamEvent::ToolCallArgsDelta {
                index: 0,
                arguments_delta: arguments_json.to_string(),
            },
            CanonicalStreamEvent::Usage(UsageMetrics {
                input_tokens: 120,
                output_tokens: 45,
                cache_read_tokens: 0,
                cache_creation_tokens: 0,
                reasoning_tokens: 15,
            }),
            CanonicalStreamEvent::Completed {
                stop_reason: "tool_calls".to_string(),
            },
        ])
    }

    /// Returns `(provider_id, model_id)` pairs received so far.
    #[must_use]
    pub fn recorded_requests(&self) -> Vec<(String, String)> {
        self.recorded_requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Streams the next scripted turn into `tx`.
    pub async fn stream_request(
        &self,
        endpoint: &ProviderEndpoint,
        req: &CanonicalRequest,
        tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
    ) -> Result<(), ProviderError> {
        self.recorded_requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((endpoint.provider_id.clone(), req.model_id.clone()));

        let next = self
            .turns
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front();

        match next {
            Some(ScriptedTurn::Events(events)) => {
                for ev in events {
                    let _ = tx.send(Ok(ev)).await;
                }
                Ok(())
            }
            Some(ScriptedTurn::Fail(kind)) => Err(kind.into_error()),
            None => {
                // Default deterministic echo fallback if queue is exhausted.
                let prompt = req
                    .messages
                    .last()
                    .and_then(|m| {
                        m.parts.iter().find_map(|p| match p {
                            crate::ir::ContentPart::Text { text } => Some(text.as_str()),
                            _ => None,
                        })
                    })
                    .unwrap_or("");
                let _ = tx
                    .send(Ok(CanonicalStreamEvent::TextDelta(format!(
                        "[mock:{}/{}] {prompt}",
                        endpoint.provider_id, req.model_id
                    ))))
                    .await;
                let _ = tx
                    .send(Ok(CanonicalStreamEvent::Usage(UsageMetrics {
                        input_tokens: 32,
                        output_tokens: 16,
                        cache_read_tokens: 0,
                        cache_creation_tokens: 0,
                        reasoning_tokens: 0,
                    })))
                    .await;
                let _ = tx
                    .send(Ok(CanonicalStreamEvent::Completed {
                        stop_reason: "stop".to_string(),
                    }))
                    .await;
                Ok(())
            }
        }
    }
}
