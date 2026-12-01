# Feature 004 - Provider gateway

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M1 · Depends on: 003 · Personas: P1, P2, P5, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

One provider interface normalizes Chat Completions, Responses, Messages, Gemini, Ollama, relays, and custom adapters into a single event model so any provider can be swapped mid-session.

## 2. Goals and non-goals

### Goals

- Every supported provider streams through one interface.
- Model capabilities are visible in the model chip.
- Usage, cost, and rate limits are tracked per message and session.
- Switching model or provider preserves the transcript.

### Non-goals

- Model training or fine-tuning.
- Billing or resale of provider capacity.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: every supported provider streams through one interface.
- As a knowledge worker (P2), I want the following outcome: model capabilities are visible in the model chip.
- As a privacy-focused user (P5), I want the following outcome: usage, cost, and rate limits are tracked per message and session.
- As a constrained-environment user (P6), I want the following outcome: switching model or provider preserves the transcript.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-004-01 | A single provider interface shall have adapters for OpenAI Chat Completions, OpenAI Responses, Anthropic Messages, Gemini, and Ollama, plus user-defined base URL and headers for relays. | MUST | seed §4.4 |
| REQ-004-02 | The system shall discover or record per-model capabilities (tools, vision, reasoning effort, context window, caching, streaming) and show them in the model chip. | MUST | seed §4.4 |
| REQ-004-03 | Streaming from every provider shall be normalized into one event model (text, reasoning, tool call, usage, error). | MUST | seed §4.4 |
| REQ-004-04 | The system shall track tokens and estimated cost per message and session, retry with backoff, honor rate limits, and support fallback profiles. | MUST | seed §4.4 |
| REQ-004-05 | When the user switches model mid-session, the system shall keep the transcript and document any lossy conversion. | MUST | seed §4.4 |
| REQ-004-06 | The system shall expose a canonical message model rich enough that any provider or level can be swapped mid-session without rebuilding the transcript. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-004-01 | Given each supported provider, when configured with valid credentials or a local endpoint, then a streaming turn completes through the same interface. | REQ-004-01 | fixture contract tests + mock provider |
| AC-004-02 | Given a selected model, when the chip renders, then the known capabilities are shown from discovery or recorded metadata. | REQ-004-02 | fixture contract tests + mock provider |
| AC-004-03 | Given any provider stream, when events arrive, then they map deterministically to text, reasoning, tool-call, usage, and error events. | REQ-004-03 | fixture contract tests + mock provider |
| AC-004-04 | Given requests and responses, when usage and rate limits are observed, then token/cost meters update and retries honor backoff and Retry-After. | REQ-004-04 | fixture contract tests + mock provider |
| AC-004-05 | Given a session with history, when the model changes, then transcript and tool history remain and lossy conversions are marked inline. | REQ-004-05 | fixture contract tests + mock provider |
| AC-004-06 | Given a session, when switching provider or level, then roles, parts, tool calls/results, and usage survive without transcript rebuild. | REQ-004-06 | fixture contract tests + mock provider |
| AC-004-07 | Given recorded fixtures for every adapter, when replayed, then normalized events match the expected snapshots. | REQ-004-03, REQ-004-06 | recorded-fixture contract tests |
| AC-004-08 | Given fuzzed stream chunks, when parsed, then no panic occurs and malformed events surface as errors. | REQ-004-03 | fuzzed stream parser tests |
| AC-004-09 | Given the deterministic mock provider, when an end-to-end test runs, then a full turn with a tool call completes. | REQ-004-01, REQ-004-03 | end-to-end mock provider |
| AC-004-10 | Given a model whose Chat Completions adapter cannot use tools with a non-none reasoning effort, when selected, then the model chip marks that tool/effort combination unavailable and the gateway refuses to send it. | REQ-004-02 | contract test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-004-01 | Stream normalization adds <5 ms per event. | Measured per test strategy and the feature plan |
| NFR-004-02 | Stream parsers have bounded memory. | Measured per test strategy and the feature plan |
| NFR-004-03 | Mock provider is deterministic across runs. | Measured per test strategy and the feature plan |
| NFR-004-04 | No provider-specific type leaks into the canonical model. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- SSE frame split across chunks.
- Invalid tool-call JSON.
- 429 and 5xx responses.
- Proxy interception.
- Cancellation mid-stream.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-004-01 | If a provider HTTP API is unavailable, ship the ladder/manual path from feature 005 and the custom adapter from feature 022. |
| REQ-004-02 | If capabilities are unknown, show 'unknown' with a test action and do not advertise unsupported features. |
| REQ-004-03 | If an event cannot be mapped, preserve the raw payload in an error event and surface it to the user. |
| REQ-004-04 | If cost is unknown, show 'cost unknown' and use token counts only; fallback profiles remain available. |
| REQ-004-05 | If the target model cannot accept the history, offer a summarized handoff and keep the original transcript unchanged. |
| REQ-004-06 | If a provider lacks a part type, degrade that part to text with a visible marker and record the loss. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Model training.
- Billing.
- Hosted gateway service.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- Deferred to G3: Token Harbor is not on the v1 release list; use the custom-adapter escape hatch until its API is specified.
- [NEEDS CLARIFICATION: Canonical part types for future providers (ADR-0006).]

---
Traceability: REQ-004-01, REQ-004-02, REQ-004-03, REQ-004-04, REQ-004-05, REQ-004-06 -> AC-004-01, AC-004-02, AC-004-03, AC-004-04, AC-004-05, AC-004-06, AC-004-07, AC-004-08, AC-004-09, AC-004-10. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
