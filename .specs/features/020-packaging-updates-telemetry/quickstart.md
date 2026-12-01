# Quickstart - Feature 020 - Packaging, updates, and telemetry

Status: Draft (Phase 3). This is the demo script the milestone review will execute.

## Goal

Build and package on each OS, verify signatures, install an update, simulate a bad signature, and confirm rollback.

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
