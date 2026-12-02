//! Milestone M10 Voice Input Network Privacy Audit & Fallback Tests (`Feature 019`, `AC-019-02`).
//!
//! Proves:
//! - Default configuration (`VoiceConsentConfig::default()`) sends **0 audio bytes** and makes
//!   **0 network requests** (`AC-019-02`, `NFR-019-02`).
//! - Explicit microphone permission is enforced before capture (`NFR-019-04`).
//! - Indonesian (`id`) and code-switched Indonesian+English (`id-en`) auto-detect offline.
//! - Recording indicator stays accurate on errors, noisy input, unavailable local STT (§8), and
//!   cloud-offline degradation (§7).
//! - Cloud STT ONLY transmits when `cloud_opt_in == true` with explicit consent.

#![allow(clippy::expect_used)]

use axion_services::voice::{
    CloudConsentSttEngine, DictationTurnOutcome, LocalWhisperCliStt, MemoryPcmCaptureAdapter,
    MicrophonePermissionState, NetworkAudioAuditProbe, OfflineLocalPcmStt,
    OfflineMultilingualDetector, PlatformAudioCaptureAdapter, SpeechToTextEngine,
    VoiceConsentConfig, VoiceDictationController, VoiceEngineMode,
};
use std::path::PathBuf;

#[test]
fn tst_019_02_default_dictation_network_audit_zero_audio_upload_and_fallbacks() {
    let default_consent = VoiceConsentConfig::default();
    assert!(!default_consent.cloud_opt_in);
    assert!(!default_consent.save_audio_artifact);

    let probe = NetworkAudioAuditProbe::new();
    let cloud_stt = CloudConsentSttEngine::new(
        "openai-whisper-cloud",
        "https://api.openai.com/v1/audio/transcriptions",
        probe.clone(),
    );
    let local_stt = OfflineLocalPcmStt;
    let detector = OfflineMultilingualDetector;

    // 1. Explicit microphone permission enforcement (`NFR-019-04`): NotRequested / Denied / NoMic fail closed.
    let mut ctrl = VoiceDictationController::new();
    let id_capture = MemoryPcmCaptureAdapter::clean_speech(
        "Tolong periksa fungsi compute_tax dan jalankan semua pengujian pada aplikasi ini",
    );
    let perm_err = ctrl
        .run_push_to_talk_turn(
            &id_capture,
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &default_consent,
        )
        .expect_err("must require explicit mic permission");
    assert_eq!(perm_err.code(), "AXION_ERR_VOICE_MIC_PERMISSION");
    assert!(!ctrl.indicator.active);
    assert_eq!(probe.request_count(), 0);
    assert_eq!(probe.bytes_sent(), 0);

    ctrl.set_microphone_permission(MicrophonePermissionState::NoMicrophoneDetected);
    let nomic_err = ctrl
        .run_push_to_talk_turn(
            &PlatformAudioCaptureAdapter {
                has_device_override: Some(false),
            },
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &default_consent,
        )
        .expect_err("no mic must fail cleanly");
    assert_eq!(nomic_err.code(), "AXION_ERR_VOICE_NO_MIC");
    assert!(!ctrl.indicator.active);

    // 2. Grant explicit mic permission -> run default push-to-talk dictation -> ZERO network audio!
    ctrl.set_microphone_permission(MicrophonePermissionState::Granted);
    let outcome = ctrl
        .run_push_to_talk_turn(
            &id_capture,
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &default_consent,
        )
        .expect("default local dictation must succeed");

    match outcome {
        DictationTurnOutcome::Transcribed {
            text,
            detected_language,
            audit,
        } => {
            assert!(text.contains("compute_tax"));
            assert_eq!(detected_language.code, "id");
            assert!(detected_language.is_indonesian);
            assert_eq!(audit.mode, VoiceEngineMode::LocalOnDevice);
            assert!(audit.indicator_visible_throughout);
            assert!(audit.latency_ms <= ctrl.latency_budget_ms);
            assert_eq!(audit.outbound_audio_bytes, 0);
            assert_eq!(audit.network_requests_attempted, 0);
            assert!(!audit.cloud_consent_granted);
            assert!(!audit.audio_persisted_to_disk);
        }
        other => panic!("expected Transcribed, got {other:?}"),
    }
    assert_eq!(
        probe.request_count(),
        0,
        "default dictation MUST NOT touch network"
    );
    assert_eq!(
        probe.bytes_sent(),
        0,
        "default dictation MUST send 0 audio bytes"
    );
    assert!(
        !ctrl.indicator.active,
        "indicator returns to idle after turn"
    );
    assert!(ctrl.composer_buffer.contains("compute_tax"));

    // 3. Direct invocation of cloud STT without consent MUST be hard-blocked with 0 bytes sent.
    let raw_audio = axion_services::voice::AudioCapturePort::capture_utterance(
        &id_capture,
        MicrophonePermissionState::Granted,
    )
    .expect("capture");
    let consent_err = cloud_stt
        .transcribe(&raw_audio, &default_consent)
        .expect_err("cloud STT without consent must be rejected");
    assert_eq!(consent_err.code(), "AXION_ERR_VOICE_CLOUD_CONSENT");
    assert_eq!(probe.request_count(), 0);
    assert_eq!(probe.bytes_sent(), 0);

    // 4. Indonesian + English mid-sentence code-switching (§7).
    let mixed_capture = MemoryPcmCaptureAdapter::clean_speech(
        "Tolong update function checkout dan merge branch feature untuk aplikasi ini",
    );
    let mixed = ctrl
        .run_push_to_talk_turn(
            &mixed_capture,
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &default_consent,
        )
        .expect("code-switched dictation");
    match mixed {
        DictationTurnOutcome::Transcribed {
            detected_language,
            audit,
            ..
        } => {
            assert_eq!(detected_language.code, "id-en");
            assert!(detected_language.is_indonesian);
            assert!(detected_language.code_switched);
            assert_eq!(audit.outbound_audio_bytes, 0);
        }
        other => panic!("expected Transcribed, got {other:?}"),
    }

    // 5. Noisy input (§7) returns actionable retry without leaking audio or leaving indicator stuck.
    let noisy = ctrl
        .run_push_to_talk_turn(
            &MemoryPcmCaptureAdapter::noisy_input(),
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &default_consent,
        )
        .expect("noisy input handled");
    assert!(matches!(
        noisy,
        DictationTurnOutcome::NoisyInputRetry {
            indicator_active: false,
            ..
        }
    ));
    assert_eq!(probe.request_count(), 0);

    // 6. Local STT unavailable (`REQ-019-01` §8): offers cloud opt-in OR text input, NEVER auto-uploads!
    let missing_whisper = LocalWhisperCliStt::new(
        PathBuf::from("/nonexistent/whisper-cli"),
        PathBuf::from("/nonexistent/ggml-base.bin"),
    );
    assert!(!missing_whisper.is_available());
    let unavailable = ctrl
        .run_push_to_talk_turn(
            &id_capture,
            Some(&missing_whisper),
            Some(&cloud_stt),
            &detector,
            &default_consent,
        )
        .expect("fallback handled cleanly");
    match unavailable {
        DictationTurnOutcome::LocalSttUnavailableFallback {
            offered_actions,
            indicator_active,
            ..
        } => {
            assert!(!indicator_active);
            assert!(
                offered_actions
                    .iter()
                    .any(|a| a.contains("Explicit Consent"))
            );
            assert!(offered_actions.iter().any(|a| a.contains("Text Input")));
        }
        other => panic!("expected LocalSttUnavailableFallback, got {other:?}"),
    }
    assert_eq!(probe.request_count(), 0);

    // 7. Cloud opted-in while offline (§7): refuses cleanly with 0 network requests.
    let cloud_offline = VoiceConsentConfig {
        cloud_opt_in: true,
        consented_provider: Some("openai-whisper-cloud".into()),
        consented_at_ms: Some(1_764_000_000_000),
        offline_mode: true,
        save_audio_artifact: false,
    };
    let offline_out = ctrl
        .run_push_to_talk_turn(
            &id_capture,
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &cloud_offline,
        )
        .expect("cloud offline fallback");
    assert!(matches!(
        offline_out,
        DictationTurnOutcome::CloudOfflineFallback {
            indicator_active: false,
            ..
        }
    ));
    assert_eq!(probe.request_count(), 0);

    // 8. Cloud explicitly opted-in while online: transmits strictly because user consented.
    let cloud_online = VoiceConsentConfig {
        offline_mode: false,
        ..cloud_offline
    };
    let cloud_out = ctrl
        .run_push_to_talk_turn(
            &id_capture,
            Some(&local_stt),
            Some(&cloud_stt),
            &detector,
            &cloud_online,
        )
        .expect("consented cloud dictation");
    match cloud_out {
        DictationTurnOutcome::Transcribed { audit, .. } => {
            assert_eq!(audit.mode, VoiceEngineMode::CloudConsented);
            assert!(audit.cloud_consent_granted);
            assert_eq!(audit.network_requests_attempted, 1);
            assert!(audit.outbound_audio_bytes > 0);
        }
        other => panic!("expected Transcribed via cloud, got {other:?}"),
    }
    assert_eq!(probe.request_count(), 1);
    assert!(probe.bytes_sent() > 0);
}
