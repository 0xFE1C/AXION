//! Thin Slint UI bridge connecting `axion_services::boot::run_boot_sequence` to `SplashWindow`
//! strictly via `slint::invoke_from_event_loop` (`INV-001`, `PIT-001`).

use crate::SplashWindow;
use axion_core::AppRoute;
use axion_services::boot::{BootEvent, run_boot_sequence};
use axion_storage::schema::ThemeMode;
use axion_storage::{AxionStore, now_ms};
use slint::{ComponentHandle, SharedString};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Startup appearance & language preferences peeked from `redb` before showing `SplashWindow`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupPreferences {
    pub theme_mode: ThemeMode,
    pub ui_language: String,
}

impl Default for StartupPreferences {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::ObsidianDark,
            ui_language: "en".to_string(),
        }
    }
}

/// Non-destructively peeks persisted [`ThemeMode`] and `ui_language` from `db_path` if present.
///
/// Immediately drops the `AxionStore` handle so the exclusive `redb` file lock is released before
/// `run_boot_sequence` executes. Falls back cleanly to [`StartupPreferences::default`] on first
/// launch or if the DB is currently locked/corrupt (leaving full recovery to `spawn_splash_boot`).
#[must_use]
pub fn peek_startup_preferences(db_path: &Path) -> StartupPreferences {
    if !db_path.exists() {
        return StartupPreferences::default();
    }
    let Ok(store) = AxionStore::open_and_migrate(db_path) else {
        return StartupPreferences::default();
    };
    let prefs = match store.get_onboarding_state() {
        Ok(Some(ob)) => StartupPreferences {
            theme_mode: ob.theme_mode,
            ui_language: if ob.ui_language.trim().is_empty() {
                "en".to_string()
            } else {
                ob.ui_language
            },
        },
        _ => StartupPreferences::default(),
    };
    drop(store);
    prefs
}

/// Minimum visual cadence per boot milestone on desktop launches so the 4-stage
/// animated splash progress is clearly visible while staying inside the `< 1.2s` warm budget.
const SPLASH_STEP_PACING: Duration = Duration::from_millis(230);

/// Brief emerald-ready hold at 100% before fading seamlessly into `AppWindow`.
const SPLASH_READY_HOLD: Duration = Duration::from_millis(200);

/// Outcome handed back to the application lifecycle once the splash stepper finishes.
#[derive(Debug)]
pub struct BootOutcome {
    pub elapsed_ms: u64,
    pub next_route: AppRoute,
    pub store: AxionStore,
    pub provider_count: usize,
    pub workspace_count: usize,
}

/// Resolves the canonical `~/.axion/axion.redb` path for desktop launches.
#[must_use]
pub fn default_db_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".axion")
        .join("axion.redb")
}

/// Outcome of recovering or quarantining an incompatible or corrupted local `redb` store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbRecoveryAction {
    RestoredBackup {
        quarantined_path: PathBuf,
        restored_from: PathBuf,
    },
    QuarantinedLegacyOrCorrupt {
        quarantined_path: PathBuf,
    },
    AlreadyClean,
}

/// Non-destructively quarantines an unreadable or legacy `redb` database file and either restores
/// the newest verified `.bak-v*` backup or leaves `db_path` clear for a clean schema bootstrap.
pub fn recover_or_quarantine_db(db_path: &Path) -> Result<DbRecoveryAction, std::io::Error> {
    if !db_path.exists() {
        return Ok(DbRecoveryAction::AlreadyClean);
    }

    let parent = db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = db_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("axion.redb");
    let quarantined_path = parent.join(format!("{file_name}.quarantine-{}", now_ms()));

    std::fs::rename(db_path, &quarantined_path)?;

    let backup_prefix = format!("{file_name}.bak-v");
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(parent)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| name.starts_with(&backup_prefix))
        })
        .collect();
    // Sort newest backup name first (`*.bak-v<ver>-<timestamp>`).
    candidates.sort_by(|a, b| b.cmp(a));

    for candidate in candidates {
        if std::fs::copy(&candidate, db_path).is_err() {
            let _ = std::fs::remove_file(db_path);
            continue;
        }
        if let Ok(store) = AxionStore::open_and_migrate(db_path) {
            drop(store);
            return Ok(DbRecoveryAction::RestoredBackup {
                quarantined_path,
                restored_from: candidate,
            });
        }
        let _ = std::fs::remove_file(db_path);
    }

    Ok(DbRecoveryAction::QuarantinedLegacyOrCorrupt { quarantined_path })
}

/// Applies a single [`BootEvent`] onto `SplashWindow` on the UI thread.
pub fn apply_boot_event_to_splash(splash: &SplashWindow, event: &BootEvent) {
    match event {
        BootEvent::StepUpdated {
            step_index,
            label,
            progress_ratio,
            ..
        } => {
            splash.set_ui_state(SharedString::from("loading"));
            splash.set_step_index(i32::from(*step_index));
            splash.set_progress_ratio(*progress_ratio);
            splash.set_status_label(SharedString::from(label.as_str()));
        }
        BootEvent::Completed { .. } => {
            splash.set_ui_state(SharedString::from("populated"));
            splash.set_step_index(5);
            splash.set_progress_ratio(1.0);
            splash.set_status_label(SharedString::from("Ready · Launching AXION"));
        }
        BootEvent::Failed {
            code,
            message,
            remediation,
        } => {
            splash.set_ui_state(SharedString::from("error"));
            splash.set_error_code(SharedString::from(code.as_str()));
            splash.set_error_message(SharedString::from(message.as_str()));
            splash.set_error_remediation(SharedString::from(remediation.as_str()));
        }
    }
}

/// Spawns AXION's async boot stepper on `runtime` and marshals every milestone onto `splash`.
///
/// Real `axion_services::boot::run_boot_sequence` executes immediately at native speed, while
/// UI milestone updates are paced smoothly (`~1.1s` total) so users clearly see the splash
/// screen reveal instead of a 1ms invisible flash. Failures bypass pacing and render instantly.
pub fn spawn_splash_boot(
    runtime: &tokio::runtime::Handle,
    splash: &SplashWindow,
    db_path: PathBuf,
    on_complete: impl FnOnce(BootOutcome) + Send + 'static,
) {
    let weak = splash.as_weak();
    let (tx, mut rx) = mpsc::channel::<BootEvent>(16);

    runtime.spawn(run_boot_sequence(db_path, tx));
    runtime.spawn(async move {
        let mut complete_cb = Some(on_complete);
        let mut last_visual_step: Option<Instant> = None;

        while let Some(event) = rx.recv().await {
            match event {
                BootEvent::StepUpdated {
                    step_index,
                    total_steps,
                    label,
                    progress_ratio,
                } => {
                    if let Some(prev) = last_visual_step {
                        let remaining = SPLASH_STEP_PACING.saturating_sub(prev.elapsed());
                        if !remaining.is_zero() {
                            tokio::time::sleep(remaining).await;
                        }
                    }
                    last_visual_step = Some(Instant::now());

                    let weak_ui = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_ui.upgrade() {
                            apply_boot_event_to_splash(
                                &ui,
                                &BootEvent::StepUpdated {
                                    step_index,
                                    total_steps,
                                    label,
                                    progress_ratio,
                                },
                            );
                        }
                    });
                }
                BootEvent::Completed {
                    elapsed_ms,
                    next_route,
                    store,
                    provider_count,
                    workspace_count,
                } => {
                    if let Some(prev) = last_visual_step {
                        let remaining = SPLASH_STEP_PACING.saturating_sub(prev.elapsed());
                        if !remaining.is_zero() {
                            tokio::time::sleep(remaining).await;
                        }
                    }

                    let weak_ui = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_ui.upgrade() {
                            ui.set_ui_state(SharedString::from("populated"));
                            ui.set_step_index(5);
                            ui.set_progress_ratio(1.0);
                            ui.set_status_label(SharedString::from("Ready · Launching AXION"));
                        }
                    });

                    tokio::time::sleep(SPLASH_READY_HOLD).await;

                    if let Some(cb) = complete_cb.take() {
                        cb(BootOutcome {
                            elapsed_ms,
                            next_route,
                            store,
                            provider_count,
                            workspace_count,
                        });
                    }
                    break;
                }
                BootEvent::Failed {
                    code,
                    message,
                    remediation,
                } => {
                    let weak_ui = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_ui.upgrade() {
                            apply_boot_event_to_splash(
                                &ui,
                                &BootEvent::Failed {
                                    code,
                                    message,
                                    remediation,
                                },
                            );
                        }
                    });
                    break;
                }
            }
        }
    });
}
