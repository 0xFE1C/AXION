//! Declarative Custom Provider Adapter Engine (`Feature 022`, `REQ-022-01`..`03`,
//! `AC-022-01`..`04`, `NFR-022-01`..`04`, `ADR-0024`).
//!
//! Allows users to wire any HTTP/SSE provider declaratively in-app (base URL, method,
//! header templates, body transform, and response/stream path mapping) with bounded,
//! code-execution-free template evaluation, secret-free JSON export/import, last-known-good
//! "wire it yourself" prefill, bounded live tests, and `redb` restart persistence.

use crate::ProviderError;
use crate::ir::CanonicalStreamEvent;
use crate::keychain::{SecretStore, canonical_secret_ref};
use crate::sse::SseParser;
use axion_core::permissions::redact_secrets;
use axion_storage::AxionStore;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Maximum JSON recursion depth accepted in declarative templates (`NFR-022-02`).
pub const MAX_TEMPLATE_DEPTH: usize = 16;

/// Maximum serialized template size in bytes (`NFR-022-02`).
pub const MAX_TEMPLATE_BYTES: usize = 64 * 1024;

/// Default bounded timeout for custom adapter live tests (`NFR-022-04`).
pub const DEFAULT_LIVE_TEST_TIMEOUT_MS: u64 = 15_000;

/// Declarative, shareable custom provider adapter specification (`ADR-0024`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomAdapterDefinition {
    pub schema_version: u32,
    pub adapter_id: String,
    pub provider_id: String,
    pub display_name: String,
    pub base_url: String,
    /// HTTP method (`POST`, `GET`, `PUT`).
    pub method: String,
    /// Header templates (e.g. `Authorization: Bearer {{api_key}}`).
    pub header_templates: BTreeMap<String, String>,
    /// Declarative JSON body template using `{{model}}`, `{{prompt}}`, `{{system}}`.
    pub body_template: Value,
    /// Dot/index JSON path for non-streaming text responses (e.g. `choices.0.message.content`).
    pub response_text_path: String,
    /// Dot/index JSON path for SSE event text deltas (e.g. `choices.0.delta.content`).
    pub stream_event_text_path: String,
    /// Optional SSE termination marker (e.g. `[DONE]`).
    pub stream_done_sentinel: Option<String>,
    /// Opaque OS keychain handle (`None` for local/unauthenticated adapters). Never stores raw keys.
    pub secret_ref: Option<String>,
    /// Bounded request timeout in milliseconds (`NFR-022-04`).
    pub timeout_ms: u64,
    /// Optional documentation reference shown in UI (`REQ-022-03` §8).
    pub docs_url: Option<String>,
}

/// Exact step where a custom adapter live test failed (`AC-022-01`, `REQ-022-01` §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveTestStep {
    Validate,
    SecretLookup,
    BuildRequest,
    Connect,
    HttpStatus,
    StreamParse,
    ResponseMap,
}

/// Structured result of [`CustomAdapterEngine::run_live_test`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveTestReport {
    pub ok: bool,
    pub failing_step: Option<LiveTestStep>,
    pub streamed_text: String,
    pub events: Vec<CanonicalStreamEvent>,
    pub elapsed_ms: u64,
    pub error_message: Option<String>,
    pub warning: Option<String>,
    pub prefill_fallback: Option<CustomAdapterDefinition>,
}

/// Result of exporting a custom adapter as secret-free JSON (`AC-022-02`, `REQ-022-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactedAdapterExport {
    pub json: String,
    pub stripped_secret_fields: Vec<String>,
    pub requires_secret_reentry: bool,
}

/// Result of prefilling "wire it yourself" for a broken built-in provider (`AC-022-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireItYourselfPrefill {
    pub definition: CustomAdapterDefinition,
    pub used_closest_provider_fallback: bool,
    pub source_note: String,
    pub docs_url: String,
}

impl CustomAdapterDefinition {
    /// Validates structural bounds and forbids arbitrary code execution (`NFR-022-02`, `NFR-022-03`).
    pub fn validate(&self) -> Result<(), ProviderError> {
        if self.schema_version == 0 {
            return Err(ProviderError::InvalidConfig(
                "schema_version must be >= 1".into(),
            ));
        }
        if self.adapter_id.trim().is_empty() {
            return Err(ProviderError::InvalidConfig(
                "adapter_id cannot be empty".into(),
            ));
        }
        let url = self.base_url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(ProviderError::InvalidConfig(format!(
                "base_url must start with http:// or https://, got '{url}'"
            )));
        }
        let method = self.method.trim().to_ascii_uppercase();
        if !matches!(method.as_str(), "POST" | "GET" | "PUT") {
            return Err(ProviderError::InvalidConfig(format!(
                "unsupported HTTP method '{}'; allowed: POST, GET, PUT",
                self.method
            )));
        }
        if self.timeout_ms < 100 || self.timeout_ms > 120_000 {
            return Err(ProviderError::InvalidConfig(format!(
                "timeout_ms {} out of safe bounds (100..=120000)",
                self.timeout_ms
            )));
        }
        let serialized = serde_json::to_string(&self.body_template)
            .map_err(|e| ProviderError::InvalidConfig(e.to_string()))?;
        if serialized.len() > MAX_TEMPLATE_BYTES {
            return Err(ProviderError::InvalidConfig(format!(
                "body_template exceeds {MAX_TEMPLATE_BYTES} byte limit"
            )));
        }
        if json_depth(&self.body_template) > MAX_TEMPLATE_DEPTH {
            return Err(ProviderError::InvalidConfig(format!(
                "body_template exceeds max nesting depth {MAX_TEMPLATE_DEPTH}"
            )));
        }
        if contains_forbidden_script_syntax(&serialized) {
            return Err(ProviderError::InvalidConfig(
                "arbitrary script/code execution syntax is forbidden in declarative templates"
                    .into(),
            ));
        }
        for (k, v) in &self.header_templates {
            if k.trim().is_empty() || contains_forbidden_script_syntax(v) {
                return Err(ProviderError::InvalidConfig(format!(
                    "invalid header template for '{k}'"
                )));
            }
        }
        Ok(())
    }

    /// Exports this adapter to secret-free JSON, stripping any literal secrets found in headers,
    /// body, or URL and reporting every removed field (`AC-022-02`, `REQ-022-02` §8, `NFR-022-01`).
    pub fn export_json_redacted(&self) -> Result<RedactedAdapterExport, ProviderError> {
        let mut clean = self.clone();
        let mut stripped = Vec::new();

        // Strip secret_ref value reference is kept symbolic only if non-secret, or cleared for sharing.
        if clean.secret_ref.is_some() {
            clean.secret_ref = None;
            stripped.push("secret_ref".to_string());
        }

        // Scrub literal secrets in headers (replace with `Bearer {{api_key}}` or `{{api_key}}`),
        // leaving declarative `{{api_key}}` placeholders untouched so export -> import is idempotent.
        for (key, val) in &mut clean.header_templates {
            if val.contains("{{api_key}}") {
                continue;
            }
            let key_lower = key.to_ascii_lowercase();
            let looks_auth = key_lower.contains("auth")
                || key_lower.contains("key")
                || key_lower.contains("token")
                || key_lower.contains("secret");
            let redacted = redact_secrets(val);
            if redacted != *val || (looks_auth && !val.is_empty()) {
                if val.to_ascii_lowercase().starts_with("bearer ") {
                    *val = "Bearer {{api_key}}".to_string();
                } else {
                    *val = "{{api_key}}".to_string();
                }
                stripped.push(format!("header:{key}"));
            }
        }

        // Scrub literal secrets in base_url query params.
        let redacted_url = redact_secrets(&clean.base_url);
        if redacted_url != clean.base_url {
            clean.base_url = redacted_url;
            stripped.push("base_url".to_string());
        }

        // Scrub literal secrets inside body_template string leaves.
        scrub_json_secrets(&mut clean.body_template, "body", &mut stripped);

        let json = serde_json::to_string_pretty(&clean)
            .map_err(|e| ProviderError::InvalidConfig(e.to_string()))?;
        let requires_secret_reentry = !stripped.is_empty();
        Ok(RedactedAdapterExport {
            json,
            stripped_secret_fields: stripped,
            requires_secret_reentry,
        })
    }

    /// Imports and validates a custom adapter JSON document, rejecting malformed payloads cleanly
    /// and stripping any accidental embedded secrets (`AC-022-02`, `NFR-022-01`, `NFR-022-03`).
    pub fn import_json_validated(json_str: &str) -> Result<(Self, Vec<String>), ProviderError> {
        if json_str.len() > MAX_TEMPLATE_BYTES * 2 {
            return Err(ProviderError::InvalidConfig(
                "custom adapter JSON exceeds maximum allowed size".into(),
            ));
        }
        let parsed: Self = serde_json::from_str(json_str).map_err(|err| {
            ProviderError::InvalidConfig(format!("invalid custom adapter JSON: {err}"))
        })?;
        parsed.validate()?;
        let exported = parsed.export_json_redacted()?;
        let cleaned: Self = serde_json::from_str(&exported.json)
            .map_err(|err| ProviderError::InvalidConfig(err.to_string()))?;
        Ok((cleaned, exported.stripped_secret_fields))
    }
}

/// Returns a prefilled "wire it yourself" template for a broken built-in provider (`AC-022-03`,
/// `REQ-022-03` §8). If no provider-specific template exists, falls back to the closest
/// OpenAI-compatible template and links the documentation.
#[must_use]
pub fn prefill_wire_it_yourself(provider_id: &str) -> WireItYourselfPrefill {
    let norm = provider_id.trim().to_ascii_lowercase();
    match norm.as_str() {
        "anthropic" | "claude" => WireItYourselfPrefill {
            definition: CustomAdapterDefinition {
                schema_version: 1,
                adapter_id: "custom-anthropic".into(),
                provider_id: "anthropic".into(),
                display_name: "Anthropic Messages (Custom)".into(),
                base_url: "https://api.anthropic.com/v1/messages".into(),
                method: "POST".into(),
                header_templates: BTreeMap::from([
                    ("x-api-key".into(), "{{api_key}}".into()),
                    ("anthropic-version".into(), "2023-06-01".into()),
                    ("content-type".into(), "application/json".into()),
                ]),
                body_template: json!({
                    "model": "{{model}}",
                    "max_tokens": 1024,
                    "stream": true,
                    "messages": [{"role": "user", "content": "{{prompt}}"}]
                }),
                response_text_path: "content.0.text".into(),
                stream_event_text_path: "delta.text".into(),
                stream_done_sentinel: None,
                secret_ref: None,
                timeout_ms: DEFAULT_LIVE_TEST_TIMEOUT_MS,
                docs_url: Some("https://docs.anthropic.com/en/api/messages".into()),
            },
            used_closest_provider_fallback: false,
            source_note: "Prefilled from last known good Anthropic Messages template.".into(),
            docs_url: "https://docs.anthropic.com/en/api/messages".into(),
        },
        "gemini" | "google" => WireItYourselfPrefill {
            definition: CustomAdapterDefinition {
                schema_version: 1,
                adapter_id: "custom-gemini".into(),
                provider_id: "gemini".into(),
                display_name: "Google Gemini Native (Custom)".into(),
                base_url: "https://generativelanguage.googleapis.com/v1beta/models/{{model}}:streamGenerateContent?alt=sse".into(),
                method: "POST".into(),
                header_templates: BTreeMap::from([
                    ("x-goog-api-key".into(), "{{api_key}}".into()),
                    ("content-type".into(), "application/json".into()),
                ]),
                body_template: json!({
                    "contents": [{"role": "user", "parts": [{"text": "{{prompt}}"}]}]
                }),
                response_text_path: "candidates.0.content.parts.0.text".into(),
                stream_event_text_path: "candidates.0.content.parts.0.text".into(),
                stream_done_sentinel: None,
                secret_ref: None,
                timeout_ms: DEFAULT_LIVE_TEST_TIMEOUT_MS,
                docs_url: Some("https://ai.google.dev/api/generate-content".into()),
            },
            used_closest_provider_fallback: false,
            source_note: "Prefilled from last known good Google Gemini Native template.".into(),
            docs_url: "https://ai.google.dev/api/generate-content".into(),
        },
        "kimi" | "moonshot" => WireItYourselfPrefill {
            definition: CustomAdapterDefinition {
                schema_version: 1,
                adapter_id: "custom-kimi-moonshot".into(),
                provider_id: "kimi".into(),
                display_name: "Kimi / Moonshot API (Custom)".into(),
                base_url: "https://api.moonshot.ai/v1/chat/completions".into(),
                method: "POST".into(),
                header_templates: BTreeMap::from([
                    ("Authorization".into(), "Bearer {{api_key}}".into()),
                    ("content-type".into(), "application/json".into()),
                ]),
                body_template: json!({
                    "model": "{{model}}",
                    "stream": true,
                    "messages": [{"role": "user", "content": "{{prompt}}"}]
                }),
                response_text_path: "choices.0.message.content".into(),
                stream_event_text_path: "choices.0.delta.content".into(),
                stream_done_sentinel: Some("[DONE]".into()),
                secret_ref: None,
                timeout_ms: DEFAULT_LIVE_TEST_TIMEOUT_MS,
                docs_url: Some("https://platform.moonshot.ai/docs".into()),
            },
            used_closest_provider_fallback: false,
            source_note: "Prefilled from last known good Moonshot OpenAI-compatible template.".into(),
            docs_url: "https://platform.moonshot.ai/docs".into(),
        },
        "zai" | "glm" | "z.ai" => WireItYourselfPrefill {
            definition: CustomAdapterDefinition {
                schema_version: 1,
                adapter_id: "custom-zai-glm".into(),
                provider_id: "zai".into(),
                display_name: "Z.ai / GLM API (Custom)".into(),
                base_url: "https://api.z.ai/api/paas/v4/chat/completions".into(),
                method: "POST".into(),
                header_templates: BTreeMap::from([
                    ("Authorization".into(), "Bearer {{api_key}}".into()),
                    ("content-type".into(), "application/json".into()),
                ]),
                body_template: json!({
                    "model": "{{model}}",
                    "stream": true,
                    "messages": [{"role": "user", "content": "{{prompt}}"}]
                }),
                response_text_path: "choices.0.message.content".into(),
                stream_event_text_path: "choices.0.delta.content".into(),
                stream_done_sentinel: Some("[DONE]".into()),
                secret_ref: None,
                timeout_ms: DEFAULT_LIVE_TEST_TIMEOUT_MS,
                docs_url: Some("https://docs.z.ai/guides/llm/glm-4.5".into()),
            },
            used_closest_provider_fallback: false,
            source_note: "Prefilled from last known good Z.ai GLM OpenAI-compatible template.".into(),
            docs_url: "https://docs.z.ai/guides/llm/glm-4.5".into(),
        },
        "openai" | "openrouter" | "ollama" => {
            let (base, docs, name) = match norm.as_str() {
                "openrouter" => (
                    "https://openrouter.ai/api/v1/chat/completions",
                    "https://openrouter.ai/docs/api-reference/overview",
                    "OpenRouter (Custom)",
                ),
                "ollama" => (
                    "http://127.0.0.1:11434/v1/chat/completions",
                    "https://github.com/ollama/ollama/blob/main/docs/openai.md",
                    "Ollama Local (Custom)",
                ),
                _ => (
                    "https://api.openai.com/v1/chat/completions",
                    "https://platform.openai.com/docs/api-reference/chat",
                    "OpenAI Chat Completions (Custom)",
                ),
            };
            WireItYourselfPrefill {
                definition: CustomAdapterDefinition {
                    schema_version: 1,
                    adapter_id: format!("custom-{norm}"),
                    provider_id: norm.clone(),
                    display_name: name.into(),
                    base_url: base.into(),
                    method: "POST".into(),
                    header_templates: BTreeMap::from([
                        ("Authorization".into(), "Bearer {{api_key}}".into()),
                        ("content-type".into(), "application/json".into()),
                    ]),
                    body_template: json!({
                        "model": "{{model}}",
                        "stream": true,
                        "messages": [{"role": "user", "content": "{{prompt}}"}]
                    }),
                    response_text_path: "choices.0.message.content".into(),
                    stream_event_text_path: "choices.0.delta.content".into(),
                    stream_done_sentinel: Some("[DONE]".into()),
                    secret_ref: None,
                    timeout_ms: DEFAULT_LIVE_TEST_TIMEOUT_MS,
                    docs_url: Some(docs.into()),
                },
                used_closest_provider_fallback: false,
                source_note: format!("Prefilled from last known good {norm} template."),
                docs_url: docs.into(),
            }
        }
        other => {
            let slug = if other.is_empty() { "provider" } else { other };
            let docs = "https://platform.openai.com/docs/api-reference/chat";
            WireItYourselfPrefill {
                definition: CustomAdapterDefinition {
                    schema_version: 1,
                    adapter_id: format!("custom-{slug}"),
                    provider_id: slug.to_string(),
                    display_name: format!("{slug} (OpenAI-Compatible Fallback)"),
                    base_url: "https://api.example.invalid/v1/chat/completions".into(),
                    method: "POST".into(),
                    header_templates: BTreeMap::from([
                        ("Authorization".into(), "Bearer {{api_key}}".into()),
                        ("content-type".into(), "application/json".into()),
                    ]),
                    body_template: json!({
                        "model": "{{model}}",
                        "stream": true,
                        "messages": [{"role": "user", "content": "{{prompt}}"}]
                    }),
                    response_text_path: "choices.0.message.content".into(),
                    stream_event_text_path: "choices.0.delta.content".into(),
                    stream_done_sentinel: Some("[DONE]".into()),
                    secret_ref: None,
                    timeout_ms: DEFAULT_LIVE_TEST_TIMEOUT_MS,
                    docs_url: Some(docs.into()),
                },
                used_closest_provider_fallback: true,
                source_note: format!(
                    "No built-in template for '{slug}'; started from closest OpenAI-compatible template."
                ),
                docs_url: docs.into(),
            }
        }
    }
}

/// Evaluates declarative placeholders (`{{model}}`, `{{prompt}}`, `{{system}}`, `{{api_key}}`)
/// inside a string without executing any code (`NFR-022-02`).
#[must_use]
pub fn interpolate_declarative(template: &str, vars: &BTreeMap<&str, &str>) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        let placeholder = format!("{{{{{k}}}}}");
        if out.contains(&placeholder) {
            out = out.replace(&placeholder, v);
        }
    }
    out
}

/// Evaluates declarative placeholders recursively across a bounded JSON value (`NFR-022-02`).
pub fn render_body_template(
    template: &Value,
    vars: &BTreeMap<&str, &str>,
    depth: usize,
) -> Result<Value, ProviderError> {
    if depth > MAX_TEMPLATE_DEPTH {
        return Err(ProviderError::InvalidConfig(format!(
            "template evaluation exceeded max depth {MAX_TEMPLATE_DEPTH}"
        )));
    }
    match template {
        Value::String(s) => Ok(Value::String(interpolate_declarative(s, vars))),
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(render_body_template(item, vars, depth + 1)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k.clone(), render_body_template(v, vars, depth + 1)?);
            }
            Ok(Value::Object(out))
        }
        primitive => Ok(primitive.clone()),
    }
}

/// Extracts a string from a JSON object using dot/index path syntax (e.g. `choices.0.delta.content`).
/// Returns `Ok(Some(text))` on match, `Ok(None)` when absent, or `Err` on unsupported path syntax.
pub fn extract_json_path(value: &Value, path: &str) -> Result<Option<String>, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Ok(value.as_str().map(str::to_string));
    }
    if trimmed.contains("$[") || trimmed.contains("..") {
        return Err(format!(
            "unsupported JSON path expression '{trimmed}'; degrading to passthrough"
        ));
    }
    let mut curr = value;
    for segment in trimmed.split('.') {
        if segment.is_empty() {
            return Err(format!("empty segment in JSON path '{trimmed}'"));
        }
        if let Ok(idx) = segment.parse::<usize>() {
            match curr.as_array().and_then(|arr| arr.get(idx)) {
                Some(next) => curr = next,
                None => return Ok(None),
            }
        } else {
            match curr.get(segment) {
                Some(next) => curr = next,
                None => return Ok(None),
            }
        }
    }
    Ok(curr.as_str().map(str::to_string))
}

/// Persists, validates, and runs live streaming tests for custom adapters (`Feature 022`).
#[derive(Debug, Default)]
pub struct CustomAdapterEngine {
    http: reqwest::Client,
}

impl CustomAdapterEngine {
    /// Creates a new custom adapter engine.
    #[must_use]
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::new(),
        }
    }

    /// Saves a validated custom adapter into `AxionStore` (`TABLE_META`, secret-free) and stores
    /// any write-only API key exclusively in [`SecretStore`] (`AC-022-04`, `NFR-022-01`).
    pub fn save_adapter(
        store: &AxionStore,
        secrets: &dyn SecretStore,
        def: CustomAdapterDefinition,
        api_key_write_only: Option<&str>,
    ) -> Result<CustomAdapterDefinition, ProviderError> {
        def.validate()?;
        let exported = def.export_json_redacted()?;
        let mut clean: CustomAdapterDefinition = serde_json::from_str(&exported.json)
            .map_err(|e| ProviderError::InvalidConfig(e.to_string()))?;

        if let Some(raw_key) = api_key_write_only
            && !raw_key.trim().is_empty()
        {
            let handle = canonical_secret_ref(&format!("custom.{}", clean.adapter_id));
            secrets.set_secret(&handle, raw_key.trim())?;
            clean.secret_ref = Some(handle);
        } else if let Some(existing_handle) = def.secret_ref {
            clean.secret_ref = Some(existing_handle);
        }

        let encoded_json = serde_json::to_string(&clean)
            .map_err(|e| ProviderError::InvalidConfig(e.to_string()))?;
        store
            .put_meta(&adapter_meta_key(&clean.adapter_id), &encoded_json)
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        let mut ids = Self::list_adapter_ids(store)?;
        if !ids.contains(&clean.adapter_id) {
            ids.push(clean.adapter_id.clone());
            ids.sort();
            store
                .put_meta(ADAPTER_INDEX_KEY, &ids)
                .map_err(|e| ProviderError::Network(e.to_string()))?;
        }

        Ok(clean)
    }

    /// Loads one persisted custom adapter definition from `AxionStore`.
    pub fn load_adapter(
        store: &AxionStore,
        adapter_id: &str,
    ) -> Result<Option<CustomAdapterDefinition>, ProviderError> {
        let Some(raw_json) = store
            .get_meta::<String>(&adapter_meta_key(adapter_id))
            .map_err(|e| ProviderError::Network(e.to_string()))?
        else {
            return Ok(None);
        };
        let def = serde_json::from_str(&raw_json)
            .map_err(|e| ProviderError::InvalidConfig(e.to_string()))?;
        Ok(Some(def))
    }

    /// Lists all persisted custom adapter definitions from `AxionStore`.
    pub fn list_adapters(
        store: &AxionStore,
    ) -> Result<Vec<CustomAdapterDefinition>, ProviderError> {
        let ids = Self::list_adapter_ids(store)?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(def) = Self::load_adapter(store, &id)? {
                out.push(def);
            }
        }
        Ok(out)
    }

    /// Executes a bounded streaming live test against `def` (`AC-022-01`, `NFR-022-04`).
    /// Never panics on invalid templates or malformed server payloads (`NFR-022-03`); names
    /// the exact failing step and attaches a last-known-good prefill template on failure.
    pub async fn run_live_test(
        &self,
        def: &CustomAdapterDefinition,
        secrets: &dyn SecretStore,
        model_id: &str,
        prompt: &str,
    ) -> LiveTestReport {
        let started = Instant::now();
        let make_err = |step: LiveTestStep, msg: String| LiveTestReport {
            ok: false,
            failing_step: Some(step),
            streamed_text: String::new(),
            events: Vec::new(),
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            error_message: Some(redact_secrets(&msg)),
            warning: None,
            prefill_fallback: Some(prefill_wire_it_yourself(&def.provider_id).definition),
        };

        if let Err(err) = def.validate() {
            return make_err(LiveTestStep::Validate, err.to_string());
        }

        let api_key = match &def.secret_ref {
            Some(handle) => match secrets.get_secret(handle) {
                Ok(Some(v)) => v,
                Ok(None) => {
                    return make_err(
                        LiveTestStep::SecretLookup,
                        format!("keychain secret '{handle}' not found; re-enter API key"),
                    );
                }
                Err(err) => return make_err(LiveTestStep::SecretLookup, err.to_string()),
            },
            None => String::new(),
        };

        let mut vars = BTreeMap::new();
        vars.insert("model", model_id);
        vars.insert("prompt", prompt);
        vars.insert("system", "You are AXION.");
        vars.insert("api_key", api_key.as_str());

        let url = interpolate_declarative(&def.base_url, &vars);
        let body = match render_body_template(&def.body_template, &vars, 0) {
            Ok(v) => v,
            Err(err) => return make_err(LiveTestStep::BuildRequest, err.to_string()),
        };

        let method = match def.method.trim().to_ascii_uppercase().as_str() {
            "GET" => reqwest::Method::GET,
            "PUT" => reqwest::Method::PUT,
            _ => reqwest::Method::POST,
        };
        let mut req_builder = self.http.request(method.clone(), &url);
        for (k, v_tpl) in &def.header_templates {
            let val = interpolate_declarative(v_tpl, &vars);
            req_builder = req_builder.header(k.as_str(), val);
        }
        if method != reqwest::Method::GET {
            req_builder = req_builder.json(&body);
        }

        let timeout = Duration::from_millis(def.timeout_ms.clamp(100, 120_000));
        let send_res = tokio::time::timeout(timeout, req_builder.send()).await;
        let resp = match send_res {
            Ok(Ok(r)) => r,
            Ok(Err(err)) => return make_err(LiveTestStep::Connect, err.to_string()),
            Err(_) => {
                return make_err(
                    LiveTestStep::Connect,
                    format!("live test timed out after {} ms", def.timeout_ms),
                );
            }
        };

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return make_err(
                LiveTestStep::HttpStatus,
                format!(
                    "HTTP {} returned by custom endpoint: {}",
                    status.as_u16(),
                    err_body
                ),
            );
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase();

        let mut events = Vec::new();
        let mut streamed_text = String::new();
        let mut warning = None;

        if content_type.contains("text/event-stream") {
            let mut decoder = SseParser::default();
            let mut byte_stream = resp.bytes_stream();

            let stream_outcome = tokio::time::timeout(timeout, async {
                while let Some(chunk_res) = byte_stream.next().await {
                    let chunk =
                        chunk_res.map_err(|e| (LiveTestStep::StreamParse, e.to_string()))?;
                    let frames = decoder.push_chunk(&chunk);
                    for frame in frames {
                        let data = frame.data.trim();
                        if data.is_empty()
                            || def
                                .stream_done_sentinel
                                .as_deref()
                                .is_some_and(|s| data == s)
                        {
                            continue;
                        }
                        let val: Value = serde_json::from_str(data).map_err(|e| {
                            (
                                LiveTestStep::StreamParse,
                                format!("invalid JSON in SSE frame: {e}"),
                            )
                        })?;
                        match extract_json_path(&val, &def.stream_event_text_path) {
                            Ok(Some(delta)) if !delta.is_empty() => {
                                streamed_text.push_str(&delta);
                                events.push(CanonicalStreamEvent::TextDelta(delta));
                            }
                            Ok(_) => {}
                            Err(warn_msg) => {
                                warning = Some(warn_msg);
                                let passthrough = data.to_string();
                                streamed_text.push_str(&passthrough);
                                events.push(CanonicalStreamEvent::TextDelta(passthrough));
                            }
                        }
                    }
                }
                Ok::<(), (LiveTestStep, String)>(())
            })
            .await;

            match stream_outcome {
                Ok(Ok(())) => {}
                Ok(Err((step, msg))) => return make_err(step, msg),
                Err(_) => {
                    return make_err(
                        LiveTestStep::StreamParse,
                        format!("SSE stream timed out after {} ms", def.timeout_ms),
                    );
                }
            }
        } else {
            let body_text = match tokio::time::timeout(timeout, resp.text()).await {
                Ok(Ok(t)) => t,
                Ok(Err(e)) => return make_err(LiveTestStep::StreamParse, e.to_string()),
                Err(_) => {
                    return make_err(
                        LiveTestStep::StreamParse,
                        format!("response body timed out after {} ms", def.timeout_ms),
                    );
                }
            };
            let val: Value = match serde_json::from_str(&body_text) {
                Ok(v) => v,
                Err(e) => {
                    return make_err(
                        LiveTestStep::ResponseMap,
                        format!("response is not valid JSON: {e}"),
                    );
                }
            };
            match extract_json_path(&val, &def.response_text_path) {
                Ok(Some(text)) => {
                    streamed_text.push_str(&text);
                    events.push(CanonicalStreamEvent::TextDelta(text));
                }
                Ok(None) => {
                    return make_err(
                        LiveTestStep::ResponseMap,
                        format!(
                            "response_text_path '{}' matched no field in payload",
                            def.response_text_path
                        ),
                    );
                }
                Err(warn_msg) => {
                    warning = Some(warn_msg);
                    streamed_text.push_str(&body_text);
                    events.push(CanonicalStreamEvent::TextDelta(body_text));
                }
            }
        }

        if events.is_empty() {
            return make_err(
                LiveTestStep::ResponseMap,
                format!(
                    "no text extracted using stream path '{}'",
                    def.stream_event_text_path
                ),
            );
        }

        events.push(CanonicalStreamEvent::Completed {
            stop_reason: "stop".into(),
        });

        LiveTestReport {
            ok: true,
            failing_step: None,
            streamed_text,
            events,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            error_message: None,
            warning,
            prefill_fallback: None,
        }
    }

    fn list_adapter_ids(store: &AxionStore) -> Result<Vec<String>, ProviderError> {
        store
            .get_meta::<Vec<String>>(ADAPTER_INDEX_KEY)
            .map(|opt| opt.unwrap_or_default())
            .map_err(|e| ProviderError::Network(e.to_string()))
    }
}

const ADAPTER_INDEX_KEY: &str = "custom_adapters:index";

fn adapter_meta_key(adapter_id: &str) -> String {
    format!("custom_adapter:{adapter_id}")
}

fn json_depth(val: &Value) -> usize {
    match val {
        Value::Array(arr) => 1 + arr.iter().map(json_depth).max().unwrap_or(0),
        Value::Object(map) => 1 + map.values().map(json_depth).max().unwrap_or(0),
        _ => 1,
    }
}

fn contains_forbidden_script_syntax(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "eval(",
        "function(",
        "<script",
        "__proto__",
        "process.exit",
        "std::process",
    ]
    .iter()
    .any(|m| lower.contains(m))
}

fn scrub_json_secrets(val: &mut Value, path: &str, stripped: &mut Vec<String>) {
    match val {
        Value::String(s) => {
            let red = redact_secrets(s);
            if red != *s {
                *s = red;
                stripped.push(path.to_string());
            }
        }
        Value::Array(arr) => {
            for (idx, item) in arr.iter_mut().enumerate() {
                scrub_json_secrets(item, &format!("{path}.{idx}"), stripped);
            }
        }
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                let k_low = k.to_ascii_lowercase();
                if (k_low.contains("api_key") || k_low.contains("secret") || k_low == "token")
                    && let Value::String(s) = v
                    && !s.contains("{{api_key}}")
                    && !s.is_empty()
                {
                    *s = "{{api_key}}".to_string();
                    stripped.push(format!("{path}.{k}"));
                    continue;
                }
                scrub_json_secrets(v, &format!("{path}.{k}"), stripped);
            }
        }
        _ => {}
    }
}
