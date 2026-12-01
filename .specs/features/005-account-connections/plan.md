# Implementation Plan - Feature 005 - Account Connections and Subscription Modes

Status: **Active (M3)** · Last updated: 2026-12-01
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADRs: [ADR-0007](../../decisions/ADR-0007-subscription-ladder-fingerprints.md), [ADR-0020](../../decisions/ADR-0020-secrets-vault.md), [ADR-0021](../../decisions/ADR-0021-capability-file.md), [ADR-0022](../../decisions/ADR-0022-multi-account-rotation.md), [ADR-0026](../../decisions/ADR-0026-remove-l6-l7.md)

## 1. Architecture & Components

- **Signed Capability File (`crates/axion-providers/src/capability_file.rs`, ADR-0021):**
  - Canonical JSON `CapabilityFile` (`schema_version`, `revision`, `issued_at_unix`, `expires_at_unix`, per-provider L0–L5 configs, OAuth PKCE constants, versioned request fingerprint templates). Contains strictly zero L6/L7 or shim entries (`ADR-0026`).
  - Ed25519 signature verification via `ring::signature::ED25519`, monotonic revision downgrade protection, expiry detection, `redb` last-verified cache, and compiled-in defaults fallback.
- **Connection Ladder, Rotation, Diagnostics & Vault (`crates/axion-providers/src/connections.rs`):**
  - `ConnectionLevel`: `L0OfficialOAuth`, `L1OfficialApiKey`, `L2ManualCapture`, `L3CliSubprocess`, `L4PkceOAuth`, `L5ReadOnlyReuse`. L6/L7 permanently excluded with explicit ADR-0026 explanation (`REQ-005-11`).
  - `ConnectionCenterManager`:
    - Lists all providers and supported L0–L5 levels with status badge, source link, last-verified date, and health state (`REQ-005-01`).
    - Automatic `< 2 s` fallback (`NFR-005-01`) across healthy levels preserving transcript and tool history (`REQ-005-02`), queueing turns + offering local-model continuation if every level fails (`REQ-005-02` §8).
    - Strictly read-only L5 source-store import (`NFR-005-02`, verified byte-identical before/after via `blake3`) with re-read on rotation (`REQ-005-03`).
    - Guided L2 manual capture with per-provider instructions, strict format validation, loopback verification (`< 60 s`), and `save and retry` fallback when validation endpoint is down (`REQ-005-04`).
    - L4 PKCE OAuth (`S256` challenge via `ring::digest::SHA256` + `base64` URL-safe-no-pad, `127.0.0.1` loopback redirect, capability-file constants; `REQ-005-05`).
    - Versioned request fingerprint application & redacted logging with fragile last-known-good fallback (`REQ-005-06`).
    - Multi-account pool (`2..=5` accounts per provider), **hard-quota-only automatic rotation** (transient HTTP `429` never rotates; `ADR-0022`, G2), per-session account pinning, and visible serving-account indicator (`REQ-005-07`).
    - 7-step auth diagnostics (`token_validity`, `expiry`, `endpoint`, `fingerprint`, `quota`, `provider_status`, `bot_challenge`) with timestamps, failing step, next attempt, and offline stale cache (`REQ-005-08`).
    - Mandatory plain-language disclosure before enabling any non-official level, audit-logged, refusing headless enablement when disclosure cannot be shown (`REQ-005-09`).
    - Keychain-only token storage with session-only memory fallback + visible warning when keychain is unavailable, logout revocation, `invalid_grant` forced re-login, and full secret redaction (`REQ-005-10`, `NFR-005-03`).
    - Opt-in inspectable health probe dashboard (`manual` mode when disabled for privacy) that demotes failing levels automatically (`REQ-005-12`, `NFR-005-04`).
- **Connection Center UI (`ui/SettingsView.slint`, `ui/app.slint`):**
  - Renders provider L0–L5 ladder matrix, health dashboard, serving-account indicator, mandatory disclosure card, manual-capture paste box, try-next-level, and wire-it-yourself trigger.

## 2. Verification & S-09 Scope Boundary

All M3 tests execute deterministically against local loopback HTTP/SSE servers, recorded fixtures, and mock vaults — **zero live vendor credentials or real provider logins are used**. Live vendor S-09 smoke checks remain explicitly gated on owner-provided test credentials.

## 3. Test Mapping (`test-plan.json`)

| Test ID | AC | Verification File & Test Function |
| --- | --- | --- |
| `TST-005-01`..`17` | `AC-005-01`..`17` | `crates/axion-providers/tests/account_connections_acceptance.rs::tst_005_01`..`tst_005_17` |
