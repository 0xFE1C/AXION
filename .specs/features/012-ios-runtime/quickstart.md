# Quickstart - Feature 012 - iOS runtime

Status: Draft (Phase 3). This is the demo script the milestone review will execute.

## Goal

On macOS list and boot a simulator, install and launch a sample app, tap, screenshot. From Windows, connect a remote Mac and repeat the tap.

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
