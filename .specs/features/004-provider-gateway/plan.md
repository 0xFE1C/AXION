# Plan - Feature 004 - Provider gateway

Status: **Implementing (M1 — authorized after G5-M0 approval, 2026-12-01)**
Milestone: M1 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

`crates/axion-providers` implements a unified multi-protocol gateway over four native wire adapters
(`OpenAiChatCompletions`, `OpenAiResponses`, `AnthropicMessages`, `GoogleGeminiNative`) plus Ollama
and custom OpenAI-compatible relays with user-defined base URLs and custom headers. Every adapter
speaks a single Canonical IR (`CanonicalRequest`, `CanonicalMessage`, `ContentPart`,
`CanonicalStreamEvent`) with zero provider-specific types leaking into the domain or transcript.

Feature 004 builds on the S-08 hardened SSE framing and frame parsers by adding:
1. Per-model `ModelCapabilities` descriptors, `ModelChipView` projection, unknown-capability
   disclosure (`"unknown"` + test action), and pre-flight validation enforcing the GPT-5.4 Chat
   Completions tool/reasoning-effort cliff (`AC-004-10`).
2. `SessionUsageMeter` token/USD cost estimation (`"cost unknown"` fallback), `Retry-After`-aware
   exponential backoff retries across `429` / `5xx` / `529`, and ordered `FallbackProfile` failover.
3. Lossless mid-session model/provider handoff (`adapt_messages_for_target`) preserving original
   transcripts untouched, marking lossy part degradations inline (vision, thinking, opaque parts),
   and offering summarized handoff when target context windows are exceeded.
4. `DeterministicMockProvider` implementing the same streaming port as `AiGateway` for repeatable
   end-to-end tool-call and multi-provider tests (`AC-004-09`, `NFR-004-03`).

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | Yes | Local-first (Ollama supported without API keys); transparent usage, cost, and lossy conversion markers. |
| II Architecture | Yes | `ProviderStreamPort` has two implementations: `AiGateway` (HTTP) and `DeterministicMockProvider` (fake/fallback); zero `axion-providers` types in `axion-core`. |
| III Security | Yes | API keys stay in `SecretStore` (OS Keychain / `MemorySecretStore` in tests); never logged or stored in `redb`. |
| IV Connectivity | Yes | API keys, relays, custom headers, and local endpoints work unconditionally; zero L6/L7 paths (ADR-0026). |
| V Quality | Yes | Every AC (`AC-004-01`..`AC-004-10`) has a named automated test in `crates/axion-providers/tests/`. |
| VI Supply chain | Yes | Zero new external crate dependencies added. |
| VII UX | Yes | Unknown capabilities and unavailable tool/effort combos explain themselves on the model chip with a path forward. |
| VIII Governance | Yes | Plan, tasks, code, tests, test-plan, and evidence ledger move together. |

## 3. Architecture and components

- `crates/axion-providers/src/ir.rs`: `CanonicalRequest`, `CanonicalMessage`, `ContentPart` (incl. `Text`, `ImageBase64`, `Thinking`, `ToolCall`, `ToolResult`, `Opaque`), `CanonicalStreamEvent`, `UsageMetrics`, `ProviderEndpoint`.
- `crates/axion-providers/src/capabilities.rs`: `ModelCapabilities`, `ModelPricing`, `ModelChipView`, `resolve_model_capabilities`, `validate_request_capabilities` (`AC-004-10`).
- `crates/axion-providers/src/accounting.rs`: `CostEstimate`, `SessionUsageMeter`, `RetryPolicy`, `parse_retry_after_header`, `FallbackProfile`.
- `crates/axion-providers/src/handoff.rs`: `LossyConversion`, `HandoffOutcome`, `adapt_messages_for_target`.
- `crates/axion-providers/src/mock.rs`: `DeterministicMockProvider` + `ScriptedTurn` (`AC-004-09`, `NFR-004-03`).
- `crates/axion-providers/src/gateway.rs`: `AiGateway` with pre-flight capability guard, `stream_with_retry_and_fallback`, and custom-header propagation across all 4 wire adapters.

## 4. Data model and storage

Canonical messages persist in `redb` (`TABLE_EVENTS`, `TABLE_MESSAGE_VIEWS`) via `axion-storage`;
provider metadata (without plaintext secrets) persists in `TABLE_PROVIDERS` and `TABLE_MODELS` with
opaque OS keychain `secret_ref` identifiers only. See [data-model.md](data-model.md).

## 5. Contracts

- `AiGateway::stream_request(&self, endpoint, req, tx)` — pre-flight capability guard + native wire dispatch.
- `AiGateway::stream_with_retry_and_fallback(&self, profiles, req, policy, tx)` — backoff + `Retry-After` + failover.
- `validate_request_capabilities(protocol, caps, req)` — rejects Chat Completions + tools + non-`Off` reasoning effort when `caps.chat_completions_tools_require_none_reasoning` is set.
- `adapt_messages_for_target(original, target_provider, target_caps)` — pure non-mutating handoff.

## 6. Key decisions (ADR links)

- [ADR-0001 license](../../decisions/ADR-0001-license.md) (ratified G0).
- [ADR-0002 crate layout](../../decisions/ADR-0002-crate-layout.md) (Stage 1 complete in M0-09).
- [ADR-0006 canonical message model](../../decisions/ADR-0006-canonical-message-model.md) (accepted G3).
- [ADR-0026 remove L6/L7](../../decisions/ADR-0026-remove-l6-l7.md) (permanent).

## 7. Test strategy

- `crates/axion-providers/tests/provider_fixtures_and_fuzz.rs`: `TST-004-03`, `TST-004-07`, `TST-004-08`, `TST-004-09` (recorded fixtures, chunk splits, 12,000-eval fuzz, malformed payload preservation).
- `crates/axion-providers/tests/provider_gateway_acceptance.rs`: `TST-004-01` (all 5 provider/relay paths via loopback servers), `TST-004-02` (capability discovery + unknown chip), `TST-004-04` (usage/cost meters + unknown cost + `429 Retry-After` backoff + fallback profile), `TST-004-05` (mid-session model switch + lossy markers + summarized handoff), `TST-004-06` (canonical round-trip + opaque part degradation), `TST-004-09` (deterministic mock provider tool-call turn), `TST-004-10` (GPT-5.4 Chat Completions tool+effort refusal vs Responses pass).

## 8. Fallback implementations and degradation behavior

| Requirement | Implemented fallback / blocked path |
| --- | --- |
| REQ-004-01 | `DeterministicMockProvider` for offline tests; custom `base_url` + `custom_headers` for relays/Ollama. |
| REQ-004-02 | Unknown models resolve to `known = false`, rendering `"Unknown · Test"` on the chip without advertising unsupported features. |
| REQ-004-03 | Unmappable/malformed SSE frames emit `ProviderError::ProtocolMismatch` preserving raw payloads. |
| REQ-004-04 | Unknown model pricing returns `CostEstimate::Unknown` (`"cost unknown"`), tracking token counts only; fallback profiles stay active. |
| REQ-004-05 | Context-window overflow flags `summarized_handoff_recommended = true` with a deterministic summary preview while keeping the original transcript unmodified. |
| REQ-004-06 | Unsupported `ImageBase64`, `Thinking`, or `Opaque` parts degrade to explicit inline `ContentPart::Text` markers recorded in `HandoffOutcome::conversions`. |

## 9. Security and threat notes

Secrets are read strictly from `SecretStore` at HTTP header build time and never written to `redb`,
error messages, logs, or transcripts. All HTTP error bodies are bounded and mapped to typed
`AXION_ERR_GW_*` codes.

## 10. Rollout, migration, rollback

Additive extension to `crates/axion-providers`; zero breaking schema changes to `redb` (`CURRENT_SCHEMA_VERSION` stays `1`).

## 11. Risks and mitigations

- **Live vendor drift:** Fixture tests do not prove live API availability; live provider claims wait for S-09.
- **Pricing staleness:** Built-in pricing table is an estimate and clearly displays `"cost unknown"` for unrecognized models rather than fabricating figures.

## 12. Research references

- [R02 — Provider protocols](../../research/findings/R02-provider-protocols.md)
- [Spike S-08](../../plan/spikes/S-08.md)
