# ADR-0006 — Canonical Message Model and Provider Abstraction

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

Provider protocols differ in parts, reasoning, tool calls, caching, usage, and errors; a mid-session switch must not rebuild the transcript.

## Options considered

- A: one struct per provider (rejected: transcript rebuild, lossy switches).
- B: a canonical part model with adapters and capability descriptors (adopted).
- C: text-only normalization (rejected: loses tools, reasoning, usage, vision).

## Decision

Adopt B. Canonical parts: text, reasoning, tool-call, tool-result, image, usage, error, and an opaque provider part. Each adapter declares a capability descriptor (tools, vision, reasoning effort, context, caching, streaming) shown in the model chip. Responses is the primary OpenAI path; Chat Completions is a compatibility adapter with the GPT-5.4 tool/reasoning-effort cliff enforced (AC-004-10). Error taxonomies are per provider (429 split, 402/413/529, spend-cap).

## Fallback if the decision fails

If a provider needs an unsupported part, degrade it to text with a visible marker and record the loss; never silently drop tool history.

## Consequences

Positive: mid-session switches, honest UI. Negative: adapter maintenance. Follow-ups: recorded fixtures per adapter; ADR-0007 for auth.

## References

- R02 (provider protocols)
- R04 (tool model)
- REQ-004-01..06

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
