//! Unified [`AiGateway`] dispatching Canonical AI IR across all 4 native wire protocols.

use crate::accounting::{FallbackProfile, GatewayAttemptSummary, RetryPolicy};
use crate::anthropic::{ANTHROPIC_VERSION, stream_anthropic_messages};
use crate::capabilities::{
    ModelCapabilities, resolve_model_capabilities, validate_request_capabilities,
};
use crate::gemini::stream_gemini_native;
use crate::ir::{
    CanonicalRequest, CanonicalStreamEvent, ConnectionTestResult, ProviderEndpoint,
    from_storage_protocol,
};
use crate::keychain::SecretStore;
use crate::mock::DeterministicMockProvider;
use crate::openai_chat::{map_http_status, stream_openai_chat, test_openai_compatible_connection};
use crate::openai_responses::invoke_openai_responses;
use crate::{ProviderError, WireProtocol};
use axion_storage::schema::ProviderRecord;
use reqwest::Client;
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Multi-protocol AI Gateway client owned by `axion-core`.
#[derive(Clone)]
pub struct AiGateway {
    client: Client,
    secrets: Arc<dyn SecretStore>,
}

impl std::fmt::Debug for AiGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiGateway").finish_non_exhaustive()
    }
}

impl AiGateway {
    /// Constructs a new gateway backed by `secrets` (OS Keychain in production).
    pub fn new(secrets: Arc<dyn SecretStore>) -> Result<Self, ProviderError> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|err| ProviderError::Network(err.to_string()))?;
        Ok(Self { client, secrets })
    }

    /// Converts a persisted [`ProviderRecord`] into an executable [`ProviderEndpoint`].
    #[must_use]
    pub fn endpoint_from_record(rec: &ProviderRecord) -> ProviderEndpoint {
        ProviderEndpoint {
            provider_id: rec.provider_id.clone(),
            display_name: rec.display_name.clone(),
            base_url: rec.base_url.clone(),
            protocol: from_storage_protocol(rec.api_protocol),
            secret_ref: rec.secret_ref.clone(),
            custom_headers: rec.custom_headers.clone(),
        }
    }

    /// Dispatches `req` through the endpoint's configured native wire protocol (`INV-013`),
    /// enforcing pre-flight capability guards (`AC-004-10`) before touching the network.
    pub async fn stream_request(
        &self,
        endpoint: &ProviderEndpoint,
        req: &CanonicalRequest,
        tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
    ) -> Result<(), ProviderError> {
        let caps = resolve_model_capabilities(&req.model_id, None);
        self.stream_request_with_capabilities(endpoint, req, &caps, tx)
            .await
    }

    /// Dispatches `req` using explicit discovered/recorded [`ModelCapabilities`] (`AC-004-10`).
    pub async fn stream_request_with_capabilities(
        &self,
        endpoint: &ProviderEndpoint,
        req: &CanonicalRequest,
        caps: &ModelCapabilities,
        tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
    ) -> Result<(), ProviderError> {
        validate_request_capabilities(endpoint.protocol, caps, req)?;
        match endpoint.protocol {
            WireProtocol::OpenAiChatCompletions => {
                stream_openai_chat(&self.client, endpoint, self.secrets.as_ref(), req, tx).await
            }
            WireProtocol::AnthropicMessages => {
                stream_anthropic_messages(&self.client, endpoint, self.secrets.as_ref(), req, tx)
                    .await
            }
            WireProtocol::OpenAiResponses => {
                invoke_openai_responses(&self.client, endpoint, self.secrets.as_ref(), req, tx)
                    .await
            }
            WireProtocol::GoogleGeminiNative => {
                stream_gemini_native(&self.client, endpoint, self.secrets.as_ref(), req, tx).await
            }
        }
    }

    /// Executes `req` across an ordered [`FallbackProfile`] with exponential backoff honoring
    /// `Retry-After` on retryable errors (`429`, `503`/`529`, network) (`REQ-004-04`, `AC-004-04`).
    pub async fn stream_with_retry_and_fallback(
        &self,
        profile: &FallbackProfile,
        req: &CanonicalRequest,
        policy: RetryPolicy,
        tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
    ) -> Result<GatewayAttemptSummary, ProviderError> {
        if profile.targets.is_empty() {
            return Err(ProviderError::CapabilityMissing(format!(
                "fallback profile '{}' has no configured targets",
                profile.name
            )));
        }

        let mut total_attempts: u32 = 0;
        let mut observed_retry_after_ms = Vec::new();
        let mut observed_delays_ms = Vec::new();
        let mut last_err: Option<ProviderError> = None;

        for (target_idx, target) in profile.targets.iter().enumerate() {
            let mut target_req = req.clone();
            target_req.provider_id = target.endpoint.provider_id.clone();
            target_req.model_id = target.model_id.clone();

            for attempt in 0..=policy.max_retries {
                total_attempts = total_attempts.saturating_add(1);
                match self
                    .stream_request(&target.endpoint, &target_req, tx.clone())
                    .await
                {
                    Ok(()) => {
                        return Ok(GatewayAttemptSummary {
                            served_by_provider_id: target.endpoint.provider_id.clone(),
                            served_by_model_id: target.model_id.clone(),
                            total_attempts,
                            fallback_used: target_idx > 0,
                            observed_retry_after_ms,
                            observed_delays_ms,
                        });
                    }
                    Err(err) => {
                        if let Some(ra) = err.retry_after_ms() {
                            observed_retry_after_ms.push(ra);
                        }
                        let should_retry = err.is_retryable() && attempt < policy.max_retries;
                        if should_retry {
                            let delay = policy.delay_for(attempt, err.retry_after_ms());
                            observed_delays_ms
                                .push(u64::try_from(delay.as_millis()).unwrap_or(u64::MAX));
                            tokio::time::sleep(delay).await;
                            last_err = Some(err);
                            continue;
                        }
                        last_err = Some(err);
                        break;
                    }
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            ProviderError::Network("all fallback targets failed without diagnostic".to_string())
        }))
    }

    /// Runs a deterministic turn against [`DeterministicMockProvider`] with the same pre-flight
    /// capability check enforced by [`Self::stream_request`] (`AC-004-09`, `AC-004-10`).
    pub async fn stream_via_mock(
        mock: &DeterministicMockProvider,
        endpoint: &ProviderEndpoint,
        req: &CanonicalRequest,
        tx: mpsc::Sender<Result<CanonicalStreamEvent, ProviderError>>,
    ) -> Result<(), ProviderError> {
        let caps = resolve_model_capabilities(&req.model_id, None);
        validate_request_capabilities(endpoint.protocol, &caps, req)?;
        mock.stream_request(endpoint, req, tx).await
    }

    /// Performs a live one-click **Test Connection** against any configured provider endpoint.
    pub async fn test_connection(&self, endpoint: &ProviderEndpoint) -> ConnectionTestResult {
        match endpoint.protocol {
            WireProtocol::OpenAiChatCompletions | WireProtocol::OpenAiResponses => {
                test_openai_compatible_connection(&self.client, endpoint, self.secrets.as_ref())
                    .await
            }
            WireProtocol::AnthropicMessages => self.test_anthropic_connection(endpoint).await,
            WireProtocol::GoogleGeminiNative => self.test_gemini_connection(endpoint).await,
        }
    }

    /// Probes local Ollama (`http://127.0.0.1:11434/api/tags`) with a fast 700ms timeout for Onboarding Step 2.
    pub async fn detect_local_ollama(&self) -> Vec<String> {
        let Ok(resp) = self
            .client
            .get("http://127.0.0.1:11434/api/tags")
            .timeout(Duration::from_millis(700))
            .send()
            .await
        else {
            return vec![];
        };
        if !resp.status().is_success() {
            return vec![];
        }
        resp.json::<Value>()
            .await
            .ok()
            .and_then(|v| {
                v.get("models").and_then(Value::as_array).map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("name").and_then(Value::as_str).map(String::from))
                        .collect()
                })
            })
            .unwrap_or_default()
    }

    async fn test_anthropic_connection(&self, endpoint: &ProviderEndpoint) -> ConnectionTestResult {
        let started = Instant::now();
        let base = endpoint.base_url.trim_end_matches('/');
        let url = if base.ends_with("/v1") {
            format!("{base}/models")
        } else {
            format!("{base}/v1/models")
        };

        let mut req = self
            .client
            .get(&url)
            .header("anthropic-version", ANTHROPIC_VERSION);
        if let Some(ref secret_ref) = endpoint.secret_ref
            && let Ok(Some(key)) = self.secrets.get_secret(secret_ref)
        {
            req = req.header("x-api-key", key);
        }

        match req.send().await {
            Ok(resp) => {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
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
                let models = serde_json::from_str::<Value>(&body)
                    .ok()
                    .and_then(|v| {
                        v.get("data").and_then(Value::as_array).map(|arr| {
                            arr.iter()
                                .filter_map(|m| {
                                    m.get("id").and_then(Value::as_str).map(String::from)
                                })
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                ConnectionTestResult {
                    provider_id: endpoint.provider_id.clone(),
                    model_id: None,
                    ok: true,
                    latency_ms,
                    discovered_models: models,
                    error_code: None,
                    error_message: None,
                }
            }
            Err(err) => ConnectionTestResult {
                provider_id: endpoint.provider_id.clone(),
                model_id: None,
                ok: false,
                latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                discovered_models: vec![],
                error_code: Some("AXION_ERR_GW_NETWORK".to_string()),
                error_message: Some(err.to_string()),
            },
        }
    }

    async fn test_gemini_connection(&self, endpoint: &ProviderEndpoint) -> ConnectionTestResult {
        let started = Instant::now();
        let url = format!("{}/v1beta/models", endpoint.base_url.trim_end_matches('/'));
        let mut req = self.client.get(&url);
        if let Some(ref secret_ref) = endpoint.secret_ref
            && let Ok(Some(key)) = self.secrets.get_secret(secret_ref)
        {
            req = req.header("x-goog-api-key", key);
        }

        match req.send().await {
            Ok(resp) => {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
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
                let models = serde_json::from_str::<Value>(&body)
                    .ok()
                    .and_then(|v| {
                        v.get("models").and_then(Value::as_array).map(|arr| {
                            arr.iter()
                                .filter_map(|m| {
                                    m.get("name")
                                        .and_then(Value::as_str)
                                        .map(|s| s.trim_start_matches("models/").to_string())
                                })
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                ConnectionTestResult {
                    provider_id: endpoint.provider_id.clone(),
                    model_id: None,
                    ok: true,
                    latency_ms,
                    discovered_models: models,
                    error_code: None,
                    error_message: None,
                }
            }
            Err(err) => ConnectionTestResult {
                provider_id: endpoint.provider_id.clone(),
                model_id: None,
                ok: false,
                latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                discovered_models: vec![],
                error_code: Some("AXION_ERR_GW_NETWORK".to_string()),
                error_message: Some(err.to_string()),
            },
        }
    }
}
