//! Feature 023 End-to-End Network-Pull & Workbench Degradation UI Acceptance Test
//! (`AC-023-05`, `TST-023-05`, `NFR-023-01`..`03`, `ADR-0025`).
//!
//! Demonstrates the exact M4 exit criterion end-to-end:
//! 1. Remote provider drops TCP connection mid-turn (simulated network pull).
//! 2. AXION preserves and durably queues the interrupted turn in `redb` (`TurnQueue`).
//! 3. AXION probes local Ollama (`loopback`), surfaces the visible Degradation & Continuity
//!    Banner on `AppWindow` (`WorkbenchView.slint`), and renders a real headless screenshot
//!    (`.specs/quality/evidence/m4/m4-degradation-continuity-workbench.png`).
//! 4. Local Ollama continues the turn visibly (`[Degraded · Local model: qwen2.5-coder:7b]`).
//! 5. Remote connectivity returns -> `retry_queued_turns_on_reconnect` completes the queued
//!    turn automatically and notifies the user with zero dropped turns!

#![allow(clippy::expect_used)]

use axion_app::{AppWindow, TimelineEntryModel};
use axion_providers::WireProtocol;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, ContentPart, MessageRole, ProviderEndpoint,
};
use axion_providers::keychain::{MemorySecretStore, SecretStore as _};
use axion_services::degradation::{
    ConnectivityState, DegradationBannerState, HostHardwareInfo, LocalContinuationOffer,
    QueuedTurnStatus, RetryBackoffPolicy, TurnQueue, execute_local_continuation,
    probe_local_ollama, retry_queued_turns_on_reconnect,
};
use axion_storage::schema::{EpisodicEventKind, EpisodicEventRecord, IdBytes, ReasoningEffort};
use axion_storage::{AxionStore, now_ms};
use image::{ImageBuffer, Rgb};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Once};
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

static INIT_PLATFORM: Once = Once::new();

thread_local! {
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct M4DegradationPlatform;

impl Platform for M4DegradationPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1280, 820));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(M4DegradationPlatform));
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

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

#[test]
fn tst_023_05_network_pull_mid_turn_queues_continues_locally_and_completes_on_reconnect() {
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let dir = tempfile::tempdir().expect("tempdir");
    let store = AxionStore::open_and_migrate(dir.path().join("axion.redb")).expect("store");
    let session_id: IdBytes = [27u8; 16];
    let user_prompt = "Explain why the sandbox blocks outbound curl and suggest a safe test";

    store
        .append_event(EpisodicEventRecord {
            session_id,
            seq: 1,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: user_prompt.into(),
                attachments: vec![],
            },
            token_estimate: 14,
            git_ref: None,
            artifact_path: None,
        })
        .expect("append user msg");

    let mem = Arc::new(MemorySecretStore::default());
    mem.set_secret("axion:openai:m4", "sk-m4-synthetic-token-123456")
        .expect("seed");
    let gw = AiGateway::new(mem).expect("gateway");

    // Step 1: Simulate physical network pull mid-turn (TCP drops abruptly right after accepting).
    let (dropped_err, local_reply, banner, local_model_name, queue_id) = rt.block_on(async {
        let drop_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind drop");
        let drop_port = drop_listener.local_addr().expect("addr").port();
        let drop_server = tokio::spawn(async move {
            if let Ok((mut sock, _)) = drop_listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                // Abruptly close socket mid-turn without sending HTTP response (network pull!).
                drop(sock);
            }
        });

        let remote_ep = ProviderEndpoint {
            provider_id: "openai".into(),
            display_name: "OpenAI".into(),
            base_url: format!("http://127.0.0.1:{drop_port}/v1"),
            protocol: WireProtocol::OpenAiChatCompletions,
            secret_ref: Some("axion:openai:m4".into()),
            custom_headers: BTreeMap::new(),
        };
        let req = CanonicalRequest {
            provider_id: "openai".into(),
            model_id: "gpt-4o".into(),
            system_prompt: None,
            system_cache_control: false,
            previous_response_id: None,
            messages: vec![CanonicalMessage {
                role: MessageRole::User,
                parts: vec![ContentPart::Text {
                    text: user_prompt.into(),
                }],
                cache_breakpoint: false,
            }],
            tools: vec![],
            reasoning_effort: ReasoningEffort::Off,
            reasoning_budget_tokens: None,
            max_output_tokens: Some(128),
            temperature: None,
            stream: true,
            background: false,
        };
        let (tx, _rx) = mpsc::channel(16);
        let err = gw
            .stream_request(&remote_ep, &req, tx)
            .await
            .expect_err("network pull must fail remote stream");
        let _ = drop_server.await;

        // Step 2: Queue interrupted turn durably in redb.
        let queue = TurnQueue::new(&store, RetryBackoffPolicy::default());
        let (q_turn, inserted) = queue
            .enqueue(
                session_id,
                "m4-network-pull-turn",
                "openai",
                "gpt-4o",
                user_prompt,
                &err.to_string(),
            )
            .expect("enqueue");
        assert!(inserted);

        // Step 3: Local Ollama loopback server handles `/api/tags` + `/v1/chat/completions`.
        let ollama_listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ollama");
        let ollama_port = ollama_listener.local_addr().expect("addr").port();
        let ollama_url = format!("http://127.0.0.1:{ollama_port}");
        let ollama_server = tokio::spawn(async move {
            for _ in 0..2 {
                if let Ok((mut sock, _)) = ollama_listener.accept().await {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req_head = String::from_utf8_lossy(&buf[..n]);
                    let resp = if req_head.contains("/api/tags") {
                        let body = r#"{"models":[{"name":"qwen2.5-coder:7b"}]}"#;
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    } else {
                        let sse = concat!(
                            "data: {\"id\":\"local-1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Offline local continuation: sandbox blocks outbound curl via empty egress allowlist + Linux netns.\"}}]}\n\n",
                            "data: {\"id\":\"local-1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
                            "data: [DONE]\n\n"
                        );
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}",
                            sse.len()
                        )
                    };
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.shutdown().await;
                }
            }
        });

        let hw = HostHardwareInfo {
            cpu_cores: 8,
            available_ram_mib: 12_288,
        };
        let offer = probe_local_ollama(&ollama_url, hw, Duration::from_secs(2)).await;
        let model_name = match &offer {
            LocalContinuationOffer::Available {
                recommended_model, ..
            } => recommended_model.clone(),
            other => panic!("expected local Ollama offer, got {other:?}"),
        };

        // Step 4: Execute local continuation visibly while keeping remote turn queued!
        let (updated_turn, reply) =
            execute_local_continuation(&store, &queue, &q_turn.queue_id, &ollama_url, &model_name)
                .await
                .expect("local continuation");
        let _ = ollama_server.await;
        assert_eq!(updated_turn.status, QueuedTurnStatus::ContinuedLocally);
        assert!(reply.contains("[Degraded · Local model: qwen2.5-coder:7b]"));

        let banner = DegradationBannerState::build(
            ConnectivityState::Offline,
            "Remote OpenAI connection dropped mid-turn",
            &offer,
            1,
            true,
        );
        (err.to_string(), reply, banner, model_name, q_turn.queue_id)
    });

    assert!(!dropped_err.is_empty());
    assert!(banner.active);
    assert_eq!(banner.queued_count, 1);

    // Step 5: Render visible Workbench degradation & continuity banner headlessly on AppWindow!
    let app = AppWindow::new().expect("AppWindow");
    app.set_active_route(SharedString::from("workbench"));
    app.set_wb_session_title(SharedString::from("M4 Network-Pull Continuity Session"));
    app.set_wb_degraded_active(banner.active);
    app.set_wb_degraded_what_failed(SharedString::from(banner.what_failed.as_str()));
    app.set_wb_degraded_running_instead(SharedString::from(banner.what_runs_instead.as_str()));
    app.set_wb_queued_turns_count(i32::try_from(banner.queued_count).unwrap_or(1));
    app.set_wb_can_continue_locally(banner.can_continue_locally);
    app.set_wb_local_model_label(SharedString::from(local_model_name.as_str()));
    app.set_wb_retry_available(banner.retry_available);
    app.set_wb_switch_back_available(true);
    app.set_wb_sandbox_level(SharedString::from("enforced"));
    app.set_wb_sandbox_guarantee(SharedString::from(
        "Sandbox active · Offline local tools operational (zero network calls)",
    ));

    let timeline = vec![
        TimelineEntryModel {
            entry_id: SharedString::from("e-1"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("user"),
            title: SharedString::from("You"),
            body: SharedString::from(user_prompt),
            status: SharedString::from("done"),
            expanded: true,
            savepoint_id: SharedString::from(""),
        },
        TimelineEntryModel {
            entry_id: SharedString::from("e-2"),
            entry_kind: SharedString::from("text"),
            author_role: SharedString::from("implementer"),
            title: SharedString::from("Ollama · qwen2.5-coder:7b (Degraded Local)"),
            body: SharedString::from(local_reply.as_str()),
            status: SharedString::from("warning"),
            expanded: true,
            savepoint_id: SharedString::from(""),
        },
    ];
    app.set_wb_timeline(ModelRc::new(VecModel::from(timeline)));

    let continue_hits = Rc::new(Cell::new(0usize));
    let retry_hits = Rc::new(Cell::new(0usize));
    let switch_back_hits = Rc::new(Cell::new(0usize));
    {
        let c = continue_hits.clone();
        app.on_workbench_continue_locally(move || c.set(c.get() + 1));
    }
    {
        let c = retry_hits.clone();
        app.on_workbench_retry_queued(move || c.set(c.get() + 1));
    }
    {
        let c = switch_back_hits.clone();
        app.on_workbench_switch_back_remote(move || c.set(c.get() + 1));
    }
    app.invoke_workbench_continue_locally();
    app.invoke_workbench_retry_queued();
    app.invoke_workbench_switch_back_remote();
    assert_eq!(continue_hits.get(), 1);
    assert_eq!(retry_hits.get(), 1);
    assert_eq!(switch_back_hits.get(), 1);

    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .expect("captured software window");
    let pixels = render_frame(&win, 1280, 820);
    let out_path =
        repo_root().join(".specs/quality/evidence/m4/m4-degradation-continuity-workbench.png");
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir evidence/m4");
    }
    let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(1280, 820);
    for (idx, px) in pixels.iter().enumerate() {
        let x = u32::try_from(idx % 1280).expect("x");
        let y = u32::try_from(idx / 1280).expect("y");
        img.put_pixel(x, y, Rgb([px.r, px.g, px.b]));
    }
    img.save(&out_path).expect("save degradation workbench PNG");

    // Step 6: Remote connectivity returns -> queued turn completes automatically and notifies user!
    rt.block_on(async {
        let restored_listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind restored remote");
        let restored_port = restored_listener.local_addr().expect("addr").port();
        let restored_base = format!("http://127.0.0.1:{restored_port}");
        let restored_server = tokio::spawn(async move {
            for _ in 0..2 {
                if let Ok((mut sock, _)) = restored_listener.accept().await {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]);
                    let resp = if head.contains("/health") {
                        let body = r#"{"status":"ok"}"#;
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    } else {
                        let sse = concat!(
                            "data: {\"id\":\"remote-recovered\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Remote OpenAI recovered: queued turn completed cleanly.\"}}]}\n\n",
                            "data: {\"id\":\"remote-recovered\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
                            "data: [DONE]\n\n"
                        );
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}",
                            sse.len()
                        )
                    };
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.shutdown().await;
                }
            }
        });

        let restored_ep = ProviderEndpoint {
            provider_id: "openai".into(),
            display_name: "OpenAI".into(),
            base_url: format!("{restored_base}/v1"),
            protocol: WireProtocol::OpenAiChatCompletions,
            secret_ref: Some("axion:openai:m4".into()),
            custom_headers: BTreeMap::new(),
        };
        let queue = TurnQueue::new(&store, RetryBackoffPolicy::default());
        let notice = retry_queued_turns_on_reconnect(
            &store,
            &queue,
            &gw,
            &restored_ep,
            &format!("{restored_base}/health"),
            now_ms() + 5_000,
            true,
        )
        .await
        .expect("reconnect completion");
        let _ = restored_server.await;

        assert_eq!(notice.connectivity, ConnectivityState::Online);
        assert_eq!(notice.completed_queue_ids, vec![queue_id]);
        assert!(notice.still_queued_ids.is_empty());
        assert!(notice.user_notification.contains("completed automatically"));

        let transcript = store.list_events(session_id, 0, 100).expect("transcript");
        assert_eq!(
            transcript.len(),
            3,
            "transcript must contain original user turn + local continuation + recovered remote completion"
        );
    });
}
