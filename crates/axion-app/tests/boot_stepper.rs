//! Integration tests for `T005` (`SplashWindow.slint` & async 4-stage Rust boot stepper).

use axion_app::appearance::apply_theme_mode;
use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::boot_bridge::{
    DbRecoveryAction, StartupPreferences, apply_boot_event_to_splash, peek_startup_preferences,
    recover_or_quarantine_db,
};
use axion_app::{BrandMedia, SplashWindow, Theme};
use axion_core::AppRoute;
use axion_services::boot::{BOOT_TOTAL_STEPS, BootEvent, run_boot_sequence};
use axion_storage::schema::{OnboardingStateRecord, PermissionTier, ThemeMode};
use axion_storage::{AxionStore, now_ms};
use slint::ComponentHandle;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use std::rc::Rc;
use tempfile::tempdir;
use tokio::sync::mpsc;

struct HeadlessPlatform;

impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(slint::PhysicalSize::new(520, 360));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    // Slint stores its context per thread, and libtest may run each test on a different one.
    let _ = slint::platform::set_platform(Box::new(HeadlessPlatform));
}

#[test]
fn boot_stepper_routes_first_run_and_returning_user_under_1200ms()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let db_path = dir.path().join("axion.redb");

    // 1. First-run boot: expects 4 steps -> AppRoute::Onboarding under 1.2s.
    let splash = SplashWindow::new()?;
    hydrate_brand_media(&splash.global::<BrandMedia>(), &resolve_assets_root())?;

    let (tx, mut rx) = mpsc::channel::<BootEvent>(16);
    rt.spawn(run_boot_sequence(db_path.clone(), tx));

    let mut seen_steps = Vec::new();
    let mut first_route = None;
    let mut first_elapsed = u64::MAX;

    rt.block_on(async {
        while let Some(event) = rx.recv().await {
            apply_boot_event_to_splash(&splash, &event);
            match event {
                BootEvent::StepUpdated { step_index, .. } => seen_steps.push(step_index),
                BootEvent::Completed {
                    elapsed_ms,
                    next_route,
                    store,
                    ..
                } => {
                    first_elapsed = elapsed_ms;
                    first_route = Some(next_route);
                    // Mark onboarding completed so second (warm) boot routes to Home.
                    let _ = store.save_onboarding_state(&OnboardingStateRecord {
                        completed: true,
                        skipped: false,
                        current_step: 5,
                        display_name: "Felix".to_string(),
                        ui_language: "en".to_string(),
                        theme_mode: ThemeMode::ObsidianDark,
                        default_workspace_id: None,
                        domain_focus_packs: vec![],
                        default_permission_tier: PermissionTier::WorkspaceWrite,
                        updated_at_ms: now_ms(),
                    });
                }
                BootEvent::Failed { code, message, .. } => {
                    panic!("unexpected boot failure {code}: {message}");
                }
            }
        }
    });

    assert_eq!(seen_steps, vec![1, 2, 3, BOOT_TOTAL_STEPS]);
    assert_eq!(first_route, Some(AppRoute::Onboarding));
    assert!(
        first_elapsed < 1200,
        "first boot exceeded 1.2s budget: {first_elapsed}ms"
    );
    assert_eq!(splash.get_ui_state().as_str(), "populated");

    // 2. Returning user warm launch: routes directly to AppRoute::Home in < 1.2s.
    let (tx2, mut rx2) = mpsc::channel::<BootEvent>(16);
    rt.spawn(run_boot_sequence(db_path, tx2));
    let mut warm_route = None;
    let mut warm_elapsed = u64::MAX;
    rt.block_on(async {
        while let Some(event) = rx2.recv().await {
            apply_boot_event_to_splash(&splash, &event);
            if let BootEvent::Completed {
                elapsed_ms,
                next_route,
                ..
            } = event
            {
                warm_elapsed = elapsed_ms;
                warm_route = Some(next_route);
            }
        }
    });

    assert_eq!(warm_route, Some(AppRoute::Home));
    assert!(
        warm_elapsed < 1200,
        "warm boot exceeded 1.2s budget: {warm_elapsed}ms"
    );
    Ok(())
}

#[test]
fn boot_stepper_surfaces_storage_error_cleanly_on_locked_or_corrupt_db()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let db_path = dir.path().join("locked.redb");

    // Hold exclusive redb file lock in current process to trigger AXION_ERR_STORAGE_OPEN.
    let _held_lock = AxionStore::open_and_migrate(&db_path)?;

    let splash = SplashWindow::new()?;
    let (tx, mut rx) = mpsc::channel::<BootEvent>(16);
    rt.spawn(run_boot_sequence(db_path, tx));

    let mut failed_code = None;
    rt.block_on(async {
        while let Some(event) = rx.recv().await {
            apply_boot_event_to_splash(&splash, &event);
            if let BootEvent::Failed { code, .. } = event {
                failed_code = Some(code);
            }
        }
    });

    assert_eq!(failed_code.as_deref(), Some("AXION_ERR_STORAGE_OPEN"));
    assert_eq!(splash.get_ui_state().as_str(), "error");
    assert_eq!(splash.get_error_code().as_str(), "AXION_ERR_STORAGE_OPEN");

    // While DB is exclusively locked, peek_startup_preferences must fall back safely without panic.
    let fallback = peek_startup_preferences(&dir.path().join("locked.redb"));
    assert_eq!(fallback, StartupPreferences::default());

    // After saving SakuraRose + Bahasa Indonesia into a fresh DB, peek loads both & applies to SplashWindow.
    let themed_db = dir.path().join("themed.redb");
    {
        let store = AxionStore::open_and_migrate(&themed_db)?;
        store.save_onboarding_state(&OnboardingStateRecord {
            completed: true,
            skipped: false,
            current_step: 5,
            display_name: "Felix".into(),
            ui_language: "id".into(),
            theme_mode: ThemeMode::SakuraRose,
            default_workspace_id: None,
            domain_focus_packs: vec![],
            default_permission_tier: PermissionTier::WorkspaceWrite,
            updated_at_ms: now_ms(),
        })?;
    }
    let prefs = peek_startup_preferences(&themed_db);
    assert_eq!(prefs.theme_mode, ThemeMode::SakuraRose);
    assert_eq!(prefs.ui_language, "id");
    apply_theme_mode(&splash.global::<Theme>(), prefs.theme_mode);
    assert!(!splash.global::<Theme>().get_dark_mode());
    assert_eq!(splash.global::<Theme>().get_palette_index(), 7);
    Ok(())
}

#[test]
fn restore_savepoint_recovers_backup_or_quarantines_corrupt_db()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;

    // Case A: no backup available -> quarantines corrupt/legacy DB cleanly so fresh boot succeeds.
    let db_a = dir.path().join("no_backup.redb");
    let legacy_bytes = b"LEGACY_NOV28_TRUNCATED_ENVELOPE_BYTES";
    std::fs::write(&db_a, legacy_bytes)?;
    let action_a = recover_or_quarantine_db(&db_a)?;
    match action_a {
        DbRecoveryAction::QuarantinedLegacyOrCorrupt { quarantined_path } => {
            assert!(quarantined_path.is_file());
            assert_eq!(std::fs::read(&quarantined_path)?, legacy_bytes);
        }
        other => panic!("expected QuarantinedLegacyOrCorrupt, got {other:?}"),
    }
    assert!(!db_a.exists());
    let fresh_store = AxionStore::open_and_migrate(&db_a)?;
    drop(fresh_store);

    // Case B: valid `.bak-v1-*` backup present -> quarantines corrupt DB and restores verified backup.
    let sub_b = dir.path().join("with_backup");
    std::fs::create_dir_all(&sub_b)?;
    let db_b = sub_b.join("axion.redb");
    {
        let store = AxionStore::open_and_migrate(&db_b)?;
        store.save_onboarding_state(&OnboardingStateRecord {
            completed: true,
            skipped: false,
            current_step: 5,
            display_name: "RestoredUser".to_string(),
            ui_language: "en".to_string(),
            theme_mode: ThemeMode::ObsidianDark,
            default_workspace_id: None,
            domain_focus_packs: vec![],
            default_permission_tier: PermissionTier::WorkspaceWrite,
            updated_at_ms: now_ms(),
        })?;
    }
    let backup_b = sub_b.join("axion.redb.bak-v1-1700000000000");
    std::fs::copy(&db_b, &backup_b)?;
    std::fs::write(&db_b, b"CORRUPT_CURRENT_FILE")?;

    let action_b = recover_or_quarantine_db(&db_b)?;
    match action_b {
        DbRecoveryAction::RestoredBackup {
            quarantined_path,
            restored_from,
        } => {
            assert!(quarantined_path.is_file());
            assert_eq!(restored_from, backup_b);
        }
        other => panic!("expected RestoredBackup, got {other:?}"),
    }
    let restored_store = AxionStore::open_and_migrate(&db_b)?;
    let state = restored_store
        .get_onboarding_state()?
        .ok_or("expected restored onboarding state")?;
    assert_eq!(state.display_name, "RestoredUser");
    Ok(())
}
