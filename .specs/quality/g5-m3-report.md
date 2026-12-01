# Gate G5 (M3 Connectivity) Report — 2026-12-01

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M3 — Connectivity (`022-custom-adapters`, `007-tool-registry-mcp-acp`, `005-account-connections`, `024-provider-connection-playbooks`; `021-connectivity-shim` permanently removed per ADR-0026)**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46648944787`](https://github.com/0xFE1C/AXION/actions/runs/46648944787) (`25f337c7010e43c7d77932b8fe1c42ba501f00c5`, **9/9 jobs green across Linux, Windows, and macOS**)

> **Gate rule:** No M4 (`023-degradation-and-continuity` + per-OS ADR-0009 sandbox hardening) production feature work starts until the product owner provides written approval of this G5 M3 report.
> **S-09 Honesty Notice:** Per owner authorization, all M3 connectivity, L0–L5 ladder, PKCE OAuth, rotation, fallback, diagnostics, manual capture, custom adapters, playbooks, and MCP/ACP tests were verified deterministically via **local loopback HTTP/SSE servers, synthetic token-free fixtures, and mock vaults** — zero live vendor logins or real API keys were used. Live vendor S-09 smoke checks remain explicitly gated on owner-provided credentials.

---

## 1. What Was Completed

All **21 M3 tasks** (`TASK-022-01`..`05`, `TASK-007-01`..`05`, `TASK-005-01`..`05`, `TASK-024-01`..`06`) covering **26 requirements** and **34 acceptance criteria** (`AC-022-01`..`04`, `AC-007-01`..`06`, `AC-005-01`..`17`, `AC-024-01`..`07`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**69/134** cumulative ACs passing across M0–M3), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl):

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **022-custom-adapters** (`TASK-022-01`..`05`) | Authored normative plans for all 4 M3 features; made `axion_core::permissions::redact_secrets` strictly idempotent; implemented declarative zero-code `CustomAdapterDefinition` (`MAX_TEMPLATE_DEPTH = 16`, `MAX_TEMPLATE_BYTES = 64 KiB`), secret-free `export_json_redacted` / `import_json_validated`, `prefill_wire_it_yourself` (for OpenAI, Anthropic, Gemini, Kimi/Moonshot, Z.ai/GLM, OpenRouter, Ollama + docs fallback), bounded live-test step attribution, and `redb` JSON-string restart persistence with zero secrets on disk | `7e42345`, `2576706` | [`f022-custom-adapters.log`](evidence/m3/f022-custom-adapters.log) | DONE |
| **007-tool-registry-mcp-acp** (`TASK-007-01`..`05`) | Upgraded unified `NativeToolRegistry` (`tools.rs`) to all 10 built-in tool families with `< 10 ms` 5-declaration validation, schema fuzz hardening (400+ adversarial schemas rejected without panic), labeled truncation, and explicit M5–M10 fallback reasons; upgraded `McpClient` + `McpHostManager` (`mcp.rs`, **closed GitHub Issue [#1](https://github.com/0xFE1C/AXION/issues/1)**) to protocol `2026-07-28` + `McpLifecycleMode::Auto` (`2025-11-25`/`2025-03-26`), Streamable HTTP SSE, `_meta` correlation/progress, strict JSON-RPC `id` matching, untrusted `readOnlyHint` ignored in favor of host overrides, `"untrusted_data": true` tagging, `AXION_EXPOSES_MCP_SERVER_IN_V1 = false` (`ADR-0008`), and fault isolation; implemented `AcpClient` (`acp.rs`) with permission gating, `<= 1 s` cancel + process-tree termination, and `SubprocessStreamJsonFallback` | `cd4b803`, `088b703` | [`f007-tool-registry-mcp-acp.log`](evidence/m3/f007-tool-registry-mcp-acp.log) | DONE |
| **005-account-connections** (`TASK-005-01`..`05`) | Implemented Ed25519-signed `CapabilityFile` (`capability_file.rs`, `ADR-0021`) with monotonic revision downgrade protection, expiry detection, `redb` offline cache fallback, compiled-in 9-provider defaults, ADR-0026 rejection of L6/L7/shim/cookie/`storageState`, and versioned request fingerprints with fragile fallback; implemented `ConnectionCenter`, `ConnectionSecretVault` (keychain-only + session-only memory warning fallback, logout revocation, `invalid_grant` forced re-login), `blake3`-verified strictly read-only L5 reuse + provider-endpoint refresh, guided L2 manual capture (`< 60 s` + `save_and_retry`), RFC 7636 `S256` L4 PKCE OAuth with `127.0.0.1` loopback redirect, `AccountPool` (`2..=5` accounts, per-session pinning, **hard-quota-only rotation — transient 429 never rotates**, `ADR-0022`), 7-step timestamped auth diagnostics + offline stale cache, mandatory audited disclosure refusing headless bypass, opt-in health probe dashboard (`ManualOnly` privacy default), and `< 2 s` automatic ladder fallback | `83cf998`, `9cfb18a` | [`f005-account-connections.log`](evidence/m3/f005-account-connections.log) | DONE |
| **024-provider-connection-playbooks** (`TASK-024-01`..`06`) | Implemented `PlaybookRegistry` (`playbooks.rs`) loading all 9 playbooks pinned to `CapabilityFile::revision` (`NFR-024-04`), section/freshness validator (`NFR-024-01`), secret scanner (`NFR-024-03`), ADR-0026 compliance scanner (`AC-024-07`), and `< 60 s` bounded verification runner (`NFR-024-02`); cleaned stale pre-ADR-0026 web/JWT bullets from `zai-glm.md`, `kimi-moonshot.md`, and `google-gemini-antigravity.md`; recorded synthetic token-free `kimi_moonshot_chat.sse` & `zai_glm_chat.sse` fixtures (`AC-024-03`); built and visually verified Connection Center UI in `ui/SettingsView.slint` & `ui/app.slint` (`AC-024-05`) | `f46764c`, `25f337c` | [`f024-provider-playbooks.log`](evidence/m3/f024-provider-playbooks.log), [`m3-connection-center.png`](evidence/m3/m3-connection-center.png) | DONE |
| **021-connectivity-shim** | **Permanently removed tombstone (`ADR-0026`)** — zero L6/L7, cookie, `localStorage`-token, `storageState`, or browser web-transport code added | *(tombstone)* | [`ADR-0026`](../decisions/ADR-0026-remove-l6-l7.md) | REMOVED |
| **M3 Exit Verification & G5 Report** | Fresh debug build (`target/debug/axion-app`, `626M`), full local workspace suite (**113/113 passed**), 3-OS CI confirmation (**9/9 green**), and this G5 Gate Report | *(this commit)* | [`m3-local-demo.log`](evidence/m3/m3-local-demo.log), [`m3-final-ci.json`](evidence/m3/m3-final-ci.json) | DONE |

---

## 2. M3 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green)**

Verified on GitHub Actions run [`46648944787`](https://github.com/0xFE1C/AXION/actions/runs/46648944787) (`25f337c7010e43c7d77932b8fe1c42ba501f00c5`, full JSON record in [`m3-final-ci.json`](evidence/m3/m3-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** | [Job `142647582634`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582634) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** | [Job `142647582421`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582421) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** | [Job `142647582836`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582836) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** | [Job `142647582744`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582744) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** | [Job `142647582963`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582963) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** | [Job `142647582972`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582972) |
| Test (`linux`) | `ubuntu-latest` | **PASS** | [Job `142647582933`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582933) |
| Test (`windows`) | `windows-latest` | **PASS** | [Job `142647582891`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582891) |
| Test (`macos`) | `macos-latest` | **PASS** | [Job `142647582645`](https://github.com/0xFE1C/AXION/actions/runs/46648944787/job/142647582645) |

**Local M3 final fresh verification on `25f337c`** ([`m3-local-demo.log`](evidence/m3/m3-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`626M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `slint`, `image`.
- `cargo test --workspace --no-fail-fast`: **113 passed, 0 failed, 0 ignored** (up from 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: 0 vulnerabilities, 0 unsound advisories (7 allowed transitive `unmaintained` warnings).

### 2.2 M3 Exit Criteria Verification (`milestones.md`) — **PASS (Fixture/Loopback Scope)**

1. **Every listed provider has one green level (`AC-005-17`, `AC-024-05`):**
   - All 5 v1 release-blocking providers (`openai`, `anthropic`, `gemini`, `openrouter`, `ollama`) are verified green in `tst_005_17_release_connectivity_gate_every_release_provider_has_green_level` and aligned between `CapabilityFile` and `PlaybookRegistry` in `tst_024_05`.
   - `kimi` (Moonshot API L2 + Kimi Code device/CLI/ACP L0/L3) and `zai` (GLM API L2) are verified with recorded streaming fixtures (`tst_024_03`) and rendered in Connection Center as `Supported (non-blocking v1)` (`m3-connection-center.png`).
2. **Fallback, diagnostics, and manual capture demonstrated (`AC-005-02`, `AC-005-04`, `AC-005-08`, `AC-005-14`):**
   - `tst_005_14` forces an HTTP `401` on primary level `L0`, runs 7-step timestamped auth diagnostics (pinpointing `expiry`), automatically fails over to `L1` in `< 2 s` (`NFR-005-01`), completes a streamed turn on the fallback loopback server, and preserves the session transcript intact.
   - `tst_005_04` verifies guided manual capture (`< 60 s`), specific format validation errors, and `save_and_retry` when the validation endpoint is unreachable.
   - `tst_005_15` verifies `ADR-0022` multi-account rotation: 3 consecutive transient HTTP `429`s never rotate, while hard quota exhaustion rotates once and updates the serving-account indicator.
3. **An MCP tool is used & isolated (`AC-007-01`..`06`, Issue [#1](https://github.com/0xFE1C/AXION/issues/1) CLOSED):**
   - `tst_007_03` executes tools over both stdio and Streamable HTTP SSE (`2026-07-28` + `2025-11-25` compat), ignores server `readOnlyHint` in favor of host overrides (`ADR-0008`), tags output `"untrusted_data": true`, and `tst_007_06` proves a crashing/hanging MCP server never degrades healthy tools.
   - `tst_007_04` hosts an external ACP v1 agent with permission gating, `<= 1 s` cancel, and automatic `SubprocessStreamJsonFallback`.

### 2.3 Per-Feature Acceptance Summary (**34/34 M3 ACs Passing**)

- **Feature `022-custom-adapters` (`4/4` ACs, [`f022-custom-adapters.log`](evidence/m3/f022-custom-adapters.log)):** `tst_022_01`..`04` verify declarative custom adapter turns, zero-secret export/import round-trip, Wire It Yourself prefill + live-test failing-step diagnosis, and `redb` persistence across restart with zero plaintext secrets on disk.
- **Feature `007-tool-registry-mcp-acp` (`6/6` ACs, [`f007-tool-registry-mcp-acp.log`](evidence/m3/f007-tool-registry-mcp-acp.log)):** `tst_007_01`..`06` + `mcp_client` verify `< 10 ms` (measured `0 ms`) 5-declaration registration, all 10 tool families, MCP stdio/SSE + host overrides, ACP + fallback, 400+ adversarial schema fuzz cases, and server fault isolation.
- **Feature `005-account-connections` (`17/17` ACs, [`f005-account-connections.log`](evidence/m3/f005-account-connections.log)):** `tst_005_01`..`17` verify L0–L5 listing, `< 2 s` automatic fallback, `blake3`-identical read-only L5 reuse + source-client survival (`tst_005_16`), guided L2 manual capture, Ed25519-signed capability file + RFC 7636 `S256` L4 PKCE OAuth, versioned fingerprints, hard-quota-only rotation, 7-step diagnostics, mandatory disclosure refusing headless bypass, keychain-only vault + `invalid_grant` forced re-login + zero-secret disk scan, L3 subprocess + permanent L6/L7 exclusion, opt-in health dashboard, per-level fixture normalization, and release connectivity gate.
- **Feature `024-provider-connection-playbooks` (`7/7` ACs, [`f024-provider-playbooks.log`](evidence/m3/f024-provider-playbooks.log), [`m3-connection-center.png`](evidence/m3/m3-connection-center.png)):** `tst_024_01`..`07` verify all 9 playbooks (required sections, 30-day freshness, capability-revision pinning), Kimi/Z.ai API/device/CLI scope excluding cookies, Moonshot & GLM SSE streaming fixtures + `< 60 s` timeout handling, secret scan (with positive detection test), Antigravity ACP-only & Z.ai prohibited/compliant labeling, zero L6/L7 or cookie/JWT/`storageState` paths across all 9 playbooks, and headless `AppWindow` Connection Center rendering.

---

## 3. Decisions Made & Issue Disposition

- **[`ADR-0021`](../decisions/ADR-0021-capability-file.md):** Implemented real Ed25519 signing/verification using `ring 0.17` & `base64 0.22` (already present in `Cargo.lock` via `reqwest`/`rustls`, adding zero new external supply-chain risk).
- **[`ADR-0026`](../decisions/ADR-0026-remove-l6-l7.md):** Permanently upheld in code, tests, UI, and playbooks; cleaned leftover pre-CR-002 web/JWT references from `zai-glm.md` and `kimi-moonshot.md`; `021-connectivity-shim` remains a removed tombstone.
- **R00 §8 Issue Disposition:** Closed GitHub Issue [#1](https://github.com/0xFE1C/AXION/issues/1) (MCP client upgrade, `cd4b803`). Four of 8 baseline defects are now CLOSED (`#1`, `#6`, `#7`, `#8`). Four remain open strictly per milestone schedule: [#2](https://github.com/0xFE1C/AXION/issues/2) (Codegraph — M10), [#3](https://github.com/0xFE1C/AXION/issues/3) (Browser — M5), [#4](https://github.com/0xFE1C/AXION/issues/4) (Android — M6), [#5](https://github.com/0xFE1C/AXION/issues/5) (iOS — M7).

---

## 4. Risks and Unknowns

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Live S-09 vendor checks pending owner credentials** | M3 verified all 9 providers deterministically via local loopback servers & synthetic fixtures, not live upstream vendor APIs. | Run S-09 live smoke tests only when the product owner supplies dedicated non-production test accounts/keys before M11 release. | Product Owner / Engineering |
| **Playbook open unknowns (`024/spec.md` §12)** | Exact `~/.kimi-code/` token filename, Z.ai China-host rate-limit tiers, Antigravity keyring item name, and Token Harbor API details remain marked open/deferred (never fabricated). | Resolve incrementally during S-09 live verification; Token Harbor stays on the Custom Adapter escape hatch. | Engineering |
| **7 transitive `unmaintained` RustSec warnings** | Zero CVEs or unsoundness (`bincode`, `chrono`, `pin-utils`, `ttf-parser`, `zbus` sub-crates via Slint/keyring). | Keep `cargo-audit` active in CI; track upstream Slint/keyring updates. | Engineering |

---

## 5. Blocked Capabilities

No M3 exit criterion within the approved offline/loopback scope is blocked. Two honest deltas are documented per `AGENTS.md`:

```
Blocked: Live vendor S-09 provider smoke tests against production OpenAI, Anthropic, Gemini, OpenRouter, Kimi, and Z.ai endpoints
Tried: Checked owner authorization and security rules (zero live logins or real credentials permitted without explicit owner-supplied test accounts).
Result: Live upstream vendor HTTP/OAuth/CLI handshakes were intentionally not executed.
Ships instead: Deterministic loopback HTTP/SSE servers, Ed25519 capability-file signing tests, synthetic token-free fixtures (including Kimi/Moonshot and Z.ai/GLM), and 34/34 M3 acceptance tests passing on Linux, Windows, and macOS CI.
User loses: Live upstream vendor confirmation until S-09 executes with owner-supplied credentials.
Issue: Tracked in M3/M11 release checklist (S-09 live gate).
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 142647582963 in Run 46648944787).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 6. Open Questions for the Product Owner

1. **Gate G5 (M3) Sign-off & M4 Authorization:** Do you approve exiting **M3 — Connectivity** and starting **M4 — Degradation and sandbox** (`023-degradation-and-continuity`: persistent offline turn queue with retry/cancel/backoff, local-model continuation with explicit degraded indicator & one-click switch back, full offline mode, and per-OS `ADR-0009` sandbox hardening across Linux/macOS/Windows)?
   - **Recommended default:** Approve G5 (M3) and authorize M4.
2. **M4 Local-Model Continuation Verification Scope:** In CI runners (which do not have Ollama installed or GPU hardware), should M4 verify local-model continuation (`REQ-023-02`, `AC-023-02`) and hardware-capability gating against a deterministic loopback Ollama-compatible OpenAI server plus hardware-probe injection (while supporting real `http://127.0.0.1:11434` auto-detection on user machines)?
   - **Recommended default:** Yes — wire real `127.0.0.1:11434` Ollama detection + hardware capability check in production code and verify deterministically in CI via loopback Ollama mock server.

---

## 7. Proposed Next Phase

- **Next milestone:** **M4 — Degradation and sandbox** (per [`.specs/plan/milestones.md`](../plan/milestones.md)):
  - **Feature `023-degradation-and-continuity` (`TASK-023-01`..`05`, `AC-023-01`..`05`):**
    - Persistent `redb` queued turns on mid-turn network/provider loss with retry, cancel, and backoff (`REQ-023-01`).
    - Automatic local-model continuation (Ollama / local runtime) with explicit degraded banner, hardware check, and one-click return when remote recovers (`REQ-023-02`).
    - Offline mode for local sessions, workspace files, diff, search, and checkpoints (`REQ-023-03`).
    - Unified degradation indicator & recovery flow (`REQ-023-04`).
  - **Per-OS `ADR-0009` Sandbox Hardening:** Deepen real OS-enforced confinement (Linux Landlock/netns/rlimits, macOS `sandbox-exec` / Seatbelt profile wrapper, Windows Job Object / restricted token hardening while preserving `unsafe_code = "deny"` or documenting exact OS-level boundary transparently) and verify the full escape-attempt suite across all 3 CI OSes.
