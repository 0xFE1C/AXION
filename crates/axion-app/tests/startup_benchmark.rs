//! Release Packaging & Warm-Launch Benchmark Gate (`T027`, `G-01`, `INV-020`).

use axion_app::assets::resolve_assets_root;
use axion_core::AppRoute;
use axion_services::boot::{BootEvent, run_boot_sequence};
use axion_storage::schema::{OnboardingStateRecord, PermissionTier, ThemeMode};
use axion_storage::{AxionStore, now_ms};
use std::fs;
use std::path::PathBuf;
use tempfile::tempdir;
use tokio::sync::mpsc;

#[test]
fn verifies_derived_bundle_icons_logo_immutability_warm_boot_p95_and_rss_budget()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Verify derived target/icons/{icon.png,icon.ico,icon.icns} exist with valid magic headers
    //    AND immutable user source logos remain untouched (INV-020).
    let assets_root = resolve_assets_root();
    let workspace_root = assets_root
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let icons_dir = workspace_root.join("target").join("icons");

    let png_bytes = fs::read(icons_dir.join("icon.png"))?;
    assert!(png_bytes.starts_with(&[0x89, b'P', b'N', b'G']));

    let ico_bytes = fs::read(icons_dir.join("icon.ico"))?;
    assert!(ico_bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]));

    let icns_bytes = fs::read(icons_dir.join("icon.icns"))?;
    assert!(icns_bytes.starts_with(b"icns"));

    // User brand logos intact (original byte lengths verified from initial workspace state).
    assert_eq!(
        fs::metadata(assets_root.join("branding/logo.webp"))?.len(),
        131_272
    );
    assert_eq!(
        fs::metadata(assets_root.join("branding/logo_nobg.webp"))?.len(),
        43_256
    );

    // 2. Run 10 warm-boot iterations -> verify p95 < 1200ms (`G-01`).
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let dir = tempdir()?;
    let db_path = dir.path().join("bench.redb");

    // Seed returning-user state once.
    {
        let seed_store = AxionStore::open_and_migrate(&db_path)?;
        seed_store.save_onboarding_state(&OnboardingStateRecord {
            completed: true,
            skipped: false,
            current_step: 5,
            display_name: "Felix".into(),
            ui_language: "en".into(),
            theme_mode: ThemeMode::ObsidianDark,
            default_workspace_id: None,
            domain_focus_packs: vec![],
            default_permission_tier: PermissionTier::WorkspaceWrite,
            updated_at_ms: now_ms(),
        })?;
    }

    let mut samples_ms = Vec::with_capacity(10);
    for _ in 0..10 {
        let (tx, mut rx) = mpsc::channel::<BootEvent>(16);
        rt.spawn(run_boot_sequence(db_path.clone(), tx));
        let mut iter_ms = None;
        rt.block_on(async {
            while let Some(ev) = rx.recv().await {
                if let BootEvent::Completed {
                    elapsed_ms,
                    next_route,
                    ..
                } = ev
                {
                    assert_eq!(next_route, AppRoute::Home);
                    iter_ms = Some(elapsed_ms);
                }
            }
        });
        samples_ms.push(iter_ms.ok_or("boot did not complete")?);
    }

    samples_ms.sort_unstable();
    let p95_ms = samples_ms[9]; // max of 10 iterations >= p95
    eprintln!("[BENCH] warm boot 10-iteration latencies (ms): {samples_ms:?} | p95={p95_ms}ms");
    assert!(
        p95_ms < 1200,
        "warm launch p95 exceeded 1.2s budget: {p95_ms}ms"
    );

    // 3. Verify idle RSS < 160 MB on Linux (`G-01`).
    #[cfg(target_os = "linux")]
    {
        let status = fs::read_to_string("/proc/self/status")?;
        if let Some(rss_line) = status.lines().find(|l| l.starts_with("VmRSS:")) {
            let kb: u64 = rss_line
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let mb = kb / 1024;
            eprintln!("[BENCH] process VmRSS: {mb} MB (budget < 160 MB)");
            assert!(mb < 160, "RSS exceeded 160 MB budget: {mb} MB");
        }
    }

    Ok(())
}
