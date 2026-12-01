# Quickstart - Feature 007 - Tool registry, MCP, and ACP

Status: Draft (Phase 3). This is the demo script the milestone review will execute.

## Goal

Register a built-in tool, connect a local MCP server, list and call one tool, kill the server, and verify the rest of the registry stays usable.

## Prerequisites

- Supported platform per A-019.
- Test fixtures and a deterministic mock provider.
- Permission profile appropriate to the demo.

## Steps

1. Prepare the fixtures and permissions.
2. Execute the golden path described above.
3. Execute the blocked path from spec §8 and confirm the shipped fallback.
4. Capture evidence: test output, screenshot, or recording.

## Evidence to attach

- AC identifiers exercised.
- Platform matrix result.
- Any known limitation with a linked issue.
