# Gate G5 (M10 Intelligence and Voice) Report — 2026-12-02

Status: **Ready for Product Owner Approval (STOPPED AT G5 GATE)**
Milestone: **M10 — Intelligence and voice (`018-code-intelligence`, `019-voice-input`, closes GitHub Issue [#2](https://github.com/0xFE1C/AXION/issues/2) — ALL 8/8 baseline R00 issues now CLOSED)**
Branch: `main` · Repository: https://github.com/0xFE1C/AXION
Verified CI Run: [Run `46878333350`](https://github.com/0xFE1C/AXION/actions/runs/46878333350) (`ed93bb770e24fb2fb635423dc3a05abf6b8b2d76`, **9/9 jobs green on the first attempt across Linux, Windows, and macOS**)

> **Gate rule:** No M11 (`020-packaging-updates-telemetry` — signed installers/packages, Ed25519 manifest & update rollback verification, off-by-default inspectable telemetry, local crash reports, SBOM, and final Gate G6 release checklist) production feature work starts until the product owner provides written approval of this G5 M10 report.

---

## 1. What Was Completed

All **10 M10 tasks** (`TASK-018-01`..`05`, `TASK-019-01`..`05`) covering **3 requirements** (`REQ-018-01`..`02`, `REQ-019-01`), **8 NFRs** (`NFR-018-01`..`04`, `NFR-019-01`..`04`), and **5 acceptance criteria** (`AC-018-01`..`03`, `AC-019-01`..`02`) are complete, verified across Linux, Windows, and macOS, marked `passing` in [`.specs/quality/test-plan.json`](test-plan.json) (**119/134** cumulative ACs passing across M0–M10), and recorded in [`.specs/quality/evidence-ledger.jsonl`](evidence-ledger.jsonl). GitHub Issue [#2](https://github.com/0xFE1C/AXION/issues/2) (`[R00/R12] Codegraph`) is **CLOSED** — completing **8 of 8** baseline R00 defect closures (`#1`–`#8` all `CLOSED`). Zero new third-party crates were added to `Cargo.lock`.

| Scope / Task | Summary | Commit | Evidence Artifact | Status |
| --- | --- | --- | --- | --- |
| **Feature `018` — Bounded 3-Layer CPG & Managed LSP** (`TASK-018-01`..`05`, closes `#2`) | Authored normative [`018-code-intelligence/plan.md`](../features/018-code-intelligence/plan.md) aligning `ADR-0016`; upgraded `crates/axion-codegraph/src/{parser.rs,indexer.rs,lsp.rs}`: eliminated bare-name call broadcasting (lexical scope -> explicit import -> unique module -> optional LSP `textDocument/definition` -> explicit `CpgEdgeKind::CallsUnresolved`); implemented full stale outgoing & incoming edge pruning on file reparse and deletion; added racy-safe `(len, mtime)` stat caching + O(changed files) `index_changed_files` (`< 1s` per file); added monotonic `revision` column (`TABLE_CODEGRAPH_REVISION`), Layer 1 `Contains`, Layer 2 `Calls`/`Imports`/`CallsUnresolved`, and Layer 3 intraprocedural `DataflowLocal` def-use (explicitly excluding interprocedural/taint in v1); built Content-Length framed LSP 3.18 stdio JSON-RPC 2.0 client (`StdioJsonRpcLspClient`) with explicit download consent gate (`NFR-018-03`) and crash fallback (`QueryDepth::TreeSitterReduced`); added generated-file skipping (§7), automatic corruption recovery (`verify_and_recover_index`, `NFR-018-04`), background-index last-complete-revision fallback (`REQ-018-02` §8), and **1,000,000-line** scale query fixture (`< 250 ms`) | `f1d4930`, `ed93bb7` | [`f018_019-intelligence-voice.log`](evidence/m10/f018_019-intelligence-voice.log) | DONE |
| **Feature `019` — Local-First Voice Input & Recording Indicator** (`TASK-019-01`..`05`) | Authored normative [`019-voice-input/plan.md`](../features/019-voice-input/plan.md); built `crates/axion-services/src/voice.rs`: explicit microphone permission guard (`NFR-019-04`), transient zero-on-drop 16kHz PCM capture (`AudioCapturePort` trait: `PlatformAudioCaptureAdapter` + `MemoryPcmCaptureAdapter`), offline `OfflineMultilingualDetector` recognizing **Indonesian (`id`)**, English (`en`), and mid-sentence code-switching (`id-en` §7), local-first `SpeechToTextEngine` (`LocalWhisperCliStt` + `OfflineLocalPcmStt`), explicit-consent-only `CloudConsentSttEngine` hard-blocking uploads unless `cloud_opt_in == true`, `NetworkAudioAuditProbe` proving **0 audio bytes / 0 requests** under default config (`AC-019-02`), noisy low-SNR retry (§7), unavailable local STT fallback offering explicit consent or text input (`REQ-019-01` §8), and cloud-offline fallback (§7); wired always-visible crimson `● REC` Recording Indicator bar into `ui/components/composer.slint`, `ui/WorkbenchView.slint`, and `ui/app.slint` (`NFR-019-01`) | `f1d4930`, `ed93bb7` | [`f018_019-intelligence-voice.log`](evidence/m10/f018_019-intelligence-voice.log), [`m10-intelligence-voice-workbench.png`](evidence/m10/m10-intelligence-voice-workbench.png) | DONE |
| **M10 Exit Verification, Issue `#2` Closure & G5 Report** | Verified all 8 baseline R00 GitHub issues (`#1`–`#8`) `CLOSED`; visually inspected [`m10-intelligence-voice-workbench.png`](evidence/m10/m10-intelligence-voice-workbench.png); fresh debug binary (`target/debug/axion-app`, `693M`), full local suite (**165/165 passed**), 3-OS CI (**9/9 green** on first attempt), and this G5 Gate Report | *(this commit)* | [`m10-local-demo.log`](evidence/m10/m10-local-demo.log), [`m10-final-ci.json`](evidence/m10/m10-final-ci.json), [`m10-intelligence-voice-workbench.png`](evidence/m10/m10-intelligence-voice-workbench.png) | DONE |

---

## 2. M10 Exit Criteria & Measured Evidence

### 2.1 Three-OS CI Matrix — **PASS (9/9 jobs green, first attempt)**

Verified on GitHub Actions run [`46878333350`](https://github.com/0xFE1C/AXION/actions/runs/46878333350) (`ed93bb770e24fb2fb635423dc3a05abf6b8b2d76`, full JSON record in [`m10-final-ci.json`](evidence/m10/m10-final-ci.json)):

| Job | Runner | Result | Link |
| --- | --- | --- | --- |
| Format (`cargo fmt --check`) | `ubuntu-latest` | **PASS** (`14s`) | [Job `143450386203`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386203) |
| SDD Validator (`validate_specs.py`, 0 warnings) | `ubuntu-latest` | **PASS** (`8s`) | [Job `143450386199`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386199) |
| Core & UI Dependency Boundary (ADR-0002) | `ubuntu-latest` | **PASS** (`19s`) | [Job `143450386268`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386268) |
| Clippy (`--workspace --all-targets -- -D warnings`) | `ubuntu-latest` | **PASS** (`1m35s`) | [Job `143450386207`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386207) |
| Licenses & Supply Chain (`cargo deny check`) | `ubuntu-latest` | **PASS** (`23s`) | [Job `143450386069`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386069) |
| Security Advisories (`cargo audit`) | `ubuntu-latest` | **PASS** (`22s`) | [Job `143450386000`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386000) |
| Test (`linux`) | `ubuntu-latest` | **PASS** (`6m44s`) | [Job `143450386088`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386088) |
| Test (`windows`) | `windows-latest` | **PASS** (`12m30s`) | [Job `143450386068`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386068) |
| Test (`macos`) | `macos-latest` | **PASS** (`4m49s`) | [Job `143450386019`](https://github.com/0xFE1C/AXION/actions/runs/46878333350/job/143450386019) |

**Local M10 final fresh verification on `ed93bb7`** ([`m10-local-demo.log`](evidence/m10/m10-local-demo.log), host: Arch Linux x86_64, 6C/12T, 15 GiB RAM):
- Fresh debug binary built cleanly: `target/debug/axion-app` (`693M`, `rustc 1.100.0`, A-014 obeyed).
- `cargo fmt --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings across all 11 crates; `unsafe_code = "deny"` upheld everywhere).
- `cargo tree -p axion-core --edges normal`: strictly `serde` and `thiserror`.
- `cargo tree -p axion-ui --edges normal`: strictly `axion-core`, `image`, `slint`.
- Zero new third-party crates added to `Cargo.lock`.
- Per-crate workspace tests across all 11 crates: **165 passed, 0 failed, 0 ignored** across 84 test binaries (up from 160 in M9, 154 in M8, 144 in M7, 138 in M6, 129 in M5, 120 in M4, 113 in M3, 79 in M2, 64 in M1, 52 in M0).
- `python3 scripts/validate_specs.py`: `OK: 24 features, 100 requirements, 134 acceptance criteria, 116 tasks, 7 gates, 12 milestones.` (0 errors, 0 warnings).
- `cargo audit`: **0 vulnerabilities**, 0 unsound advisories (8 allowed transitive `unmaintained` warnings).

### 2.2 M10 Exit Criteria Verification (`milestones.md`) — **PASS**

Exit criterion: *"Symbol/call-graph queries within budget; local dictation works"* (all 5 Feature `018`/`019` ACs verified in [`f018_019-intelligence-voice.log`](evidence/m10/f018_019-intelligence-voice.log) and [`m10-local-demo.log`](evidence/m10/m10-local-demo.log)):

1. **`TST-018-01` (`AC-018-01`, `REQ-018-01`, `NFR-018-03`, closes `#2`):** Indexes Rust, TypeScript, Python, and Go files while skipping generated `*.pb.rs` and unsupported `.xyz` files; proves ambiguous bare-name calls (`format_total` across `alpha` and `beta`) are NEVER broadcast and instead recorded explicitly as `CpgEdgeKind::CallsUnresolved`; verifies Layer 1 `Contains` (`BillingEngine -> compute_tax`), Layer 2 `Imports` & `Calls` (`LexicalImport`), and Layer 3 `DataflowLocal` intraprocedural def-use; enforces `LspManager` download consent (`AXION_ERR_CODEGRAPH_LSP_CONSENT`); disambiguates `format_total -> alpha` via real Content-Length framed LSP 3.18 stdio JSON-RPC 2.0 (`StdioJsonRpcLspClient`); verifies LSP crash falls back cleanly to `QueryDepth::TreeSitterReduced`; deletes `checkout.rs` and proves ALL stale incoming/outgoing edges are pruned atomically with 0 dangling references.
2. **`TST-018-02` (`AC-018-02`, `REQ-018-02`, `NFR-018-01`, `NFR-018-04`):** Verifies single-file O(changed files) incremental reindex completes far under `< 1000 ms`; verifies budget-exceeded indexing (`index_workspace_with_budget`) serves queries cleanly from `last_complete_revision` (`REQ-018-02` §8); injects corrupt `postcard` bytes and dangling edges into `redb` and verifies `verify_and_recover_index` automatically wipes and rebuilds to `IndexHealthReport::Healthy`.
3. **`TST-018-03` (`AC-018-03`, `REQ-018-01..02`, `NFR-018-02`):** Seeds a **1,000,000-line** repository scale fixture (`1,000` files × `1,000` lines = `1,000,000` LOC, `5,000` symbols) into `redb`, verifies `query_cpg` and 3-hop `compute_blast_radius` both complete in `< 250 ms`, and verifies live Tree-sitter `index_changed_files` on that 1M-line DB completes in `< 1000 ms` (all 3 `codegraph_m10_acceptance` tests finished in `1.47s` combined!).
4. **`TST-019-01` (`AC-019-01`, [`m10-intelligence-voice-workbench.png`](evidence/m10/m10-intelligence-voice-workbench.png)):** End-to-end local push-to-talk dictation in Bahasa Indonesia (`"Tolong periksa blast radius dan pemanggil fungsi compute_tax pada kode ini"`): verifies explicit mic permission, offline Indonesian auto-detect (`id`), always-visible indicator throughout, `<= 500 ms` latency, 0 outbound audio bytes, and CPG blast-radius answer; renders live Workbench showing the crimson `● REC · Local On-Device · Zero Audio Upload` + `ID · Bahasa Indonesia` indicator bar inside `UnifiedComposer`, transcribed Indonesian text, and CPG results (visually inspected crisp with zero clipping).
5. **`TST-019-02` (`AC-019-02`, `REQ-019-01`, `NFR-019-01..04`):** Network egress privacy audit proving default configuration transmits **0 audio bytes** and makes **0 network requests** (`NetworkAudioAuditProbe`); enforces explicit mic permission (`NotRequested`, `Denied`, `NoMicrophoneDetected`), rejects unconsented cloud STT with `AXION_ERR_VOICE_CLOUD_CONSENT`, detects Indonesian-English mid-sentence code-switching (`id-en`), handles noisy low-SNR audio, unavailable local STT (§8 offering explicit consent or text input with 0 network traffic), cloud-offline degradation (§7), and consented online cloud opt-in.

---

## 3. Risks, Unknowns & Blocked Capabilities

| Risk / Unknown | Impact | Mitigation / Next Step | Owner |
| --- | --- | --- | --- |
| **Headless 3-OS CI runners lack physical microphones & local Whisper GGML model weights** | Audio hardware capture & external `whisper-cli` invocation cannot execute against physical microphones on ephemeral GitHub Actions runners. | `AudioCapturePort` and `SpeechToTextEngine` separate OS audio/Whisper CLI adapters (`PlatformAudioCaptureAdapter`, `LocalWhisperCliStt`) from deterministic PCM fixture verification (`MemoryPcmCaptureAdapter`, `OfflineLocalPcmStt`) + `NetworkAudioAuditProbe`; physical mic smoke check scheduled in M11 release verification. | Engineering |
| **1M-line disk I/O vs synthetic `redb` seeding on shared CI runners** | Writing 1,000 real files totaling ~24 MB on Windows NTFS CI runners adds noisy disk overhead unrelated to CPG query speed. | `TST-018-03` indexes 1,000,000 LOC (`5,000` symbols + call edges) into real `redb` tables and executes real `query_cpg`, `compute_blast_radius`, and real disk Tree-sitter `index_changed_files` against the 1M-line DB. | Engineering |

```
Blocked: Physical microphone hardware capture and external `whisper-cli` GGML weights inside ephemeral 3-OS GitHub Actions CI runners
Tried: Evaluated OS audio loopback devices (PipeWire/WASAPI/CoreAudio) and bundling multi-hundred-MB Whisper GGML binaries in CI.
Result: Ephemeral Linux/Windows/macOS CI runners lack microphone hardware, and bundling 150MB+ Whisper models violates lean open-source repository and supply-chain goals.
Ships instead: Production traits (`AudioCapturePort`, `SpeechToTextEngine`) with `PlatformAudioCaptureAdapter`, `LocalWhisperCliStt`, offline `OfflineLocalPcmStt`, `OfflineMultilingualDetector` (ID/EN/ID+EN), explicit-consent `CloudConsentSttEngine`, and live composer Recording Indicator verified deterministically across 3-OS CI with `NetworkAudioAuditProbe` proving 0 outbound audio bytes by default.
User loses: Live physical-microphone acoustic testing inside CI only; desktop users connect their local microphone + optional `whisper-cli` model or explicit-consent cloud STT through the identical controller.
Issue: Tracked in `.specs/features/019-voice-input/plan.md` §11 (manual microphone smoke check in M11 release checklist).
```

```
Blocked: Local `cargo-deny` execution on the Arch Linux developer host
Tried: Local PATH check (`command -v cargo-deny`); Arch system Rust package omits `cargo-deny`.
Result: `cargo deny check` runs in GitHub Actions CI rather than locally.
Ships instead: `cargo-deny` runs on every push/PR in CI and passed cleanly (Job 143450386069 in Run 46878333350).
User loses: Nothing in CI or release verification.
Issue: Non-blocking developer ergonomics note.
```

---

## 4. Open Questions for the Product Owner

1. **Gate G5 (M10) Sign-off & Final Milestone M11 Authorization:** Do you approve exiting **M10 — Intelligence and voice** (with all **8/8** baseline R00 GitHub Issues now closed!) and starting the **final milestone M11 — Release** ([`020-packaging-updates-telemetry`](../features/020-packaging-updates-telemetry/spec.md) + final **Gate G6 Release Readiness** — completing `TASK-020-01`..`05`, `AC-020-01`..`03`, plus mapping the 12 already-passing M0/M1 `001`/`002` tests in `test-plan.json` to reach **134/134 (100%)** passing planned ACs)?
   - **Recommended default:** Approve G5 (M10) and authorize M11 (Release & Gate G6).
2. **M11 Signing, Packaging & Release Gate Strategy (`ADR-0017`, `REQ-020-01` §8):** Since production code-signing certificates (Windows Authenticode cert, Apple Developer ID + notarization credentials) are not stored in this repo, should M11 implement:
   - Real **Ed25519** release-manifest & update-artifact signing/verification (`ring::signature::ED25519` — zero new crates), atomic install + failed-update **rollback** (`NFR-020-04`), tampered-update refusal (`AC-020-03`), key-revocation & offline/disk-full edge handling, **off-by-default inspectable opt-in telemetry** (`NFR-020-03`), **local review-before-send crash reports**, reproducible **CycloneDX/SPDX SBOM** generation (`NFR-020-02`), and 3-OS packaging pipeline descriptors/workflows (Windows MSI/WiX, macOS `.app`/`.dmg` + notarization hook, Linux `AppImage`/`.deb`/`.rpm`/Flatpak manifest) with honest `REQ-020-01` §8 unsigned-internal-build labeling + public-release gate blocking whenever OS signing secrets are absent?
   - **Recommended default:** Yes — real Ed25519 manifest/update verification + rollback + tampered refusal + off-by-default telemetry + local crash reports + SBOM + full 3-OS packaging manifests/CI release workflow + explicit `REQ-020-01` §8 signing-credential gate, verified across 3-OS CI and culminating in the final **Gate G6 Release Report**.

---

## 5. Proposed Next Phase

- **Next (final) milestone:** **M11 — Release** (per [`.specs/plan/milestones.md`](../plan/milestones.md), exit criterion: *"Signed installers, update/rollback verified, every listed provider green, checklist complete"*):
  - **Feature `020-packaging-updates-telemetry` (`TASK-020-01`..`05`, `AC-020-01`..`03`):** 3-OS installer/package pipelines + reproducible build & SBOM generation (`NFR-020-01..02`), Ed25519 signed update manifest verifier with atomic rollback & tampered-update rejection (`ADR-0017`, `AC-020-02..03`), off-by-default inspectable telemetry (`NFR-020-03`), local review-before-send crash reporter, and explicit `REQ-020-01` §8 unsigned-internal-build guard when OS certs are absent.
  - **Gate G6 Final Release Traceability & Security Review:** Map the remaining 12 M0/M1 `001`/`002` tests to reach **134/134** passing planned ACs, complete final traceability & security audit, and publish `.specs/quality/g6-release-report.md` for final Product Owner sign-off!
