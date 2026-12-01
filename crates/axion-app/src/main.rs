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
    BootOutcome, default_db_path, peek_startup_preferences, spawn_splash_boot,
};
use axion_app::{
    AppWindow, BrandMedia, SessionTabModel, SplashWindow, Theme, TimelineEntryModel,
    WorkspaceTreeItemModel,
};
use axion_core::AppRoute;
use axion_services::onboarding::OnboardingService;
use axion_storage::AxionStore;
use axion_storage::schema::ApprovalStatus;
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
    let rt_theme = runtime;
    let store_theme = store;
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

    let weak_submit = main_window.as_weak();
    let tl_submit = timeline_model.clone();
    main_window.on_submit_home_prompt(move |prompt| {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return;
        }
        let title_preview: String = trimmed.chars().take(40).collect();
        tl_submit.push(TimelineEntryModel {
            entry_id: SharedString::from(format!("user-{}", tl_submit.row_count() + 1)),
            author_role: SharedString::from("user"),
            title: SharedString::from("Operator"),
            body: SharedString::from(trimmed),
            status: SharedString::from("done"),
            savepoint_id: SharedString::from(""),
        });
        if let Some(ui) = weak_submit.upgrade() {
            ui.set_wb_session_title(SharedString::from(title_preview));
            ui.set_home_prompt_text(SharedString::from(""));
        }
    });

    let weak_new = main_window.as_weak();
    let tl_new = timeline_model;
    main_window.on_new_session(move || {
        tl_new.set_vec(Vec::new());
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
            start_boot_handoff(rt_restore.clone(), &sw, assets_restore.clone());
        }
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
