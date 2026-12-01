# Quickstart - Feature 011 - Android runtime (no Android Studio)

Status: Draft (Phase 3). This is the demo script the milestone review will execute.

## Goal

Provision the SDK, create a phone AVD, boot it, install a sample app, tap a button, rotate, and record the screen. Repeat with a physical device over WiFi.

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
