//! Headless Slint software-renderer verification for responsive multi-resolution layouts (`04-uiux.md` §1.5).

use axion_app::{AppWindow, OnboardingWindow, SettingsWindow};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    static LAST_WINDOW: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct ResponsiveSoftwarePlatform;

impl Platform for ResponsiveSoftwarePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(1120, 720));
        LAST_WINDOW.with(|cell| {
            *cell.borrow_mut() = Some(win.clone());
        });
        Ok(win)
    }
}

#[test]
fn responsive_screens_render_cleanly_across_compact_standard_and_wide_sizes()
-> Result<(), Box<dyn std::error::Error>> {
    slint::platform::set_platform(Box::new(ResponsiveSoftwarePlatform))?;

    let sizes: [(u32, u32); 3] = [(720, 520), (1120, 720), (1600, 900)];

    // 1. OnboardingWindow Steps 1..=5 across compact (top stepper), standard, and wide viewports.
    let ob = OnboardingWindow::new()?;
    ob.show()?;
    let ob_win = LAST_WINDOW
        .with(|cell| cell.borrow().clone())
        .ok_or("missing onboarding window adapter")?;
    for (w, h) in sizes {
        ob_win.set_size(PhysicalSize::new(w, h));
        for step in 1..=5 {
            ob.set_current_step(step);
            ob_win.request_redraw();
            let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
            let _ = ob_win.draw_if_needed(|renderer| {
                renderer.render(&mut buf, w as usize);
            });
            assert!(buf.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));
        }
    }
    ob.hide()?;

    // 2. AppWindow primary routes across compact, standard, and wide viewports.
    let app = AppWindow::new()?;
    app.show()?;
    let app_win = LAST_WINDOW
        .with(|cell| cell.borrow().clone())
        .ok_or("missing app window adapter")?;
    for (w, h) in sizes {
        app_win.set_size(PhysicalSize::new(w, h));
        for route in ["home", "workbench", "mission_control", "settings"] {
            app.set_active_route(SharedString::from(route));
            app_win.request_redraw();
            let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
            let _ = app_win.draw_if_needed(|renderer| {
                renderer.render(&mut buf, w as usize);
            });
            assert!(buf.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0));
        }
    }
    app.hide()?;

    // 3. SettingsWindow across compact and wide viewports, including the Appearance surface
    //    that hosts the 12-language picker (rendered in an RTL catalog and a Latin catalog).
    let settings = SettingsWindow::new()?;
    settings.show()?;
    settings.set_active_section(SharedString::from("appearance"));
    let settings_win = LAST_WINDOW
        .with(|cell| cell.borrow().clone())
        .ok_or("missing settings window adapter")?;
    for (w, h) in [(720_u32, 520_u32), (1600_u32, 900_u32)] {
        settings_win.set_size(PhysicalSize::new(w, h));
        for language in ["ar", "de"] {
            settings.set_ui_language(SharedString::from(language));
            // Let the 200ms chip cross-fade settle: the headless platform has no event-loop timer.
            std::thread::sleep(std::time::Duration::from_millis(220));
            slint::platform::update_timers_and_animations();
            settings_win.request_redraw();
            let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
            let _ = settings_win.draw_if_needed(|renderer| {
                renderer.render(&mut buf, w as usize);
            });
            assert!(
                buf.iter().any(|p| p.r != 0 || p.g != 0 || p.b != 0),
                "settings appearance surface must render at {w}x{h} with language {language}"
            );
        }
    }
    settings.hide()?;
    Ok(())
}
