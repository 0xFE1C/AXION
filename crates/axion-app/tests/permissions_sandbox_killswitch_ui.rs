//! Feature 008 UI Acceptance Test (`TST-008-02`, `AC-008-02`, `REQ-008-02` §8, `NFR-008-04`).
//!
//! Verifies that the inline HITL approval dialog displays the exact command, unified diff,
//! or target URL, falls back to raw command + file path when a diff cannot be rendered,
//! displays honest platform sandbox guarantee text, and supports granting and revoking
//! scoped "Always Allow" rules.

use axion_app::assets::{hydrate_brand_media, resolve_assets_root};
use axion_app::{AppWindow, BrandMedia};
use axion_core::permissions::{
    ActionCategory, ApprovalPrompt, PermissionDecision, PermissionPolicy, RuleScope, SandboxLevel,
    ToolCallRequest,
};
use axion_services::sandbox::probe_platform_sandbox;
use axion_storage::schema::PermissionTier;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel, SharedString};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static PLATFORM_SET: Cell<bool> = const { Cell::new(false) };
    static LAST_WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct ApprovalUiPlatform;

impl Platform for ApprovalUiPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1180, 760));
        LAST_WIN.with(|slot| *slot.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn ensure_platform() {
    PLATFORM_SET.with(|flag| {
        if !flag.get() {
            let _ = slint::platform::set_platform(Box::new(ApprovalUiPlatform));
            flag.set(true);
        }
    });
}

fn render_window(win: &Rc<MinimalSoftwareWindow>, w: u32, h: u32) -> Vec<Rgb8Pixel> {
    win.set_size(PhysicalSize::new(w, h));
    win.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); (w * h) as usize];
    let _ = win.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, w as usize);
    });
    pixels
}

#[test]
fn tst_008_02_approval_dialog_exact_payload_and_revocable_always_allow()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_platform();

    let mut policy = PermissionPolicy::new(PermissionTier::WorkspaceWrite);
    let req = ToolCallRequest {
        tool_name: "shell_exec".into(),
        category: ActionCategory::DestructiveShell,
        target_path: Some("Cargo.toml".into()),
        target_url: Some("https://crates.io/api/v1/crates".into()),
        exact_command: Some("cargo publish --dry-run".into()),
        unified_diff: Some("--- a/Cargo.toml\n+++ b/Cargo.toml\n@@ -1 +1 @@\n-version = \"0.9.0\"\n+version = \"1.0.0\"".into()),
        diff_render_error: None,
    };

    // 1. Policy requests HITL approval and constructs exact prompt (`AC-008-02`).
    let eval = policy.evaluate(&req);
    assert_eq!(eval.decision, PermissionDecision::Prompt);
    let prompt = ApprovalPrompt::from_request("apr-008-02", &req, &eval);
    assert_eq!(
        prompt.exact_command.as_deref(),
        Some("cargo publish --dry-run")
    );
    assert!(
        prompt
            .unified_diff
            .as_deref()
            .is_some_and(|d| d.contains("+version = \"1.0.0\""))
    );
    assert_eq!(
        prompt.target_url.as_deref(),
        Some("https://crates.io/api/v1/crates")
    );

    // 2. Mount real Slint `AppWindow`, populate approval banner + honest sandbox guarantee (`NFR-008-04`).
    let app = AppWindow::new()?;
    let win = LAST_WIN
        .with(|slot| slot.borrow().clone())
        .ok_or("missing software window")?;
    hydrate_brand_media(&app.global::<BrandMedia>(), &resolve_assets_root())?;
    app.set_active_route(SharedString::from("workbench"));

    let guarantee = probe_platform_sandbox();
    app.set_wb_sandbox_guarantee(SharedString::from(guarantee.summary.as_str()));
    app.set_wb_sandbox_level(SharedString::from(match guarantee.level {
        SandboxLevel::Enforced => "enforced",
        SandboxLevel::Partial => "partial",
        SandboxLevel::Unavailable => "unavailable",
    }));

    app.set_wb_has_approval(true);
    app.set_wb_approval_id(SharedString::from(prompt.approval_id.as_str()));
    app.set_wb_approval_title(SharedString::from(prompt.title.as_str()));
    app.set_wb_approval_risk(SharedString::from(prompt.risk_summary.as_str()));
    app.set_wb_approval_command(SharedString::from(
        prompt.exact_command.as_deref().unwrap_or_default(),
    ));
    app.set_wb_approval_diff(SharedString::from(
        prompt.unified_diff.as_deref().unwrap_or_default(),
    ));
    app.set_wb_approval_url(SharedString::from(
        prompt.target_url.as_deref().unwrap_or_default(),
    ));
    app.set_wb_approval_always_allow_scope(SharedString::from("crates.io"));

    assert_eq!(
        app.get_wb_approval_command().as_str(),
        "cargo publish --dry-run"
    );
    assert!(app.get_wb_approval_diff().contains("+version = \"1.0.0\""));
    assert_eq!(
        app.get_wb_approval_url().as_str(),
        "https://crates.io/api/v1/crates"
    );
    assert_eq!(
        app.get_wb_sandbox_guarantee().as_str(),
        guarantee.summary.as_str()
    );

    let px = render_window(&win, 1180, 760);
    assert!(px.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));

    // 3. Grant scoped Always Allow, verify Allow for matching scope, then revoke and verify Prompt restored.
    let grant = policy.grant_always_allow(
        "shell_exec",
        RuleScope::Domain("crates.io".into()),
        "Operator approved scoped crates.io publish dry-run",
    );
    assert!(grant.always_allow);
    assert_eq!(policy.evaluate(&req).decision, PermissionDecision::Allow);

    // Non-matching domain still prompts.
    let mut other_domain_req = req.clone();
    other_domain_req.target_url = Some("https://other.example.com/upload".into());
    assert_eq!(
        policy.evaluate(&other_domain_req).decision,
        PermissionDecision::Prompt
    );

    // Revoke the Always Allow grant -> original request returns to Prompt.
    assert!(policy.revoke_rule(&grant.rule_id));
    assert_eq!(policy.evaluate(&req).decision, PermissionDecision::Prompt);

    // 4. REQ-008-02 §8 fallback: when diff cannot be rendered, prompt shows raw command + file path
    // and requires explicit confirmation.
    let binary_req = ToolCallRequest {
        tool_name: "fs_write".into(),
        category: ActionCategory::WriteWorkspace,
        target_path: Some("assets/logo.bin".into()),
        target_url: None,
        exact_command: Some("write_binary assets/logo.bin".into()),
        unified_diff: None,
        diff_render_error: Some("binary file cannot be diffed".into()),
    };
    let binary_eval = policy.evaluate(&binary_req);
    let fallback_prompt = ApprovalPrompt::from_request("apr-bin", &binary_req, &binary_eval);
    assert!(fallback_prompt.requires_explicit_confirmation);
    let fallback_text = fallback_prompt
        .raw_fallback_notice
        .as_deref()
        .ok_or("expected raw fallback notice when diff cannot render")?;
    assert!(fallback_text.contains("assets/logo.bin"));
    assert!(fallback_text.contains("write_binary assets/logo.bin"));

    app.set_wb_approval_diff(SharedString::from(""));
    app.set_wb_approval_fallback(SharedString::from(fallback_text));
    assert!(app.get_wb_approval_fallback().contains("assets/logo.bin"));
    let px2 = render_window(&win, 1180, 760);
    assert!(px2.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));

    Ok(())
}
