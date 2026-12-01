//! Integration tests for `T010` (Two-Column `SettingsView.slint` search & Model Settings manager).

use axion_app::{ModelListItemModel, ProviderListItemModel, SettingsNavItemModel, SettingsWindow};
use axion_providers::WireProtocol;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::ProviderConfigInput;
use axion_providers::keychain::MemorySecretStore;
use axion_services::settings::{SettingsService, filter_settings_nav};
use axion_storage::AxionStore;
use axion_storage::schema::{ModelRecord, ReasoningEffort, RoleRouteRecord};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Once};
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static INIT_PLATFORM: Once = Once::new();
struct HeadlessPlatform;
impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(slint::PhysicalSize::new(1180, 760));
        Ok(win)
    }
}
fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(HeadlessPlatform));
    });
}

#[test]
fn settings_model_manager_filters_nav_and_tests_custom_provider_live()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    // 1. Instant search across Basics, Agent Capabilities, and Data & Diagnostics.
    let all = filter_settings_nav("");
    assert_eq!(all.len(), 20);
    let mcp = filter_settings_nav("mcp");
    assert_eq!(mcp.len(), 1);
    assert_eq!(mcp[0].id, "mcp_servers");
    let compaction = filter_settings_nav("compaction");
    assert_eq!(compaction.len(), 1);
    assert_eq!(compaction[0].id, "memory_compaction");

    // 2. Dual-pane Model Settings CRUD + live Test Connection + role routing.
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("settings.redb"))?;
    let secrets = Arc::new(MemorySecretStore::default());
    let gateway = AiGateway::new(secrets.clone())?;

    let (base_url, server) = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let body = "{\"data\":[{\"id\":\"hrb/deepseek-v4.1-flash:free\"}]}";
        let http = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let handle = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                let _ = sock.write_all(http.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        });
        Ok::<_, std::io::Error>((format!("http://{addr}/v1"), handle))
    })?;

    SettingsService::upsert_provider(
        &store,
        secrets.as_ref(),
        ProviderConfigInput {
            provider_id: "omniroute".to_string(),
            display_name: "OmniRoute".to_string(),
            is_builtin: false,
            enabled: true,
            base_url,
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: Some("omni-test-token".to_string()),
            custom_headers: BTreeMap::new(),
        },
    )?;
    SettingsService::upsert_model(
        &store,
        &ModelRecord {
            provider_id: "omniroute".to_string(),
            model_id: "hrb/deepseek-v4.1-flash:free".to_string(),
            display_name: "DeepSeek V4.1 Flash".to_string(),
            enabled: true,
            context_window_tokens: 1_000_000,
            max_output_tokens: 16_384,
            supports_vision: true,
            supports_tools: true,
            supports_reasoning: true,
            supports_prompt_caching: false,
            supports_stateful_responses: false,
        },
    )?;
    SettingsService::upsert_role_route(
        &store,
        &RoleRouteRecord {
            role_key: "compactor".to_string(),
            provider_id: "omniroute".to_string(),
            model_id: "hrb/deepseek-v4.1-flash:free".to_string(),
            reasoning_effort: ReasoningEffort::Low,
        },
    )?;

    let probe = rt.block_on(SettingsService::test_provider_connection(
        &store,
        &gateway,
        "omniroute",
    ))?;
    rt.block_on(server)?;
    assert!(probe.ok);

    // Bind reactive models onto headless SettingsWindow.
    let ui = SettingsWindow::new()?;
    let nav_model = VecModel::from(
        all.into_iter()
            .map(|e| SettingsNavItemModel {
                id: SharedString::from(e.id),
                group: SharedString::from(e.group),
                label: SharedString::from(e.label),
            })
            .collect::<Vec<_>>(),
    );
    ui.set_nav_items(ModelRc::new(nav_model));

    let providers = SettingsService::list_providers(&store)?;
    let prov_model = VecModel::from(
        providers
            .iter()
            .map(|p| ProviderListItemModel {
                provider_id: SharedString::from(p.provider_id.as_str()),
                display_name: SharedString::from(p.display_name.as_str()),
                is_custom: !p.is_builtin,
                enabled: p.enabled,
                health_state: SharedString::from(match p.last_health_ok {
                    Some(true) => "ok",
                    Some(false) => "error",
                    None => "unknown",
                }),
            })
            .collect::<Vec<_>>(),
    );
    ui.set_providers(ModelRc::new(prov_model));

    let models = SettingsService::list_models(&store, "omniroute")?;
    let model_rc = VecModel::from(
        models
            .iter()
            .map(|m| ModelListItemModel {
                model_id: SharedString::from(m.model_id.as_str()),
                display_name: SharedString::from(m.display_name.as_str()),
                context_badge: SharedString::from(if m.context_window_tokens >= 1_000_000 {
                    "1M"
                } else {
                    "128K"
                }),
                supports_vision: m.supports_vision,
                supports_tools: m.supports_tools,
                supports_reasoning: m.supports_reasoning,
                enabled: m.enabled,
            })
            .collect::<Vec<_>>(),
    );
    ui.set_models(ModelRc::new(model_rc));
    ui.set_test_connection_ok(probe.ok);
    ui.set_test_connection_status(SharedString::from(format!("OK · {}ms", probe.latency_ms)));

    assert_eq!(ui.get_nav_items().row_count(), 20);
    assert_eq!(ui.get_providers().row_count(), 1);
    assert_eq!(ui.get_models().row_count(), 1);
    assert!(ui.get_test_connection_ok());
    Ok(())
}
