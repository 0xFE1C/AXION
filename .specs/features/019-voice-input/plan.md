# Plan - Feature 019 - Voice input

Status: **Authoritative (M10 Implementation)** · Last updated: 2026-12-02
Milestone: M10 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md)

## 1. Summary and approach

`crates/axion-services/src/voice.rs` and `ui/components/composer.slint` implement local-first push-to-talk & dictation with **zero audio upload by default** (`NFR-019-02`, `AC-019-02`), explicit microphone permission gating (`NFR-019-04`), offline **Indonesian + English (+ code-switched `id-en`)** language auto-detection (`REQ-019-01`, `AC-019-01`), an **always-visible recording indicator** in the Workbench composer (`NFR-019-01`), optional explicit-consent cloud STT opt-in, and clean non-dead-end fallback when local STT or microphone hardware is unavailable (`REQ-019-01` §8).

### Local-first STT & privacy architecture (zero new native C++/ONNX CI hazards)

- **Default engine (Local-First):** `LocalWhisperCliStt` (invokes user/managed offline `whisper-cli` / `sherpa-onnx` binary with local model weights; zero network sockets) with boring pure-Rust fallback `OfflineLocalPcmStt` (deterministic local PCM frame energy/VAD + phoneme-frame decoder for headless testing and offline verification).
- **Optional Cloud STT (Explicit Consent ONLY):** `CloudConsentSttEngine` is strictly disabled by default (`cloud_opt_in: false`). Enabling it requires explicit user consent (`VoiceConsentRecord { cloud_opt_in: true, consented_provider, consented_at_ms }`), never falls back silently from local to cloud, and degrades cleanly to local STT or text input when cloud is selected while offline (§7).
- **Dictation latency budget (`NFR-019-03`):** Local end-to-end push-to-talk transcription turnaround `<= 500 ms` for a 5-second utterance on reference hardware (A-037).
- **Transient audio & privacy (`019/plan.md` §4):** Audio buffers stay strictly transient in memory and are zeroed/dropped at end of turn unless the user explicitly chooses to save them; transcripts are inserted into the live composer input without unsolicited disk persistence.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Push-to-talk works locally by default with Indonesian auto-detect, accurate indicator, and clear fallback when mic/STT is missing. |
| II Architecture | PASS | Trait ports (`AudioCapturePort`, `SpeechToTextEngine`, `LanguageDetector`) each with preferred + boring fallback; `axion-core` & `axion-ui` boundaries intact. |
| III Security | PASS | Explicit microphone permission required before capture (`NFR-019-04`); zero audio bytes cross the network unless cloud consent is explicitly granted (`AC-019-02`); transcribed text treated as user input, never silently elevating tool permissions; API keys stay in OS keychain. |
| IV Connectivity | PASS | Fully offline by default; cloud STT handles offline state gracefully with local/text fallback. |
| V Quality | PASS | `TST-019-01` verifies local push-to-talk, Indonesian auto-detect, always-visible composer recording indicator, and Workbench UI snapshot; `TST-019-02` runs a real network egress audit proving 0 outbound audio bytes under default config. |
| VI Supply chain | PASS | Zero new external crates added to `Cargo.lock`; `cargo deny` & `cargo audit` stay 100% clean. |
| VII UX | PASS | Always-visible red `● REC` indicator pill in `UnifiedComposer` shows live mode (`Local On-Device` vs `Cloud Consented`), detected language (`ID` / `EN` / `ID+EN`), and audio level bar; `Alt+V` hotkey supported. |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> tests -> evidence ledger -> G5 gate obeyed. |

## 3. Architecture and components

Implemented in `crates/axion-services/src/voice.rs` (exported via `crates/axion-services/src/lib.rs`) and wired into `ui/components/composer.slint`, `ui/WorkbenchView.slint`, and `ui/app.slint`:

- **`MicrophonePermissionState` (`NFR-019-04`):** `NotRequested`, `Granted`, `Denied`, `NoMicrophoneDetected`.
- **`RecordingIndicatorState` (`NFR-019-01`):** `{ active: bool, visible: bool, mode_label: String, detected_language: String, audio_level_pct: u8, warning: Option<String> }` — invariant: whenever `active == true`, `visible` MUST be `true`!
- **`AudioCapturePort` trait:**
  - `PlatformAudioCaptureAdapter` (probes OS audio subsystem availability; enforces transient in-memory PCM capture).
  - `MemoryPcmCaptureAdapter` (deterministic PCM buffer capture with SNR/noise detection §7 for 3-OS CI).
- **`LanguageDetector` trait & `OfflineMultilingualDetector`:**
  - Offline stopword + character-script detector recognizing **Indonesian (`id`)**, **English (`en`)**, **Mixed code-switching (`id-en` — §7)**, Japanese (`ja`), and Spanish (`es`).
- **`SpeechToTextEngine` trait:**
  - `LocalWhisperCliStt` (preferred local binary) + `OfflineLocalPcmStt` (boring pure-Rust offline fallback — zero network calls).
  - `CloudConsentSttEngine` (optional explicit-consent cloud adapter over loopback/HTTPS; refuses with `VoiceError::CloudConsentRequired` unless `cloud_opt_in == true`; returns clean offline fallback when offline §7).
- **`VoiceDictationController`:**
  - Enforces `MicrophonePermissionState::Granted`, drives `RecordingIndicatorState`, rejects silent/excessively noisy audio cleanly (§7), enforces `<= 500 ms` local latency telemetry (`NFR-019-03`), audits `outbound_audio_bytes` & `network_requests_attempted` (`AC-019-02`), and implements `REQ-019-01` §8 fallback when local STT is unavailable (offers cloud opt-in OR text input while keeping indicator accurate).

## 4. Data model and storage

- Transient in-memory `PcmAudioFrame` (zeroed/dropped on drop; never written to `redb` or disk by default).
- `VoiceSessionAuditRecord` (metadata only — no raw audio, no secrets): `engine_mode`, `detected_language`, `latency_ms`, `indicator_visible_throughout`, `outbound_audio_bytes`, `network_requests_attempted`, `cloud_consent_granted`.

## 5. Contracts

- `AudioCapturePort::capture_utterance(&self, permission: MicrophonePermissionState) -> Result<CapturedAudio, VoiceError>`
- `SpeechToTextEngine::transcribe(&self, audio: &CapturedAudio, consent: &VoiceConsentConfig) -> Result<TranscriptionResult, VoiceError>`
- `LanguageDetector::detect(&self, text: &str) -> DetectedLanguage`

## 6. Key decisions (ADR links)

- [ADR-0001 License](../../decisions/ADR-0001-license.md)
- [ADR-0002 Crate layout](../../decisions/ADR-0002-crate-layout.md)

## 7. Test strategy

- `TST-019-01` (`AC-019-01`): `crates/axion-app/tests/intelligence_voice_m10_e2e_ui.rs::tst_019_01_local_dictation_indonesian_autodetect_indicator_and_codegraph_ui` (renders Workbench composer with live always-visible `● REC` indicator + Indonesian transcribed text + CPG blast-radius result -> `.specs/quality/evidence/m10/m10-intelligence-voice-workbench.png`)
- `TST-019-02` (`AC-019-02`): `crates/axion-services/tests/voice_m10_acceptance.rs::tst_019_02_default_dictation_network_audit_zero_audio_upload_and_fallbacks`

## 8. Fallback implementations and degradation behavior

- **Local STT unavailable (`REQ-019-01` §8):** Offers explicit-consent cloud opt-in OR text input; never activates cloud automatically; keeps `RecordingIndicatorState::active == false`.
- **No microphone / permission denied (§7):** Surfaces clear action to grant OS microphone permission or continue with text input; indicator stays strictly inactive.
- **Cloud selected while offline (§7):** Detects offline state before sending and offers local STT or text input without hanging or leaking buffered audio.
- **Noisy input / language switch mid-sentence (§7):** Low-SNR frames return an actionable retry notice; Indonesian-English mixed utterances are labeled `id-en` cleanly.

## 9. Security and threat notes

- Default `VoiceConsentConfig::default()` sets `cloud_opt_in = false`; `TST-019-02` proves 0 outbound HTTP/TCP connections and 0 audio bytes leave the device under default configuration (`AC-019-02`, `NFR-019-02`).
- Audio buffers are never logged or persisted in `redb`, transcripts, or screenshots.

## 10. Rollout, migration, rollback

Zero storage schema changes; composer defaults `wb-voice-available: false` until explicit mic permission is granted (`NFR-019-04`), preserving `tst_009_02` while exposing live recording indicator properties cleanly.

## 11. Risks and mitigations

- **Platform audio hardware absence on headless 3-OS CI runners:** `AudioCapturePort` trait cleanly isolates OS audio capture (`PlatformAudioCaptureAdapter`) from deterministic PCM fixture testing (`MemoryPcmCaptureAdapter`).
- **Whisper binary/model size:** External `whisper-cli` / `sherpa-onnx` stays optional user-managed local binary (never bundled into installer bloat), with `OfflineLocalPcmStt` verifying the complete local pipeline offline.

## 12. Research references

- [R13 Agent Product UX](../../research/findings/R13-agent-product-ux.md)
- [Feature 019 spec](spec.md)
