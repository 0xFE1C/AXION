//! Integration tests for `T006` (5-step persisted `OnboardingView.slint` + Keychain + Skip).

use axion_app::OnboardingWindow;
use axion_app::appearance::{UI_LANGUAGES, apply_ui_language, normalize_ui_language};
use axion_core::AppRoute;
use axion_providers::WireProtocol;
use axion_providers::gateway::AiGateway;
use axion_providers::ir::ProviderConfigInput;
use axion_providers::keychain::{MemorySecretStore, SecretStore, canonical_secret_ref};
use axion_services::onboarding::OnboardingService;
use axion_storage::AxionStore;
use axion_storage::schema::{DomainPack, PermissionTier, ThemeMode};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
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
        win.set_size(slint::PhysicalSize::new(1120, 720));
        Ok(win)
    }
}
fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(HeadlessPlatform));
    });
}

#[test]
fn onboarding_flow_persists_every_step_resumes_and_supports_skip()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let db_path = dir.path().join("onboarding.redb");
    let store = AxionStore::open_and_migrate(&db_path)?;

    // Step 1 saved & resumed cleanly across reopen (including extended 9-palette ThemeMode).
    let s1 = OnboardingService::save_step_1(
        &store,
        "Felix".to_string(),
        "id".to_string(),
        ThemeMode::AuroraViolet,
    )?;
    assert_eq!(s1.current_step, 2);

    drop(store);
    let store = AxionStore::open_and_migrate(&db_path)?;
    let resumed = OnboardingService::load_or_default(&store)?;
    assert_eq!(resumed.current_step, 2);
    assert_eq!(resumed.display_name, "Felix");
    assert_eq!(resumed.ui_language, "id");
    assert_eq!(resumed.theme_mode, ThemeMode::AuroraViolet);

    // Step 2: Live Test Connection against local mock /v1/models + OS Keychain isolation.
    let secrets = Arc::new(MemorySecretStore::default());
    let gateway = AiGateway::new(secrets.clone())?;

    let (base_url, server) = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let body = "{\"data\":[{\"id\":\"claude-sonnet-4-5\"}]}";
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

    let (s2, probe) = rt.block_on(OnboardingService::save_step_2_provider(
        &store,
        secrets.as_ref(),
        &gateway,
        ProviderConfigInput {
            provider_id: "omniroute".to_string(),
            display_name: "OmniRoute".to_string(),
            is_builtin: false,
            enabled: true,
            base_url,
            protocol: WireProtocol::OpenAiChatCompletions,
            api_key_write_only: Some("secret-keychain-only".to_string()),
            custom_headers: BTreeMap::new(),
        },
    ))?;
    rt.block_on(server)?;

    assert_eq!(s2.current_step, 3);
    assert!(probe.ok);
    assert_eq!(
        probe.discovered_models,
        vec!["claude-sonnet-4-5".to_string()]
    );
    assert_eq!(
        secrets.get_secret(&canonical_secret_ref("omniroute"))?,
        Some("secret-keychain-only".to_string())
    );

    // Step 3 -> Step 4 -> Step 5 -> Launch AXION.
    let s3 = OnboardingService::save_step_3_workspace(
        &store,
        Some(dir.path().display().to_string()),
        vec![DomainPack::Coding, DomainPack::AcademicPapers],
    )?;
    assert_eq!(s3.current_step, 4);
    assert!(s3.default_workspace_id.is_some());

    let s4 = OnboardingService::save_step_4_safety(&store, PermissionTier::ScopedRuntime)?;
    assert_eq!(s4.current_step, 5);

    let ui = OnboardingWindow::new()?;
    ui.set_current_step(i32::from(s4.current_step));
    ui.set_display_name(s4.display_name.into());
    ui.set_connection_ok(probe.ok);
    assert_eq!(ui.get_current_step(), 5);

    // Real-time interface language switching updates live @tr() bindings immediately across
    // every bundled catalog (`04-uiux.md` §1.4).
    let catalogs: [(&str, &str); 12] = [
        ("en", "Skip setup"),
        ("id", "Lewati pengaturan"),
        ("ja", "セットアップをスキップ"),
        ("zh-CN", "跳过设置"),
        ("zh-TW", "略過設定"),
        ("ko", "설정 건너뛰기"),
        ("es", "Omitir configuración"),
        ("fr", "Ignorer la configuration"),
        ("de", "Einrichtung überspringen"),
        ("pt-BR", "Pular configuração"),
        ("ru", "Пропустить настройку"),
        ("ar", "تخطّي التهيئة"),
    ];
    assert_eq!(UI_LANGUAGES.len(), catalogs.len());
    for (index, (lang, expected)) in catalogs.iter().enumerate() {
        let canonical = normalize_ui_language(lang);
        assert_eq!(
            canonical, UI_LANGUAGES[index],
            "catalog id {lang} must normalize onto its bundled directory"
        );
        apply_ui_language(lang)?;
        assert_eq!(
            ui.get_probe_skip_label().as_str(),
            *expected,
            "live @tr() binding must re-evaluate for catalog {lang}"
        );
    }

    // Platform/POSIX locale variants normalize onto the same catalogs (Chinese splits by script
    // or region, every Portuguese variant maps onto `pt-BR`, unknown locales fall back to English).
    let variants: [(&str, &str); 16] = [
        ("", ""),
        ("EN-us", ""),
        ("id-ID", "id"),
        ("id_id", "id"),
        ("ja_JP", "ja"),
        ("zh", "zh-CN"),
        ("zh_Hans_CN", "zh-CN"),
        ("zh-hant", "zh-TW"),
        ("zh_HK", "zh-TW"),
        ("ko-KR", "ko"),
        ("ES-mx", "es"),
        ("fr_CA", "fr"),
        ("de-AT", "de"),
        ("pt_PT", "pt-BR"),
        ("ru-RU", "ru"),
        ("ar-EG", "ar"),
    ];
    for (variant, expected) in variants {
        assert_eq!(normalize_ui_language(variant), expected, "locale {variant}");
    }
    assert_eq!(normalize_ui_language("xx-YY"), "");

    apply_ui_language("en")?;
    assert_eq!(ui.get_probe_skip_label().as_str(), "Skip setup");

    let route = OnboardingService::finish(&store, false)?;
    assert_eq!(route, AppRoute::Home);

    // Skip flow also routes immediately to Home with skipped = true.
    let skip_db = AxionStore::open_and_migrate(dir.path().join("skip.redb"))?;
    let skip_route = OnboardingService::finish(&skip_db, true)?;
    assert_eq!(skip_route, AppRoute::Home);
    assert!(skip_db.get_onboarding_state()?.ok_or("missing")?.skipped);
    Ok(())
}
