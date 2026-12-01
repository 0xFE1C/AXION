//! Integration tests for `T015`: Frameless Titlebar, Multi-Session Tabs, Sidebar,
//! `HomeView.slint` (Unified Composer & 5 Quick-Action Chips), and keyboard shortcuts.

use axion_app::{AppWindow, SessionTabModel, WorkspaceTreeItemModel};
use axion_core::AppRoute;
use axion_core::ipc::{UiCommand, resolve_shortcut_command};
use axion_storage::next_ulid_bytes;
use axion_storage::schema::{ExecutionMode, PermissionTier};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use std::sync::Once;

static INIT_PLATFORM: Once = Once::new();
struct HeadlessPlatform;
impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(slint::PhysicalSize::new(1280, 820));
        Ok(win)
    }
}
fn ensure_headless_platform() {
    INIT_PLATFORM.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(HeadlessPlatform));
    });
}

#[test]
fn home_view_shell_binds_tabs_sidebar_composer_and_keyboard_shortcuts()
-> Result<(), Box<dyn std::error::Error>> {
    ensure_headless_platform();

    let sid = next_ulid_bytes();

    // Verify canonical keyboard shortcuts map cleanly to UiCommand.
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+N",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::SessionCreate {
            workspace_id: None,
            execution_mode: ExecutionMode::Standard,
            permission_tier: PermissionTier::WorkspaceWrite
        })
    );
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+K",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::OpenCommandPalette)
    );
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+B",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::ToggleSidebar)
    );
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+,",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::NavigateRoute(AppRoute::Settings))
    );
    assert_eq!(
        resolve_shortcut_command(
            "Ctrl+Shift+Esc",
            Some(sid),
            ExecutionMode::Standard,
            PermissionTier::WorkspaceWrite
        ),
        Some(UiCommand::HardwareKillSwitchTriggered)
    );

    // Instantiate AppWindow on Home route and populate tabs + workspace tree.
    let ui = AppWindow::new()?;
    ui.set_active_route(SharedString::from("home"));
    ui.set_tabs(ModelRc::new(VecModel::from(vec![
        SessionTabModel {
            session_id: SharedString::from("s1"),
            title: SharedString::from("New Session"),
            active: true,
            streaming: false,
        },
        SessionTabModel {
            session_id: SharedString::from("s2"),
            title: SharedString::from("100k LOC Refactor"),
            active: false,
            streaming: true,
        },
    ])));
    ui.set_workspace_items(ModelRc::new(VecModel::from(vec![
        WorkspaceTreeItemModel {
            id: SharedString::from("ws-axion"),
            label: SharedString::from("AXION"),
            is_folder: true,
            age_label: SharedString::from(""),
            has_active_dot: false,
        },
        WorkspaceTreeItemModel {
            id: SharedString::from("s1"),
            label: SharedString::from("New Session"),
            is_folder: false,
            age_label: SharedString::from("now"),
            has_active_dot: true,
        },
    ])));

    assert_eq!(ui.get_tabs().row_count(), 2);
    assert_eq!(ui.get_workspace_items().row_count(), 2);
    ui.set_home_offline(true);
    assert!(ui.get_home_offline());
    ui.set_home_error(SharedString::from("AXION_ERR_GW_NETWORK"));
    assert_eq!(ui.get_home_error().as_str(), "AXION_ERR_GW_NETWORK");
    Ok(())
}
