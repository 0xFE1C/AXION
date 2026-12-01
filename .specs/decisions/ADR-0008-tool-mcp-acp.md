# ADR-0008 — Tool Schema, MCP, and ACP Strategy

Status: **Accepted (G3, 2026-12-01)** · Date: 2026-12-01 · Deciders: engineering, product owner

## Context and decision drivers

The hand-rolled mcp.rs is five revisions behind, cannot parse SSE, has no correlation, and trusts annotations.

## Options considered

- A: patch mcp.rs (rejected: wrong architecture, unbounded effort).
- B: adopt rmcp 3.12, ACP v1, and Agent Skills with host-side permissions (adopted).
- C: MCP only, no ACP (rejected: loses external-agent interop).

## Decision

Adopt B. Tools declare name, JSON schema, permission class, timeout, and output limit. MCP uses rmcp 3.12 targeting the 2026-07-28 stateless spec with ClientLifecycleMode::Auto for 2025-11-25 peers; annotations are untrusted. ACP uses the v1 stable crate for external agents. Agent Skills follow the open folder format with project-level trust gating and directory allowlisting. AXION is an MCP client, not an MCP server, in v1.

## Fallback if the decision fails

If an MCP server fails, isolate it and keep other tools; if ACP is unavailable, use subprocess/stream-json and label the reduced capability.

## Consequences

Positive: protocol correctness and security. Negative: dependency on fast-moving SDKs; pin and track migrations. Follow-ups: contract tests against both MCP revisions; skill sandbox.

## References

- R04 (MCP/ACP/skills)
- REQ-007-01..04
- ADR-0019 skills trust

---
Proposed ADRs become binding only after G3 approval; no implementation starts before G3.
