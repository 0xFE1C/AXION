# Contracts - Feature 012 - iOS runtime

Status: Draft (Phase 3). Contracts become normative at G3.

## Expected contracts

- IosRuntime: simctl operations.
- RemoteMacTransport.
- CloudDeviceClient (MCP).
- DevicePort shared with Android.

## Rules

- Every external effect sits behind a trait with at least two implementations (preferred + fallback).
- Versioned protocols; record the exact spec revision used.
- Untrusted tool output is data, never instructions.
- No secret crosses a contract boundary.
