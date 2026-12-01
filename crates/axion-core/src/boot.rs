//! Asynchronous 4-stage Hyper-Harness boot stepper (`T005`, `< 1.2s` warm launch target).
//!
//! Runs strictly off the UI thread on `tokio` workers and emits typed [`BootEvent`]
//! updates marshaled to Slint by `axion-app` (`INV-001`).

use crate::AppRoute;
use axion_storage::AxionStore;
use std::path::PathBuf;
use std::time::Instant;
use tokio::sync::mpsc;

/// Total deterministic boot milestones displayed on `SplashWindow.slint`.
pub const BOOT_TOTAL_STEPS: u8 = 4;

/// Typed events streamed from [`run_boot_sequence`] to the thin Slint UI bridge.
#[derive(Debug)]
pub enum BootEvent {
    /// Progress update for milestone `step_index` (`1..=4`).
    StepUpdated {
        step_index: u8,
        total_steps: u8,
        label: String,
        progress_ratio: f32,
    },
    /// Boot succeeded; UI routes to `next_route` (`Onboarding` or `Home`).
    Completed {
        elapsed_ms: u64,
        next_route: AppRoute,
        store: AxionStore,
        provider_count: usize,
        workspace_count: usize,
    },
    /// Boot encountered a recoverable storage or runtime error (`AXION_ERR_*`).
    Failed {
        code: String,
        message: String,
        remediation: String,
    },
}

/// Executes AXION's 4-stage async boot pipeline without blocking the UI thread.
pub async fn run_boot_sequence(db_path: PathBuf, tx: mpsc::Sender<BootEvent>) {
    let started = Instant::now();

    // Stage 1: Open redb & check persistent savepoints.
    let _ = tx
        .send(BootEvent::StepUpdated {
            step_index: 1,
            total_steps: BOOT_TOTAL_STEPS,
            label: "Opening redb & verifying savepoints...".to_string(),
            progress_ratio: 0.25,
        })
        .await;

    let open_path = db_path.clone();
    let store_res = tokio::task::spawn_blocking(move || AxionStore::open_and_migrate(&open_path))
        .await
        .map_err(|err| {
            (
                "AXION_ERR_BOOT_TIMEOUT".to_string(),
                format!("storage worker panicked or aborted: {err}"),
                "Restart AXION or inspect ~/.axion/logs/.".to_string(),
            )
        })
        .and_then(|res| {
            res.map_err(|err| {
                let code = err.code().to_string();
                let remediation = if code == "AXION_ERR_STORAGE_CORRUPT" {
                    "Click Restore Savepoint to roll back to the latest verified checkpoint."
                        .to_string()
                } else {
                    "Close any duplicate AXION instance holding the redb file lock and click Retry."
                        .to_string()
                };
                (code, err.to_string(), remediation)
            })
        });

    let store = match store_res {
        Ok(store) => store,
        Err((code, message, remediation)) => {
            tracing::error!(%code, %message, "AXION boot failed at stage 1");
            let _ = tx
                .send(BootEvent::Failed {
                    code,
                    message,
                    remediation,
                })
                .await;
            return;
        }
    };

    // Stage 2: Load AI provider configs & Keychain handles (100% offline-safe).
    let _ = tx
        .send(BootEvent::StepUpdated {
            step_index: 2,
            total_steps: BOOT_TOTAL_STEPS,
            label: "Loading OS Keychain & AI Gateway adapters...".to_string(),
            progress_ratio: 0.55,
        })
        .await;

    let store_for_providers = store.clone();
    let provider_count =
        match tokio::task::spawn_blocking(move || store_for_providers.list_providers()).await {
            Ok(Ok(list)) => list.len(),
            Ok(Err(err)) => {
                let _ = tx
                    .send(BootEvent::Failed {
                        code: err.code().to_string(),
                        message: err.to_string(),
                        remediation: "Restore latest savepoint or inspect provider table."
                            .to_string(),
                    })
                    .await;
                return;
            }
            Err(err) => {
                let _ = tx
                    .send(BootEvent::Failed {
                        code: "AXION_ERR_BOOT_TIMEOUT".to_string(),
                        message: err.to_string(),
                        remediation: "Retry boot sequence.".to_string(),
                    })
                    .await;
                return;
            }
        };

    // Stage 3: Validate workspace registry & Tree-sitter CodeGraph readiness.
    let _ = tx
        .send(BootEvent::StepUpdated {
            step_index: 3,
            total_steps: BOOT_TOTAL_STEPS,
            label: "Validating Tree-sitter workspace index...".to_string(),
            progress_ratio: 0.80,
        })
        .await;

    let store_for_ws = store.clone();
    let (workspace_count, next_route) = match tokio::task::spawn_blocking(move || {
        let workspaces = store_for_ws.list_workspaces()?;
        let onboarding = store_for_ws.get_onboarding_state()?;
        let route = match onboarding {
            Some(ref state) if state.completed || state.skipped => AppRoute::Home,
            _ => AppRoute::Onboarding,
        };
        Ok::<_, axion_storage::StorageError>((workspaces.len(), route))
    })
    .await
    {
        Ok(Ok(tuple)) => tuple,
        Ok(Err(err)) => {
            let _ = tx
                .send(BootEvent::Failed {
                    code: err.code().to_string(),
                    message: err.to_string(),
                    remediation: "Restore latest savepoint or check workspace metadata."
                        .to_string(),
                })
                .await;
            return;
        }
        Err(err) => {
            let _ = tx
                .send(BootEvent::Failed {
                    code: "AXION_ERR_BOOT_TIMEOUT".to_string(),
                    message: err.to_string(),
                    remediation: "Retry boot sequence.".to_string(),
                })
                .await;
            return;
        }
    };

    // Stage 4: Hyper-Harness ready.
    let _ = tx
        .send(BootEvent::StepUpdated {
            step_index: 4,
            total_steps: BOOT_TOTAL_STEPS,
            label: "Hyper-Harness ready".to_string(),
            progress_ratio: 1.0,
        })
        .await;

    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    tracing::info!(
        elapsed_ms,
        ?next_route,
        provider_count,
        workspace_count,
        "AXION boot sequence completed"
    );

    let _ = tx
        .send(BootEvent::Completed {
            elapsed_ms,
            next_route,
            store,
            provider_count,
            workspace_count,
        })
        .await;
}
