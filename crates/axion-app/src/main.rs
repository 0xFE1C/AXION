//! AXION native desktop binary entry point.
//!
//! Launches `SplashWindow` over the obsidian orbital backdrop, executes the 4-stage async
//! `tokio` boot stepper (`axion_services::boot::run_boot_sequence`), and transitions seamlessly
//! into `AppWindow` (`Onboarding` or `Home`) inside a single `slint::run_event_loop()`
//! via `slint::invoke_from_event_loop` (`INV-001`).

use axion_app::appearance::{
    apply_theme_id, apply_theme_mode, apply_ui_language, normalize_ui_language, theme_mode_to_id,
};
use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::boot_bridge::{
    BootOutcome, DbRecoveryAction, default_db_path, peek_startup_preferences,
    recover_or_quarantine_db, spawn_splash_boot,
};
use axion_app::{
    AppWindow, BrandMedia, SessionTabModel, SplashWindow, Theme, TimelineEntryModel,
    WorkspaceTreeItemModel,
};
use axion_core::AppRoute;
use axion_core::composer::{
    attachment_from_path, suggest_context_mentions, suggest_slash_commands,
};
use axion_core::permissions::SandboxLevel;
use axion_services::chat::ChatSessionController;
use axion_services::checkpoints::WorkspaceCheckpointManager;
use axion_services::ipc::SessionService;
use axion_services::killswitch::KillSwitchCoordinator;
use axion_services::onboarding::OnboardingService;
use axion_services::sandbox::probe_platform_sandbox;
use axion_storage::AxionStore;
use axion_storage::now_ms;
use axion_storage::schema::{
    ApprovalStatus, EpisodicEventKind, EpisodicEventRecord, ExecutionMode, IdBytes, PermissionTier,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

fn hydrate_shell_from_store(main_window: &AppWindow, outcome: &BootOutcome) {
    if let Ok(Some(ob)) = outcome.store.get_onboarding_state() {
        if !ob.display_name.trim().is_empty() {
            main_window.set_user_display_name(SharedString::from(ob.display_name.as_str()));
        }
        apply_theme_mode(&main_window.global::<Theme>(), ob.theme_mode);
        main_window.set_theme_choice(SharedString::from(theme_mode_to_id(ob.theme_mode)));

        let persisted_lang = ob.ui_language.as_str();
        let canonical = normalize_ui_language(persisted_lang);
        let lang = if canonical.is_empty() {
            "en"
        } else {
            canonical
        };
        main_window.set_ui_language(SharedString::from(lang));
        if let Err(err) = apply_ui_language(lang) {
            tracing::warn!(?err, lang, "failed to apply persisted UI language");
        }
    }

    let mut tabs = vec![SessionTabModel {
        session_id: SharedString::from("new-session"),
        title: SharedString::from("New Session"),
        active: true,
        streaming: false,
    }];

    let mut ws_items = Vec::new();
    if let Ok(workspaces) = outcome.store.list_workspaces() {
        for ws in workspaces {
            ws_items.push(WorkspaceTreeItemModel {
                id: SharedString::from(format!("ws-{}", ws.name)),
                label: SharedString::from(ws.name.as_str()),
                is_folder: true,
                age_label: SharedString::from(""),
                has_active_dot: false,
            });
            if let Ok(sessions) = outcome.store.list_sessions_by_workspace(ws.workspace_id) {
                for sess in sessions.into_iter().take(6) {
                    ws_items.push(WorkspaceTreeItemModel {
                        id: SharedString::from(sess.title.as_str()),
                        label: SharedString::from(sess.title.as_str()),
                        is_folder: false,
                        age_label: SharedString::from("saved"),
                        has_active_dot: sess.unread,
                    });
                }
            }
        }
    }

    if let Ok(sessions) = outcome.store.list_all_sessions() {
        for sess in sessions.into_iter().take(4) {
            tabs.push(SessionTabModel {
                session_id: SharedString::from(sess.title.as_str()),
                title: SharedString::from(sess.title.as_str()),
                active: false,
                streaming: false,
            });
        }
    }

    if let Ok(approvals) = outcome.store.list_approvals() {
        let pending = approvals
            .iter()
            .filter(|a| a.status == ApprovalStatus::Pending)
            .count();
        main_window.set_pending_approval_count(i32::try_from(pending).unwrap_or(0));
    }

    main_window.set_tabs(ModelRc::new(VecModel::from(tabs)));
    main_window.set_workspace_items(ModelRc::new(VecModel::from(ws_items)));
}

fn wire_ui_callbacks(main_window: &AppWindow, runtime: tokio::runtime::Handle, store: AxionStore) {
    let timeline_model: Rc<VecModel<TimelineEntryModel>> = Rc::new(VecModel::default());
    main_window.set_wb_timeline(ModelRc::from(timeline_model.clone()));
    let attachments_model: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
    main_window.set_wb_attachments(ModelRc::from(attachments_model.clone()));
    let active_session_id: Rc<RefCell<Option<IdBytes>>> = Rc::new(RefCell::new(None));

    // Hydrate most recent session's dock state & transcript across restarts (`AC-009-05`).
    if let Ok(sessions) = store.list_all_sessions()
        && let Some(latest) = sessions.last()
        && let Ok(restored) = ChatSessionController::restore_session(&store, latest.session_id)
    {
        *active_session_id.borrow_mut() = Some(restored.session.session_id);
        main_window.set_wb_session_title(SharedString::from(restored.session.title.as_str()));
        main_window.set_wb_dock_tab(SharedString::from(
            restored.ui_state.active_dock_tab.as_str(),
        ));
        main_window.set_wb_dock_width(restored.ui_state.dock_width_px as f32);
        main_window.set_right_pane_open(restored.ui_state.dock_open);
        for row in restored.timeline_rows {
            timeline_model.push(TimelineEntryModel {
                entry_id: SharedString::from(row.entry_id),
                entry_kind: SharedString::from(row.entry_kind),
                author_role: SharedString::from(row.author_role),
                title: SharedString::from(row.title),
                body: SharedString::from(row.body),
                status: SharedString::from(row.status),
                savepoint_id: SharedString::from(row.savepoint_id),
                expanded: row.expanded,
            });
        }
    }

    // Real-time interface language switch across all 12 bundled catalogs (`04-uiux.md` §1.4)
    // plus off-thread redb persistence of the canonical catalog id.
    let rt_lang = runtime.clone();
    let store_lang = store.clone();
    main_window.on_language_selected(move |lang| {
        let requested = lang.to_string();
        let canonical = normalize_ui_language(&requested);
        if let Err(err) = apply_ui_language(canonical) {
            tracing::warn!(?err, lang = %requested, "failed to select bundled translation");
        }
        let persisted = if canonical.is_empty() {
            "en".to_string()
        } else {
            canonical.to_string()
        };
        let store_bg = store_lang.clone();
        rt_lang.spawn_blocking(move || {
            if let Ok(mut state) = OnboardingService::load_or_default(&store_bg) {
                state.ui_language = persisted;
                let _ = store_bg.save_onboarding_state(&state);
            }
        });
    });

    // Animated 9-palette appearance switch + off-thread redb persistence.
    let weak_theme = main_window.as_weak();
    let rt_theme = runtime.clone();
    let store_theme = store.clone();
    main_window.on_theme_selected(move |theme_id| {
        let id_str = theme_id.to_string();
        let resolved_mode = if let Some(ui) = weak_theme.upgrade() {
            apply_theme_id(&ui.global::<Theme>(), &id_str)
        } else {
            axion_app::appearance::theme_id_to_mode(&id_str)
        };
        let store_bg = store_theme.clone();
        rt_theme.spawn_blocking(move || {
            if let Ok(mut state) = OnboardingService::load_or_default(&store_bg) {
                state.theme_mode = resolved_mode;
                let _ = store_bg.save_onboarding_state(&state);
            }
        });
    });

    // Persist right-dock tab, width, and visibility per session (`AC-009-03`, `AC-009-05`).
    let rt_dock = runtime.clone();
    let store_dock = store.clone();
    let sid_dock = active_session_id.clone();
    main_window.on_workbench_dock_changed(move |tab, width, open| {
        let Some(session_id) = *sid_dock.borrow() else {
            return;
        };
        let tab_str = tab.to_string();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let width_px = width.max(0.0).round() as u32;
        let store_bg = store_dock.clone();
        rt_dock.spawn_blocking(move || {
            let _ = ChatSessionController::save_ui_state(
                &store_bg, session_id, &tab_str, width_px, open, true, 0,
            );
        });
    });

    // Composer `@` context & `/` slash-command suggestions (`AC-009-02`).
    let weak_edit = main_window.as_weak();
    main_window.on_workbench_prompt_edited(move |txt| {
        let Some(ui) = weak_edit.upgrade() else {
            return;
        };
        let s = txt.as_str();
        let cmds = suggest_slash_commands(s);
        if !cmds.is_empty() {
            let items: Vec<SharedString> = cmds.into_iter().map(SharedString::from).collect();
            ui.set_wb_suggestion_kind(SharedString::from("command"));
            ui.set_wb_suggestions(ModelRc::new(VecModel::from(items)));
            return;
        }
        let sample_files = vec![
            "Cargo.toml".to_string(),
            "ui/WorkbenchView.slint".to_string(),
            "crates/axion-core/src/lib.rs".to_string(),
        ];
        let mentions = suggest_context_mentions(s, &sample_files);
        if !mentions.is_empty() {
            let items: Vec<SharedString> = mentions.into_iter().map(SharedString::from).collect();
            ui.set_wb_suggestion_kind(SharedString::from("mention"));
            ui.set_wb_suggestions(ModelRc::new(VecModel::from(items)));
            return;
        }
        ui.set_wb_suggestion_kind(SharedString::from(""));
        ui.set_wb_suggestions(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
    });

    let weak_apply = main_window.as_weak();
    main_window.on_workbench_suggestion_applied(move |suggestion| {
        if let Some(ui) = weak_apply.upgrade() {
            let token = suggestion
                .split(" — ")
                .next()
                .unwrap_or(suggestion.as_str());
            ui.set_wb_prompt_text(SharedString::from(format!("{token} ")));
            ui.set_wb_suggestions(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
            ui.set_wb_suggestion_kind(SharedString::from(""));
        }
    });

    let att_drop = attachments_model.clone();
    main_window.on_workbench_files_dropped(move |path| {
        let item = attachment_from_path(path.as_str());
        if !item.display_name.is_empty() {
            att_drop.push(SharedString::from(item.display_name));
        }
    });

    let att_rm = attachments_model;
    main_window.on_workbench_attachment_removed(move |idx| {
        if let Ok(u) = usize::try_from(idx)
            && u < att_rm.row_count()
        {
            att_rm.remove(u);
        }
    });

    let tl_toggle = timeline_model.clone();
    main_window.on_workbench_toggle_entry(move |entry_id| {
        for i in 0..tl_toggle.row_count() {
            if let Some(mut row) = tl_toggle.row_data(i)
                && row.entry_id == entry_id
            {
                row.expanded = !row.expanded;
                tl_toggle.set_row_data(i, row);
                break;
            }
        }
    });

    // Surface honest per-OS sandbox guarantee (`REQ-008-03`, `NFR-008-04`) and wire global Kill Switch (`REQ-008-04`).
    let guarantee = probe_platform_sandbox();
    main_window.set_wb_sandbox_guarantee(SharedString::from(guarantee.summary.as_str()));
    main_window.set_wb_sandbox_level(SharedString::from(match guarantee.level {
        SandboxLevel::Enforced => "enforced",
        SandboxLevel::Partial => "partial",
        SandboxLevel::Unavailable => "unavailable",
    }));

    let kill_switch = KillSwitchCoordinator::default();
    kill_switch.arm();
    let ks_cb = kill_switch;
    let store_ks = store.clone();
    let rt_ks = runtime.clone();
    let sid_ks = active_session_id.clone();
    let weak_ks = main_window.as_weak();
    main_window.on_workbench_kill_switch(move || {
        let ks_bg = ks_cb.clone();
        let store_bg = store_ks.clone();
        let session_id = *sid_ks.borrow();
        let weak_ui = weak_ks.clone();
        rt_ks.spawn_blocking(move || {
            let report_text = match ks_bg.trigger(
                &store_bg,
                session_id,
                "operator clicked workbench Kill Switch",
            ) {
                Ok(report) => report.summary,
                Err(err) => format!("Kill switch error: {err}"),
            };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak_ui.upgrade() {
                    ui.set_wb_streaming(false);
                    ui.set_wb_kill_switch_tripped(true);
                    ui.set_wb_kill_switch_report(SharedString::from(report_text.as_str()));
                }
            });
        });
    });

    // Wire Savepoint / Checkpoint Rollback button (`REQ-006-03`, `AC-006-03`) off-thread.
    let store_rb = store.clone();
    let rt_rb = runtime.clone();
    let weak_rb = main_window.as_weak();
    main_window.on_workbench_rollback(move |checkpoint_id| {
        let cp_id = checkpoint_id.to_string();
        let store_bg = store_rb.clone();
        let ws_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let weak_ui = weak_rb.clone();
        rt_rb.spawn_blocking(move || {
            let summary =
                match WorkspaceCheckpointManager::undo_checkpoint(&store_bg, &ws_root, &cp_id) {
                    Ok(rep) => format!(
                        "Undo checkpoint {}: restored {} file(s), removed {} created file(s){}",
                        rep.checkpoint_id,
                        rep.restored_files.len(),
                        rep.removed_created_files.len(),
                        rep.warning.map_or_else(String::new, |w| format!(" ({w})"))
                    ),
                    Err(err) => format!("Checkpoint undo failed: {err}"),
                };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak_ui.upgrade() {
                    ui.set_wb_dock_changes(SharedString::from(summary.as_str()));
                }
            });
        });
    });

    let weak_submit = main_window.as_weak();
    let tl_submit = timeline_model.clone();
    let rt_submit = runtime.clone();
    let store_submit = store.clone();
    let sid_submit = active_session_id.clone();
    let persist_user_prompt = Rc::new(move |trimmed: String| {
        let title_preview: String = trimmed.chars().take(40).collect();
        tl_submit.push(TimelineEntryModel {
            entry_id: SharedString::from(format!("user-{}", tl_submit.row_count() + 1)),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("user"),
            title: SharedString::from("Operator"),
            body: SharedString::from(trimmed.as_str()),
            status: SharedString::from("done"),
            savepoint_id: SharedString::from(""),
            expanded: false,
        });
        if let Some(ui) = weak_submit.upgrade() {
            ui.set_wb_session_title(SharedString::from(title_preview.as_str()));
            ui.set_home_prompt_text(SharedString::from(""));
            ui.set_wb_prompt_text(SharedString::from(""));
        }
        let existing_sid = *sid_submit.borrow();
        let sid_cell = sid_submit.clone();
        let store_bg = store_submit.clone();
        let title_bg = title_preview;
        if let Some(sid) = existing_sid {
            rt_submit.spawn_blocking(move || {
                let _ = store_bg.append_event(EpisodicEventRecord {
                    session_id: sid,
                    seq: 0,
                    timestamp_ms: now_ms(),
                    kind: EpisodicEventKind::UserMessage {
                        text: trimmed,
                        attachments: vec![],
                    },
                    token_estimate: 16,
                    git_ref: None,
                    artifact_path: None,
                });
            });
        } else if let Ok(rec) = SessionService::create_session(
            &store_bg,
            None,
            &title_bg,
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite,
            "openai",
            "gpt-5.4",
        ) {
            *sid_cell.borrow_mut() = Some(rec.session_id);
            let sid = rec.session_id;
            rt_submit.spawn_blocking(move || {
                let _ = store_bg.append_event(EpisodicEventRecord {
                    session_id: sid,
                    seq: 0,
                    timestamp_ms: now_ms(),
                    kind: EpisodicEventKind::UserMessage {
                        text: trimmed,
                        attachments: vec![],
                    },
                    token_estimate: 16,
                    git_ref: None,
                    artifact_path: None,
                });
            });
        }
    });

    let submit_home = persist_user_prompt.clone();
    main_window.on_submit_home_prompt(move |prompt| {
        let trimmed = prompt.trim();
        if !trimmed.is_empty() {
            submit_home(trimmed.to_string());
        }
    });

    main_window.on_submit_workbench_prompt(move |prompt| {
        let trimmed = prompt.trim();
        if !trimmed.is_empty() {
            persist_user_prompt(trimmed.to_string());
        }
    });

    let weak_new = main_window.as_weak();
    let tl_new = timeline_model;
    let sid_new = active_session_id;
    main_window.on_new_session(move || {
        tl_new.set_vec(Vec::new());
        *sid_new.borrow_mut() = None;
        if let Some(ui) = weak_new.upgrade() {
            ui.set_wb_session_title(SharedString::from("New Session"));
            ui.set_wb_has_approval(false);
        }
    });

    let weak_appr = main_window.as_weak();
    main_window.on_approval_decided(move |_id, _approved| {
        if let Some(ui) = weak_appr.upgrade() {
            ui.set_wb_has_approval(false);
        }
    });
}

/// Launches the async boot sequence against `splash` and transitions directly into `AppWindow`
/// on the Slint UI thread inside the active single event loop (zero window flash).
fn start_boot_handoff(
    runtime: tokio::runtime::Handle,
    splash: &SplashWindow,
    assets_root: PathBuf,
) {
    splash.set_ui_state(SharedString::from("loading"));
    splash.set_step_index(1);
    splash.set_progress_ratio(0.12);
    splash.set_status_label(SharedString::from("Initializing AXION..."));
    splash.set_content_opacity(1.0);

    let splash_weak = splash.as_weak();
    let rt_handoff = runtime.clone();

    spawn_splash_boot(&runtime, splash, default_db_path(), move |outcome| {
        let rt_ui = rt_handoff.clone();
        let assets_ui = assets_root.clone();
        let splash_for_ui = splash_weak.clone();

        let _ = slint::invoke_from_event_loop(move || {
            if let Some(sw) = splash_for_ui.upgrade() {
                sw.set_content_opacity(0.0);
            }

            match AppWindow::new() {
                Ok(main_window) => {
                    if let Err(err) =
                        hydrate_brand_media(&main_window.global::<BrandMedia>(), &assets_ui)
                    {
                        tracing::warn!(%err, "failed to hydrate main window brand media");
                    }
                    hydrate_shell_from_store(&main_window, &outcome);
                    wire_ui_callbacks(&main_window, rt_ui, outcome.store);
                    let route_str = match outcome.next_route {
                        AppRoute::Onboarding => "onboarding",
                        AppRoute::Home | AppRoute::Splash => "home",
                        AppRoute::Workbench => "workbench",
                        AppRoute::MissionControl => "mission_control",
                        AppRoute::Settings => "settings",
                    };
                    main_window.set_active_route(SharedString::from(route_str));
                    if let Err(err) = main_window.show() {
                        tracing::error!(%err, "failed to show main AXION window");
                        return;
                    }
                    MAIN_WINDOW_SLOT.with(|slot| {
                        *slot.borrow_mut() = Some(main_window);
                    });

                    // Hide splash slightly after AppWindow maps so the fade-out finishes seamlessly.
                    let splash_hide = splash_for_ui.clone();
                    Timer::single_shot(Duration::from_millis(180), move || {
                        if let Some(sw) = splash_hide.upgrade() {
                            let _ = sw.hide();
                        }
                    });
                }
                Err(err) => {
                    tracing::error!(%err, "failed to construct main AXION window");
                    if let Some(sw) = splash_for_ui.upgrade() {
                        sw.set_content_opacity(1.0);
                        sw.set_ui_state(SharedString::from("error"));
                        sw.set_error_code(SharedString::from("AXION_ERR_UI_INIT"));
                        sw.set_error_message(SharedString::from(err.to_string()));
                        sw.set_error_remediation(SharedString::from(
                            "Verify display server / GPU driver availability and click Retry.",
                        ));
                    }
                }
            }
        });
    });
}

thread_local! {
    /// Holds the live `AppWindow` on the Slint UI thread after splash handoff completes.
    static MAIN_WINDOW_SLOT: RefCell<Option<AppWindow>> = const { RefCell::new(None) };
}

fn open_axion_data_dir() {
    let dir = default_db_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&dir).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let assets_root = resolve_assets_root();
    let db_path = default_db_path();
    let startup_prefs = runtime
        .block_on(async {
            let path = db_path.clone();
            tokio::task::spawn_blocking(move || peek_startup_preferences(&path)).await
        })
        .unwrap_or_default();

    let splash = SplashWindow::new()?;
    if let Err(err) = hydrate_brand_media(&splash.global::<BrandMedia>(), &assets_root) {
        tracing::warn!(%err, "failed to hydrate splash brand media");
    }
    // Apply the user's persisted Appearance (all 9 themes + System Sync) & Language before Frame 1.
    apply_theme_mode(&splash.global::<Theme>(), startup_prefs.theme_mode);
    if let Err(err) = apply_ui_language(&startup_prefs.ui_language) {
        tracing::warn!(
            ?err,
            lang = %startup_prefs.ui_language,
            "failed to apply persisted splash UI language"
        );
    }

    // Wire error-recovery & dismissal controls directly on SplashWindow.
    let splash_close = splash.as_weak();
    splash.on_close_splash(move || {
        if let Some(sw) = splash_close.upgrade() {
            let _ = sw.hide();
        }
    });

    splash.on_open_logs(open_axion_data_dir);

    let splash_retry = splash.as_weak();
    let rt_retry = runtime.handle().clone();
    let assets_retry = assets_root.clone();
    splash.on_retry_boot(move || {
        if let Some(sw) = splash_retry.upgrade() {
            start_boot_handoff(rt_retry.clone(), &sw, assets_retry.clone());
        }
    });

    let splash_restore = splash.as_weak();
    let rt_restore = runtime.handle().clone();
    let assets_restore = assets_root.clone();
    splash.on_restore_savepoint(move || {
        if let Some(sw) = splash_restore.upgrade() {
            sw.set_ui_state(SharedString::from("loading"));
            sw.set_step_index(1);
            sw.set_progress_ratio(0.10);
            sw.set_status_label(SharedString::from(
                "Restoring savepoint / quarantining incompatible database...",
            ));
        }

        let db_path = default_db_path();
        let sw_weak = splash_restore.clone();
        let rt_for_ui = rt_restore.clone();
        let assets_for_ui = assets_restore.clone();
        rt_restore.spawn_blocking(move || {
            let outcome = recover_or_quarantine_db(&db_path);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(sw) = sw_weak.upgrade() else {
                    return;
                };
                match outcome {
                    Ok(action) => {
                        match &action {
                            DbRecoveryAction::RestoredBackup {
                                quarantined_path,
                                restored_from,
                            } => tracing::warn!(
                                quarantined = %quarantined_path.display(),
                                restored_from = %restored_from.display(),
                                "restored redb from verified backup"
                            ),
                            DbRecoveryAction::QuarantinedLegacyOrCorrupt { quarantined_path } => {
                                tracing::warn!(
                                    quarantined = %quarantined_path.display(),
                                    "quarantined incompatible or corrupt redb; starting fresh store"
                                );
                            }
                            DbRecoveryAction::AlreadyClean => {
                                tracing::info!("database path already clean; retrying boot");
                            }
                        }
                        start_boot_handoff(rt_for_ui, &sw, assets_for_ui);
                    }
                    Err(err) => {
                        tracing::error!(%err, "failed to recover or quarantine database");
                        sw.set_ui_state(SharedString::from("error"));
                        sw.set_error_code(SharedString::from("AXION_ERR_STORAGE_RECOVER"));
                        sw.set_error_message(SharedString::from(err.to_string()));
                        sw.set_error_remediation(SharedString::from(
                            "Click Open Logs to inspect ~/.axion/ or check file permissions.",
                        ));
                    }
                }
            });
        });
    });

    // Show SplashWindow BEFORE spawning boot so the OS compositor paints Frame 1 immediately.
    splash.show()?;

    let splash_start = splash.as_weak();
    let rt_start = runtime.handle().clone();
    let assets_start = assets_root;
    Timer::single_shot(Duration::from_millis(60), move || {
        if let Some(sw) = splash_start.upgrade() {
            start_boot_handoff(rt_start, &sw, assets_start);
        }
    });

    slint::run_event_loop()?;

    // Release AppWindow cleanly before Tokio runtime shuts down.
    MAIN_WINDOW_SLOT.with(|slot| {
        *slot.borrow_mut() = None;
    });

    Ok(())
}
