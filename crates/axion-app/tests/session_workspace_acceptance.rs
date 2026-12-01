//! Feature 009 (`009-session-workspace-ui`) & M1 Exit acceptance test suite
//! (`AC-009-02`, `AC-009-03`, `AC-009-04`, `AC-009-05`, `NFR-009-02`..`04`, M1 3-provider exit).

use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::{AppWindow, BrandMedia, TimelineEntryModel};
use axion_core::composer::{
    MentionKind, attachment_from_path, parse_composer_input, suggest_context_mentions,
    suggest_slash_commands,
};
use axion_providers::WireProtocol;
use axion_providers::capabilities::resolve_model_capabilities;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{CanonicalStreamEvent, ProviderEndpoint, ToolSpec};
use axion_providers::keychain::{MemorySecretStore, SecretStore};
use axion_services::chat::ChatSessionController;
use axion_services::ipc::SessionService;
use axion_storage::AxionStore;
use axion_storage::schema::{ExecutionMode, PermissionTier, ReasoningEffort, SessionUiStateRecord};
use serde_json::json;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

thread_local! {
    static PLATFORM_SET: Cell<bool> = const { Cell::new(false) };
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
    static NEXT_REUSED_BUFFER: Cell<bool> = const { Cell::new(false) };
}

struct WorkspaceTestPlatform;

impl Platform for WorkspaceTestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let mode = if NEXT_REUSED_BUFFER.with(Cell::get) {
            RepaintBufferType::ReusedBuffer
        } else {
            RepaintBufferType::NewBuffer
        };
        let win = MinimalSoftwareWindow::new(mode);
        win.set_size(PhysicalSize::new(1280, 820));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_platform() {
    PLATFORM_SET.with(|flag| {
        if !flag.get() {
            let _ = slint::platform::set_platform(Box::new(WorkspaceTestPlatform));
            flag.set(true);
        }
    });
}

fn render_frame(win: &Rc<MinimalSoftwareWindow>, w: u32, h: u32) -> Vec<Rgb8Pixel> {
    win.set_size(PhysicalSize::new(w, h));
    win.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); (w * h) as usize];
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, w as usize);
    });
    pixels
}

fn sse_response(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

#[test]
fn tst_009_02_composer_mentions_commands_attachments_voice_and_capability_chips()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();

    // 1. Pure `@` context mentions & `/` slash commands parsing (`AC-009-02`).
    let parsed =
        parse_composer_input("/model gpt-5.4 inspect @Cargo.toml @symbol:AiGateway @workspace");
    let cmd = parsed
        .slash_command
        .ok_or("expected /model slash command")?;
    assert_eq!(cmd.name, "/model");
    assert_eq!(parsed.mentions.len(), 3);
    assert_eq!(parsed.mentions[0].kind, MentionKind::File);
    assert_eq!(parsed.mentions[0].target, "Cargo.toml");
    assert_eq!(parsed.mentions[1].kind, MentionKind::Symbol);
    assert_eq!(parsed.mentions[1].target, "AiGateway");
    assert_eq!(parsed.mentions[2].kind, MentionKind::Workspace);

    let cmd_suggestions = suggest_slash_commands("/co");
    assert!(cmd_suggestions.iter().any(|s| s.starts_with("/compact")));
    let ctx_suggestions = suggest_context_mentions(
        "explain @work",
        &[
            "ui/WorkbenchView.slint".to_string(),
            "Cargo.toml".to_string(),
        ],
    );
    assert!(ctx_suggestions.contains(&"@workspace".to_string()));
    assert!(ctx_suggestions.contains(&"@ui/WorkbenchView.slint".to_string()));

    // 2. Attachments & drag-drop inference.
    let att = attachment_from_path("/home/dev/specs/diagram.png");
    assert_eq!(att.display_name, "diagram.png");
    assert_eq!(att.mime_type, "image/png");

    // 3. Live Slint composer bindings (3 chips, capability badges, AC-004-10 warning, voice fallback, < 100ms input latency).
    NEXT_REUSED_BUFFER.with(|b| b.set(true));
    let app = AppWindow::new()?;
    NEXT_REUSED_BUFFER.with(|b| b.set(false));
    let win = LAST_WIN
        .with(|s| s.borrow().clone())
        .ok_or("missing window")?;
    hydrate_brand_media(&app.global::<BrandMedia>(), &resolve_assets_root())?;
    app.set_active_route(SharedString::from("workbench"));

    let caps = resolve_model_capabilities("gpt-5.4", None);
    let chip = caps.chip_view(
        WireProtocol::OpenAiChatCompletions,
        ReasoningEffort::High,
        true,
    );
    let badge_rc = ModelRc::new(VecModel::from(
        chip.badges
            .iter()
            .map(|b| SharedString::from(b.as_str()))
            .collect::<Vec<_>>(),
    ));
    app.set_wb_model_label(SharedString::from("gpt-5.4 · High"));
    app.set_wb_model_badges(badge_rc);
    app.set_wb_model_warning(SharedString::from(
        chip.tool_effort_unavailable_reason.unwrap_or_default(),
    ));
    app.set_wb_attachments(ModelRc::new(VecModel::from(vec![SharedString::from(
        att.display_name.as_str(),
    )])));
    app.set_wb_suggestion_kind(SharedString::from("command"));
    app.set_wb_suggestions(ModelRc::new(VecModel::from(
        cmd_suggestions
            .iter()
            .map(|s| SharedString::from(s.as_str()))
            .collect::<Vec<_>>(),
    )));

    // Verify voice unavailable fallback reason is visible & non-empty (`REQ-009-02` §8).
    assert!(!app.get_wb_voice_available());
    assert!(app.get_wb_voice_status().contains("Alt+V"));
    assert!(!app.get_wb_model_warning().is_empty());

    // Warm up one initial paint (font/layout cache) before measuring steady-state keystroke input
    // + incremental dirty-rect repaint latency (`NFR-009-02`: < 100 ms).
    const W: u32 = 920;
    const H: u32 = 560;
    win.set_size(PhysicalSize::new(W, H));
    win.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); (W * H) as usize];
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, W as usize);
    });

    let t0 = Instant::now();
    app.set_wb_prompt_text(SharedString::from("Review @Cargo.toml with /compact"));
    let redrawn = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, W as usize);
    });
    let input_ms = t0.elapsed().as_millis();
    println!(
        "NFR-009-02 composer input+paint latency: {input_ms} ms (redrawn={redrawn}, budget < 100 ms)"
    );
    assert!(
        redrawn,
        "expected composer text change to trigger a dirty-rect repaint"
    );
    assert!(pixels.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));
    assert!(
        input_ms < 100,
        "NFR-009-02 composer latency {input_ms}ms >= 100ms"
    );
    Ok(())
}

#[test]
fn tst_009_03_right_dock_seven_tabs_resize_empty_states_and_per_session_persistence()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("dock.redb"))?;

    let s1 = SessionService::create_session(
        &store,
        None,
        "Session Alpha",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "openai",
        "gpt-5.4",
    )?;
    let s2 = SessionService::create_session(
        &store,
        None,
        "Session Beta",
        ExecutionMode::Standard,
        PermissionTier::WorkspaceWrite,
        "anthropic",
        "claude-sonnet-4-5",
    )?;

    let app = AppWindow::new()?;
    let win = LAST_WIN
        .with(|s| s.borrow().clone())
        .ok_or("missing window")?;
    hydrate_brand_media(&app.global::<BrandMedia>(), &resolve_assets_root())?;
    app.set_active_route(SharedString::from("workbench"));
    app.set_right_pane_open(true);

    // Every one of the 7 canonical dock tabs renders cleanly across resized widths (`AC-009-03`).
    assert_eq!(SessionUiStateRecord::DOCK_TABS.len(), 7);
    for (idx, tab) in SessionUiStateRecord::DOCK_TABS.iter().enumerate() {
        let width_px = 320u32 + (idx as u32) * 50;
        app.set_wb_dock_tab(SharedString::from(*tab));
        app.set_wb_dock_width(width_px as f32);
        let px = render_frame(&win, 1280, 820);
        assert!(
            px.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0),
            "dock tab '{tab}' failed to render"
        );
    }

    // Persist distinct dock states per session (clamping out-of-range sizes cleanly).
    let saved_1 = ChatSessionController::save_ui_state(
        &store,
        s1.session_id,
        "terminal",
        520,
        true,
        true,
        0,
    )?;
    let saved_2 = ChatSessionController::save_ui_state(
        &store,
        s2.session_id,
        "emulator",
        9999,
        true,
        false,
        -400,
    )?;
    assert_eq!(saved_1.active_dock_tab, "terminal");
    assert_eq!(saved_1.dock_width_px, 520);
    assert_eq!(saved_2.active_dock_tab, "emulator");
    assert_eq!(
        saved_2.dock_width_px,
        SessionUiStateRecord::MAX_DOCK_WIDTH_PX
    );

    let loaded_1 = store
        .get_session_ui_state(s1.session_id)?
        .ok_or("missing s1 state")?;
    let loaded_2 = store
        .get_session_ui_state(s2.session_id)?
        .ok_or("missing s2 state")?;
    assert_eq!(loaded_1.active_dock_tab, "terminal");
    assert_eq!(loaded_1.dock_width_px, 520);
    assert_eq!(loaded_2.active_dock_tab, "emulator");
    assert_eq!(loaded_2.dock_width_px, 720);
    Ok(())
}

#[test]
fn tst_009_04_rapid_10k_scroll_and_streaming_preserves_scroll_anchor()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();
    let app = AppWindow::new()?;
    let win = LAST_WIN
        .with(|s| s.borrow().clone())
        .ok_or("missing window")?;
    hydrate_brand_media(&app.global::<BrandMedia>(), &resolve_assets_root())?;
    app.set_active_route(SharedString::from("workbench"));

    let kinds = [
        "text",
        "reasoning",
        "tool_call",
        "diff",
        "approval",
        "artifact",
        "error",
    ];
    let rows: Vec<TimelineEntryModel> = (0..10_000)
        .map(|i| TimelineEntryModel {
            entry_id: SharedString::from(format!("r-{i:05}")),
            entry_kind: SharedString::from(kinds[i % kinds.len()]),
            author_role: SharedString::from(if i % 7 == 0 { "user" } else { "implementer" }),
            title: SharedString::from(format!("Entry #{i}")),
            body: SharedString::from(format!("Virtualized event body #{i}")),
            status: SharedString::from(if i % 7 == 6 { "error" } else { "done" }),
            savepoint_id: SharedString::from(""),
            expanded: false,
        })
        .collect();
    let model = Rc::new(VecModel::from(rows));
    app.set_wb_timeline(ModelRc::from(model.clone()));
    let _ = render_frame(&win, 1280, 820);

    // Rapid scroll across 10k rows; verify zero blank/flickered frames.
    for step in [0.0f32, -120_000.0, -480_000.0, -840_000.0, -15_000.0] {
        app.set_wb_viewport_y(step);
        let px = render_frame(&win, 1280, 820);
        assert!(px.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));
    }

    // NFR-009-04: Scrolled-up user does NOT lose scroll position while streaming tokens arrive.
    app.set_wb_scroll_pinned(false);
    let anchor_y = app.get_wb_viewport_y();
    app.set_wb_streaming(true);
    let mut buf = String::new();
    for chunk in 0..10 {
        buf.push_str(&format!("token_{chunk} "));
        app.set_wb_streaming_buffer(SharedString::from(buf.as_str()));
        let _ = render_frame(&win, 1280, 820);
    }
    let after_y = app.get_wb_viewport_y();
    assert!(
        (after_y - anchor_y).abs() < 1.0,
        "NFR-009-04 violated: scroll jumped from {anchor_y} to {after_y} while user was scrolled up"
    );
    Ok(())
}

#[test]
fn tst_009_05_session_restart_restores_dock_tab_size_and_transcript()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();
    let dir = tempdir()?;
    let db_path = dir.path().join("restart.redb");

    let session_id = {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let session = SessionService::create_session(
            &store,
            None,
            "Restart Durability Session",
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite,
            "anthropic",
            "claude-sonnet-4-5",
        )?;
        ChatSessionController::save_ui_state(
            &store,
            session.session_id,
            "artifacts",
            540,
            true,
            true,
            0,
        )?;
        session.session_id
        // `store` dropped here -> simulates complete process exit.
    };

    // Reopen fresh store + fresh AppWindow after restart (`AC-009-05`).
    let reopened = AxionStore::open_and_migrate(&db_path)?;
    let restored = ChatSessionController::restore_session(&reopened, session_id)?;
    assert_eq!(restored.session.title, "Restart Durability Session");
    assert_eq!(restored.ui_state.active_dock_tab, "artifacts");
    assert_eq!(restored.ui_state.dock_width_px, 540);
    assert!(restored.ui_state.dock_open);

    let app = AppWindow::new()?;
    app.set_active_route(SharedString::from("workbench"));
    app.set_wb_session_title(SharedString::from(restored.session.title.as_str()));
    app.set_wb_dock_tab(SharedString::from(
        restored.ui_state.active_dock_tab.as_str(),
    ));
    app.set_wb_dock_width(restored.ui_state.dock_width_px as f32);
    assert_eq!(app.get_wb_dock_tab().as_str(), "artifacts");
    assert!((app.get_wb_dock_width() - 540.0).abs() < 0.5);
    Ok(())
}

#[tokio::test]
async fn tst_m1_exit_three_provider_chat_and_restart_persistence()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();

    // Local loopback mock server speaking OpenAI Responses, Anthropic Messages, AND Gemini Native.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let base_url = format!("http://{addr}");
    let server = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let raw = String::from_utf8_lossy(&buf[..n]);
                let line = raw.lines().next().unwrap_or("");
                let resp = if line.contains("/responses") {
                    sse_response(concat!(
                        "event: response.created\n",
                        "data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_m1_1\"}}\n\n",
                        "event: response.reasoning_summary_text.delta\n",
                        "data: {\"type\":\"response.reasoning_summary_text.delta\",\"delta\":\"Analyzing workspace layout...\"}\n\n",
                        "event: response.output_text.delta\n",
                        "data: {\"type\":\"response.output_text.delta\",\"delta\":\"OpenAI Responses turn complete: workspace graph verified.\"}\n\n",
                        "event: response.completed\n",
                        "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp_m1_1\",\"status\":\"completed\",\"usage\":{\"input_tokens\":140,\"output_tokens\":42}}}\n\n"
                    ))
                } else if line.contains("/v1/messages") {
                    sse_response(concat!(
                        "event: message_start\n",
                        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_m1_2\",\"usage\":{\"input_tokens\":210,\"cache_read_input_tokens\":100}}}\n\n",
                        "event: content_block_start\n",
                        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\"}}\n\n",
                        "event: content_block_delta\n",
                        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Reviewing OpenAI context seamlessly...\"}}\n\n",
                        "event: content_block_stop\n",
                        "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
                        "event: content_block_start\n",
                        "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
                        "event: content_block_delta\n",
                        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Anthropic Messages turn complete: mid-session handoff kept full history.\"}}\n\n",
                        "event: content_block_stop\n",
                        "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
                        "event: message_delta\n",
                        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":58}}\n\n",
                        "event: message_stop\n",
                        "data: {\"type\":\"message_stop\"}\n\n"
                    ))
                } else if line.contains(":streamGenerateContent") {
                    sse_response(
                        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Checking prior two turns...\",\"thought\":true,\"thoughtSignature\":\"gsig_m1\"},{\"text\":\"Gemini Native turn complete: 3-provider session persisted to redb.\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":290,\"candidatesTokenCount\":51,\"thoughtsTokenCount\":14}}\n\n",
                    )
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found".to_string()
                };
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });

    let dir = tempdir()?;
    let db_path = dir.path().join("m1-three-provider.redb");

    let secrets = Arc::new(MemorySecretStore::default());
    secrets.set_secret("axion:m1:key", "m1-dummy-key")?;
    let gateway = AiGateway::new(secrets)?;

    let ep_openai = ProviderEndpoint {
        provider_id: "openai".to_string(),
        display_name: "OpenAI".to_string(),
        base_url: format!("{base_url}/v1"),
        protocol: WireProtocol::OpenAiResponses,
        secret_ref: Some("axion:m1:key".to_string()),
        custom_headers: BTreeMap::new(),
    };
    let ep_anthropic = ProviderEndpoint {
        provider_id: "anthropic".to_string(),
        display_name: "Anthropic".to_string(),
        base_url: base_url.clone(),
        protocol: WireProtocol::AnthropicMessages,
        secret_ref: Some("axion:m1:key".to_string()),
        custom_headers: BTreeMap::new(),
    };
    let ep_gemini = ProviderEndpoint {
        provider_id: "google".to_string(),
        display_name: "Google Gemini".to_string(),
        base_url: base_url.clone(),
        protocol: WireProtocol::GoogleGeminiNative,
        secret_ref: Some("axion:m1:key".to_string()),
        custom_headers: BTreeMap::new(),
    };

    let session_id = {
        let store = AxionStore::open_and_migrate(&db_path)?;
        let session = SessionService::create_session(
            &store,
            None,
            "M1 Three-Provider Chat Demo",
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite,
            "openai",
            "gpt-5.4",
        )?;

        let mut streamed_deltas = 0usize;
        let t1 = ChatSessionController::send_turn_with_gateway(
            &store,
            &gateway,
            session.session_id,
            &ep_openai,
            "gpt-5.4",
            "Turn 1 via OpenAI Responses: audit workspace",
            vec![],
            vec![ToolSpec {
                name: "read_file".to_string(),
                description: "Read file".to_string(),
                input_schema: json!({"type": "object"}),
            }],
            ReasoningEffort::High,
            |ev| {
                if matches!(ev, CanonicalStreamEvent::TextDelta(_)) {
                    streamed_deltas += 1;
                }
            },
        )
        .await?;
        assert!(t1.assistant_text.contains("OpenAI Responses turn complete"));

        let t2 = ChatSessionController::send_turn_with_gateway(
            &store,
            &gateway,
            session.session_id,
            &ep_anthropic,
            "claude-sonnet-4-5",
            "Turn 2 via Anthropic Messages: summarize Turn 1",
            vec![],
            vec![],
            ReasoningEffort::Medium,
            |ev| {
                if matches!(ev, CanonicalStreamEvent::TextDelta(_)) {
                    streamed_deltas += 1;
                }
            },
        )
        .await?;
        assert!(
            t2.assistant_text
                .contains("Anthropic Messages turn complete")
        );

        let t3 = ChatSessionController::send_turn_with_gateway(
            &store,
            &gateway,
            session.session_id,
            &ep_gemini,
            "gemini-2.5-pro",
            "Turn 3 via Gemini Native: confirm 3-provider continuity",
            vec![],
            vec![],
            ReasoningEffort::Low,
            |ev| {
                if matches!(ev, CanonicalStreamEvent::TextDelta(_)) {
                    streamed_deltas += 1;
                }
            },
        )
        .await?;
        assert!(t3.assistant_text.contains("Gemini Native turn complete"));
        assert!(streamed_deltas >= 3);

        ChatSessionController::save_ui_state(
            &store,
            session.session_id,
            "changes",
            480,
            true,
            true,
            0,
        )?;
        session.session_id
        // Drop store -> simulate complete restart.
    };

    // Reopen fresh store after restart and hydrate a fresh AppWindow.
    let reopened = AxionStore::open_and_migrate(&db_path)?;
    let restored = ChatSessionController::restore_session(&reopened, session_id)?;
    assert_eq!(restored.events.len(), 6); // 3 user + 3 assistant across 3 providers
    assert_eq!(restored.session.active_provider_id, "google");
    assert_eq!(restored.session.active_model_id, "gemini-2.5-pro");
    assert_eq!(restored.ui_state.active_dock_tab, "changes");
    assert_eq!(restored.ui_state.dock_width_px, 480);
    assert_eq!(restored.total_input_tokens, 140 + 210 + 290);
    assert_eq!(restored.total_output_tokens, 42 + 58 + 51);
    // 3 user + 3 collapsed reasoning + 3 assistant text = 9 projected timeline rows!
    assert_eq!(restored.timeline_rows.len(), 9);

    let app = AppWindow::new()?;
    let win = LAST_WIN
        .with(|s| s.borrow().clone())
        .ok_or("missing window")?;
    hydrate_brand_media(&app.global::<BrandMedia>(), &resolve_assets_root())?;
    app.set_active_route(SharedString::from("workbench"));
    app.set_wb_session_title(SharedString::from(restored.session.title.as_str()));
    app.set_wb_usage_meter(SharedString::from(format!(
        "{} in · {} out",
        restored.total_input_tokens, restored.total_output_tokens
    )));
    app.set_wb_dock_tab(SharedString::from(
        restored.ui_state.active_dock_tab.as_str(),
    ));
    app.set_wb_dock_width(restored.ui_state.dock_width_px as f32);
    app.set_wb_model_label(SharedString::from("gemini-2.5-pro · Low"));

    let ui_rows: Vec<TimelineEntryModel> = restored
        .timeline_rows
        .into_iter()
        .map(|r| TimelineEntryModel {
            entry_id: SharedString::from(r.entry_id),
            entry_kind: SharedString::from(r.entry_kind),
            author_role: SharedString::from(r.author_role),
            title: SharedString::from(r.title),
            body: SharedString::from(r.body),
            status: SharedString::from(r.status),
            savepoint_id: SharedString::from(r.savepoint_id),
            expanded: r.expanded,
        })
        .collect();
    app.set_wb_timeline(ModelRc::new(VecModel::from(ui_rows)));

    let pixels = render_frame(&win, 1280, 820);
    assert!(pixels.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));

    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        let out_path = PathBuf::from(manifest)
            .join("../..")
            .join(".specs/quality/evidence/m1/m1-three-provider-workbench.png");
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut raw = Vec::with_capacity(1280 * 820 * 3);
        for p in &pixels {
            raw.push(p.r);
            raw.push(p.g);
            raw.push(p.b);
        }
        if let Some(img) = image::RgbImage::from_raw(1280, 820, raw) {
            img.save(&out_path)?;
        }
    }

    server.abort();
    Ok(())
}
