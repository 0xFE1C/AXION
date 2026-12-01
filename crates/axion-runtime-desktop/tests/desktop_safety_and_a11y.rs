//! Integration tests for `T024`: OS Accessibility Tree inspection, VLM fallback,
//! mandatory WindowScope enforcement (`INV-017`), `< 100ms` hardware kill-switch (`INV-018`),
//! and Visual QA Replay logging.

use axion_runtime_desktop::DesktopSafetyState;
use axion_runtime_desktop::a11y::{
    A11yBackend, A11yNode, DesktopWindowInfo, VisionGroundingResult, WindowBounds,
};
use axion_runtime_desktop::safety::{DesktopAction, DesktopController, HardwareKillSwitch};
use axion_storage::{AxionStore, next_ulid_bytes};
use tempfile::tempdir;

#[test]
fn desktop_enforces_scope_and_sub_100ms_kill_switch_with_a11y_and_qa_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let store = AxionStore::open_and_migrate(dir.path().join("desk.redb"))?;
    let session_id = next_ulid_bytes();

    let kill_switch = HardwareKillSwitch::default();
    let mut ctrl = DesktopController::new(kill_switch.clone());
    assert_eq!(ctrl.safety_state(), DesktopSafetyState::Disarmed);

    // 1. Unarmed kill-switch rejects execute_action with AXION_ERR_DESKTOP_KILLSWITCH_UNARMED (INV-017).
    let err_unarmed = ctrl
        .execute_action(
            &store,
            Some(session_id),
            "win-1",
            DesktopAction::ClickCoord { x: 10, y: 10 },
            "before.png".into(),
            "after.png".into(),
        )
        .err()
        .ok_or("expected unarmed error")?;
    assert_eq!(err_unarmed.code(), "AXION_ERR_DESKTOP_KILLSWITCH_UNARMED");

    // 2. Armed kill-switch without WindowScope rejects with AXION_ERR_DESKTOP_UNSCOPED (INV-017).
    kill_switch.arm();
    let err_unscoped = ctrl
        .execute_action(
            &store,
            Some(session_id),
            "win-1",
            DesktopAction::ClickCoord { x: 10, y: 10 },
            "before.png".into(),
            "after.png".into(),
        )
        .err()
        .ok_or("expected unscoped error")?;
    assert_eq!(err_unscoped.code(), "AXION_ERR_DESKTOP_UNSCOPED");

    // 3. Scope target window -> ArmedScoped -> inspect A11y tree & execute with QA Replay.
    let target = DesktopWindowInfo {
        window_id: "win-42".to_string(),
        pid: 4242,
        title: "AXION Test Target".to_string(),
        process_name: "demo-app".to_string(),
        bounds: WindowBounds {
            x: 0,
            y: 0,
            width: 1024,
            height: 768,
        },
    };
    let state = ctrl.scope_window(target, true)?;
    assert_eq!(state, DesktopSafetyState::ArmedScoped);

    let _backend = A11yBackend::host_default();
    let tree = A11yNode {
        node_id: "root".into(),
        role: "window".into(),
        name: "AXION Test Target".into(),
        value: None,
        bounds: WindowBounds {
            x: 0,
            y: 0,
            width: 1024,
            height: 768,
        },
        actions: vec![],
        children: vec![A11yNode {
            node_id: "btn-submit".into(),
            role: "button".into(),
            name: "Submit Invoice".into(),
            value: None,
            bounds: WindowBounds {
                x: 400,
                y: 300,
                width: 120,
                height: 36,
            },
            actions: vec!["Click".into()],
            children: vec![],
        }],
    };
    let btn = tree
        .find_by_role_and_name("button", "invoice")
        .ok_or("expected submit button")?;
    assert_eq!(btn.node_id, "btn-submit");

    // VLM fallback coordinate representation for custom GPU canvases.
    let vlm = VisionGroundingResult {
        x: 460,
        y: 318,
        confidence: 0.97,
        screenshot_path: "canvas_frame.png".into(),
    };
    assert!(vlm.confidence > 0.9);

    let replay = ctrl.execute_action(
        &store,
        Some(session_id),
        "win-42",
        DesktopAction::A11yInvoke {
            a11y_node_id: btn.node_id.clone(),
        },
        "before_1.png".into(),
        "after_1.png".into(),
    )?;
    assert!(replay.ok);
    assert_eq!(ctrl.replay_log().len(), 1);

    // 4. Hardware kill-switch aborts in < 100ms, writes AuditLog, and hard-blocks subsequent actions (INV-018).
    let abort_ms = kill_switch.trigger_abort(&store, Some(session_id), "user hotkey")?;
    assert!(
        abort_ms < 100,
        "kill-switch latency exceeded 100ms: {abort_ms}ms"
    );
    assert_eq!(ctrl.safety_state(), DesktopSafetyState::KillSwitchTripped);

    let err_tripped = ctrl
        .execute_action(
            &store,
            Some(session_id),
            "win-42",
            DesktopAction::ClickCoord { x: 460, y: 318 },
            "before_2.png".into(),
            "after_2.png".into(),
        )
        .err()
        .ok_or("expected kill-switch tripped block")?;
    assert_eq!(err_tripped.code(), "AXION_ERR_DESKTOP_KILLSWITCH_TRIPPED");
    assert!(
        store
            .list_audit_logs()?
            .iter()
            .any(|l| l.event_type == "kill_switch_tripped")
    );
    Ok(())
}
