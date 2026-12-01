# Contracts - Feature 007 - Tool registry, MCP, and ACP

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- Tool trait: schema, permission class, timeout, output limit, invoke().
- McpClient: connect, list, call, cancel.
- AcpClient: session, permission, cancel.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
