# R02 - Provider Protocols

Status: **Covered** for OpenAI Responses, Anthropic Messages, and Gemini generateContent; **Partial**
for Chat Completions streaming minutiae. No live API call was made.
Access date for all sources: 2026-12-01.

## 1. Questions

What are the exact request/streaming shapes, tool calling, reasoning, caching, vision, usage, and
error semantics for each provider, and how do they normalize into one event model?

## 2. Findings

### OpenAI Responses (preferred)

- `create` accepts `input` items, `store`, `stream`, `previous_response_id`, `background`,
  `context_management[{type:"compaction",compact_threshold}]`,
  `prompt_cache_breakpoint{ttl:"30m"|"12h"}`, and `reasoning.encrypted_content` include.
- Streaming is typed SSE: `response.created`, `response.output_text.delta`, `response.completed`,
  `error`.
- OpenAI states Chat Completions "remains supported" but Responses is recommended for new projects.

### OpenAI Chat Completions (compatibility adapter)

- **Capability cliff:** from GPT-5.4, Chat Completions does not support tool calling with
  `reasoning_effort` other than `none`. This must be reflected in the capability descriptor and the
  model chip, not discovered at runtime.

### Anthropic Messages

- `cache_control{type:"ephemeral",ttl:"5m"|"1h"}` at block or top level.
- Usage splits `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`.
- Thinking blocks must be echoed byte-identical.
- `output_config.effort` low -> max; `stop_reason` includes `end_turn`/`stop_sequence`.
- Errors include **402 `billing_error`, 413 `request_too_large`, 529 `overloaded_error`**; a
  spend-cap 429 carries `details.error_code: enforced_spend_limit_reached` and no `retry-after`.

### Gemini

- `contents/parts` with `functionCall`/`functionResponse`; `thoughtSignature` must be replayed.
- Usage: `promptTokenCount`, `candidatesTokenCount`, `thoughtsTokenCount`,
  `cachedContentTokenCount`.
- Implicit caching is on by default with a 4,096-token floor on Gemini 4 (2,048 on 2.5), 95%/90%
  discount, 24h best-effort RAM TTL. Gemini 4 + Interactions API is implicit-only; explicit
  `cachedContents` remains for 2.5/3.x.

### Error taxonomy

OpenAI 429 splits rate limit vs `credit_balance_exhausted` / `*_spend_limit_exceeded`, plus 503
`server_is_overloaded`. Anthropic adds 402/413/529 and spend-cap semantics. AXION must not collapse
these into one "rate limited" state.

## 3. Recommendation

- **Responses-first gateway**; Chat Completions only as a compatibility adapter with the tool +
  reasoning-effort cliff encoded.
- **Per-provider error taxonomy** surfaced in diagnostics and the queue policy.
- **Normalize** into text/reasoning/tool-call/tool-result/usage/error events; keep provider raw
  payloads on unmappable events.
- **Capability descriptor** per model (tools, vision, reasoning effort, context, caching, streaming)
  drives the model chip and the adapter's serialization.
- **A fifth adapter** may be required for Gemini's Interactions API if it diverges from
  generateContent; decide at G3 (ADR-0006).

## 4. Risks and open questions

- Chat Completions tool calling with reasoning is already limited; older models differ.
- Gemini 4 Interactions vs generateContent may force a separate adapter.
- Reasoning payload echo rules differ per provider; lossy conversions must be marked in the
  transcript.
- No live stream was tested; fixtures must be recorded at M1.

## 5. References

- Responses create: https://developers.openai.com/api/reference/resources/responses/methods/create
- Streaming Responses: https://developers.openai.com/api/docs/guides/streaming-responses.md
- Migrate to Responses: https://developers.openai.com/api/docs/guides/migrate-to-responses.md
- Error codes: https://developers.openai.com/api/docs/guides/error-codes.md
- Anthropic Messages: https://platform.claude.com/docs/en/api/messages.md
- Anthropic errors: https://platform.claude.com/docs/en/api/errors.md
- Gemini generateContent: https://aistudio.google.com/api-reference/generate-content
- Gemini caching: https://aistudio.google.com/docs/caching
- Prior input: `docs/research/03-provider-integrations.md` (2026-11-30).

## 6. Acceptance bar

Fixture-based contract replay and deterministic fuzzing completed on 2026-12-01 (S-08 / M0-08); live provider claims remain gated on S-09.

## 7. S-08 Spike Result (2026-12-01, M0-08)

- Recorded token-free wire fixtures in `tests/fixtures/providers/` covering OpenAI Chat Completions, OpenAI Responses, Anthropic Messages, and Google Gemini Native.
- Hardened `SseParser` to buffer raw bytes until `\n` (fixing split multi-byte UTF-8 across TCP chunks) and exposed deterministic frame parsers across all 4 adapters that surface malformed JSON, inline errors, and unmappable events as `ProviderError::ProtocolMismatch` with raw payloads preserved.
- Verified 1-byte..4096-byte chunk split determinism and ran 12,000 fuzz evaluations (8,269 SSE frames) with **0 panics** (`crates/axion-providers/tests/provider_fixtures_and_fuzz.rs`, 9/9 tests green). Full report: [S-08](../../plan/spikes/S-08.md). No live provider claim is made until S-09.
