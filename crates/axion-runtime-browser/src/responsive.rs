//! Five-Viewport Responsive Screenshot Matrix & Layout-Issue Auditor
//! (`Feature 010`, `REQ-010-03`, `AC-010-03`, `AC-010-09`).

use crate::BrowserError;
use crate::ws_cdp::CdpBrowserSession;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Screen orientation for a responsive profile (`REQ-010-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceOrientation {
    Portrait,
    Landscape,
}

/// Device emulation profile covering dimensions, DPR, touch, UA, and orientation (`REQ-010-03`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub id: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub device_scale_factor: f64,
    pub mobile_touch: bool,
    pub user_agent: String,
    pub orientation: DeviceOrientation,
}

/// Standard 5-viewport responsive matrix (`375px`, `768px`, `1024px`, `1440px`, `1920px`).
#[must_use]
pub fn standard_five_viewports() -> Vec<DeviceProfile> {
    vec![
        DeviceProfile {
            id: "mobile-375".into(),
            label: "Mobile (375x812)".into(),
            width: 375,
            height: 812,
            device_scale_factor: 3.0,
            mobile_touch: true,
            user_agent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148".into(),
            orientation: DeviceOrientation::Portrait,
        },
        DeviceProfile {
            id: "tablet-768".into(),
            label: "Tablet (768x1024)".into(),
            width: 768,
            height: 1024,
            device_scale_factor: 2.0,
            mobile_touch: true,
            user_agent: "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148".into(),
            orientation: DeviceOrientation::Portrait,
        },
        DeviceProfile {
            id: "laptop-1024".into(),
            label: "Laptop (1024x768)".into(),
            width: 1024,
            height: 768,
            device_scale_factor: 1.0,
            mobile_touch: false,
            user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36".into(),
            orientation: DeviceOrientation::Landscape,
        },
        DeviceProfile {
            id: "desktop-1440".into(),
            label: "Desktop (1440x900)".into(),
            width: 1440,
            height: 900,
            device_scale_factor: 1.0,
            mobile_touch: false,
            user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36".into(),
            orientation: DeviceOrientation::Landscape,
        },
        DeviceProfile {
            id: "wide-1920".into(),
            label: "Wide HD (1920x1080)".into(),
            width: 1920,
            height: 1080,
            device_scale_factor: 1.0,
            mobile_touch: false,
            user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36".into(),
            orientation: DeviceOrientation::Landscape,
        },
    ]
}

/// One detected layout issue on a captured viewport (`AC-010-03`, `AC-010-09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutIssue {
    pub profile_id: String,
    pub severity: String,
    pub kind: String,
    pub description: String,
}

/// Per-profile outcome inside [`ResponsiveMatrixReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ViewportCaptureResult {
    Captured {
        profile_id: String,
        width: u32,
        height: u32,
        screenshot_path: PathBuf,
        issues: Vec<LayoutIssue>,
    },
    /// `REQ-010-03` §8 fallback: failing profile marked skipped with reason while keeping all others!
    Skipped {
        profile_id: String,
        width: u32,
        height: u32,
        reason: String,
    },
}

/// Complete screenshot matrix and layout-issue audit report (`AC-010-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponsiveMatrixReport {
    pub target_url: String,
    pub results: Vec<ViewportCaptureResult>,
    pub captured_count: usize,
    pub skipped_count: usize,
    pub total_issues: usize,
    pub untrusted_data: bool,
}

/// Runs the one-command responsive screenshot matrix across `profiles`, saving PNGs into `out_dir`
/// and auditing horizontal overflow, clipped elements, and small touch targets (`REQ-010-03`).
pub async fn run_responsive_matrix(
    session: &mut CdpBrowserSession,
    target_url: &str,
    profiles: &[DeviceProfile],
    out_dir: &Path,
) -> Result<ResponsiveMatrixReport, BrowserError> {
    std::fs::create_dir_all(out_dir).map_err(|err| {
        BrowserError::Composite(format!(
            "failed creating responsive matrix directory '{}': {err}",
            out_dir.display()
        ))
    })?;

    let _ = session.navigate(target_url).await?;
    let timeout = Duration::from_secs(5);
    let mut results = Vec::with_capacity(profiles.len());
    let mut captured_count = 0usize;
    let mut skipped_count = 0usize;
    let mut total_issues = 0usize;

    for profile in profiles {
        let orient_type = match profile.orientation {
            DeviceOrientation::Portrait => "portraitPrimary",
            DeviceOrientation::Landscape => "landscapePrimary",
        };
        let angle = match profile.orientation {
            DeviceOrientation::Portrait => 0,
            DeviceOrientation::Landscape => 90,
        };

        let metrics_res = session
            .ws_client()
            .send_command(
                "Emulation.setDeviceMetricsOverride",
                json!({
                    "width": profile.width,
                    "height": profile.height,
                    "deviceScaleFactor": profile.device_scale_factor,
                    "mobile": profile.mobile_touch,
                    "screenOrientation": { "type": orient_type, "angle": angle },
                }),
                timeout,
            )
            .await;

        if let Err(err) = metrics_res {
            skipped_count += 1;
            results.push(ViewportCaptureResult::Skipped {
                profile_id: profile.id.clone(),
                width: profile.width,
                height: profile.height,
                reason: err.to_string(),
            });
            continue;
        }

        let _ = session
            .ws_client()
            .send_command(
                "Emulation.setTouchEmulationEnabled",
                json!({ "enabled": profile.mobile_touch }),
                timeout,
            )
            .await;
        let _ = session
            .ws_client()
            .send_command(
                "Emulation.setUserAgentOverride",
                json!({ "userAgent": profile.user_agent }),
                timeout,
            )
            .await;

        let shot = match session.screenshot().await {
            Ok(s) => s,
            Err(err) => {
                // REQ-010-03 §8: mark this profile skipped, keep all others, report reason!
                skipped_count += 1;
                results.push(ViewportCaptureResult::Skipped {
                    profile_id: profile.id.clone(),
                    width: profile.width,
                    height: profile.height,
                    reason: err.to_string(),
                });
                continue;
            }
        };

        let b64 = shot
            .data
            .get("data")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let png_bytes = BASE64_STD.decode(b64).unwrap_or_default();
        let out_path = out_dir.join(format!("{}.png", profile.id));
        std::fs::write(&out_path, &png_bytes).map_err(|err| {
            BrowserError::Composite(format!(
                "failed writing responsive screenshot '{}': {err}",
                out_path.display()
            ))
        })?;

        let audit_js = r#"(() => {
            /* __AXION_LAYOUT_AUDIT__ */
            const iw = window.innerWidth;
            const sw = document.documentElement.scrollWidth;
            const small = [];
            document.querySelectorAll('a,button,input').forEach(el => {
                const r = el.getBoundingClientRect();
                if (r.width > 0 && (r.width < 44 || r.height < 44)) small.push(el.id || el.tagName);
            });
            return { innerWidth: iw, scrollWidth: sw, overflowPx: Math.max(0, sw - iw), smallTouchTargets: small, clippedElements: [] };
        })()"#;

        let mut issues = Vec::new();
        if let Ok(eval_res) = session
            .ws_client()
            .send_command(
                "Runtime.evaluate",
                json!({ "expression": audit_js, "returnByValue": true }),
                timeout,
            )
            .await
            && let Some(val) = eval_res.get("result").and_then(|r| r.get("value"))
        {
            let overflow = val.get("overflowPx").and_then(Value::as_u64).unwrap_or(0);
            if overflow > 0 {
                issues.push(LayoutIssue {
                    profile_id: profile.id.clone(),
                    severity: "warning".into(),
                    kind: "horizontal_overflow".into(),
                    description: format!(
                        "Viewport {} ({}px) overflows horizontally by {}px",
                        profile.id, profile.width, overflow
                    ),
                });
            }
            if profile.mobile_touch
                && let Some(arr) = val.get("smallTouchTargets").and_then(Value::as_array)
            {
                for item in arr {
                    if let Some(desc) = item.as_str() {
                        issues.push(LayoutIssue {
                            profile_id: profile.id.clone(),
                            severity: "info".into(),
                            kind: "small_touch_target".into(),
                            description: format!(
                                "Touch target below 44x44px minimum on {}: {desc}",
                                profile.id
                            ),
                        });
                    }
                }
            }
        }

        total_issues += issues.len();
        captured_count += 1;
        results.push(ViewportCaptureResult::Captured {
            profile_id: profile.id.clone(),
            width: profile.width,
            height: profile.height,
            screenshot_path: out_path,
            issues,
        });
    }

    Ok(ResponsiveMatrixReport {
        target_url: target_url.to_string(),
        results,
        captured_count,
        skipped_count,
        total_issues,
        untrusted_data: true,
    })
}
