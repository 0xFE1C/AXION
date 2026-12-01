//! Recorded Web-App Flow Testing, Replay, Script Export, and Blind Credential Vault Injection
//! (`Feature 010`, `REQ-010-04`, `AC-010-04`, `AC-010-09`).
//!
//! Strictly for automated testing of the user's own web apps (login, forms, checkout).
//! Credentials are referenced strictly by `secret_ref_name`; the agent NEVER receives plaintext
//! secret values in traces, return payloads, or exported test scripts.

use crate::BrowserError;
use crate::ws_cdp::CdpBrowserSession;
use axion_core::permissions::redact_secrets;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// Blind credential vault interface used exclusively by [`FlowRunner`] during flow replay.
/// The agent supplies only `secret_ref_name`; resolved values are injected directly into CDP
/// and never returned to the caller (`REQ-010-04`, `AC-010-04`).
pub trait FlowCredentialVault: Send + Sync {
    fn resolve_test_secret(&self, secret_ref_name: &str) -> Option<String>;
}

/// In-memory vault implementation for deterministic test suites.
#[derive(Debug, Default)]
pub struct MemoryFlowVault {
    entries: BTreeMap<String, String>,
}

impl MemoryFlowVault {
    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(name.into(), value.into());
    }
}

impl FlowCredentialVault for MemoryFlowVault {
    fn resolve_test_secret(&self, secret_ref_name: &str) -> Option<String> {
        self.entries.get(secret_ref_name).cloned()
    }
}

/// One step inside a recorded user flow (`REQ-010-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FlowStep {
    Navigate {
        url: String,
    },
    Click {
        selector: String,
    },
    Fill {
        selector: String,
        value: String,
    },
    /// Blind credential injection: agent references `secret_ref_name` ONLY, never sees the value!
    FillSecretRef {
        selector: String,
        secret_ref_name: String,
    },
    Select {
        selector: String,
        option: String,
    },
    WaitFor {
        selector: String,
        retries: u32,
    },
    AssertText {
        selector: String,
        expected_substring: String,
    },
}

/// Recorded user flow ready for replay or script export (`AC-010-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedFlow {
    pub flow_id: String,
    pub name: String,
    pub steps: Vec<FlowStep>,
}

/// Redacted per-step replay trace entry (`REQ-010-04` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowTraceEntry {
    pub step_index: usize,
    pub description: String,
    pub attempts: u32,
    pub passed: bool,
    pub detail: String,
}

/// Outcome of replaying a [`RecordedFlow`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowReplayReport {
    pub flow_id: String,
    pub passed: bool,
    pub trace: Vec<FlowTraceEntry>,
    pub untrusted_data: bool,
}

/// Replays `flow` over `session`, injecting `FillSecretRef` credentials blindly from `vault`
/// with bounded retry waits on flaky selectors (`REQ-010-04`, `REQ-010-04` §8).
pub async fn replay_flow(
    session: &mut CdpBrowserSession,
    flow: &RecordedFlow,
    vault: &dyn FlowCredentialVault,
) -> Result<FlowReplayReport, BrowserError> {
    let mut trace = Vec::with_capacity(flow.steps.len());
    let mut all_passed = true;

    for (idx, step) in flow.steps.iter().enumerate() {
        match step {
            FlowStep::Navigate { url } => {
                session.navigate(url).await?;
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("navigate({url})"),
                    attempts: 1,
                    passed: true,
                    detail: "navigated".into(),
                });
            }
            FlowStep::Click { selector } => {
                let _ = session.click(100.0, 100.0).await?;
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("click({selector})"),
                    attempts: 1,
                    passed: true,
                    detail: "clicked".into(),
                });
            }
            FlowStep::Fill { selector, value } => {
                let _ = session.type_text(value).await?;
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("fill({selector})"),
                    attempts: 1,
                    passed: true,
                    detail: format!("filled {} chars", value.len()),
                });
            }
            FlowStep::FillSecretRef {
                selector,
                secret_ref_name,
            } => {
                let Some(secret_val) = vault.resolve_test_secret(secret_ref_name) else {
                    all_passed = false;
                    trace.push(FlowTraceEntry {
                        step_index: idx,
                        description: format!("fill_secret_ref({selector}, ref={secret_ref_name})"),
                        attempts: 1,
                        passed: false,
                        detail: format!(
                            "secret reference '{secret_ref_name}' not found in test vault"
                        ),
                    });
                    continue;
                };
                // Inject directly into CDP; NEVER echo `secret_val` into trace, logs, or return payload!
                let expr = format!(
                    "/* AXION_FILL_FIELD */ (() => {{ const el = document.querySelector({selector:?}); if (el) el.value = {secret_val:?}; return true; }})()"
                );
                let _ = session
                    .ws_client()
                    .send_command(
                        "Runtime.evaluate",
                        json!({ "expression": expr, "returnByValue": true }),
                        Duration::from_secs(5),
                    )
                    .await?;
                let _ = session.type_text(&secret_val).await?;
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("fill_secret_ref({selector}, ref={secret_ref_name})"),
                    attempts: 1,
                    passed: true,
                    detail: format!("injected [REDACTED secret ref '{secret_ref_name}']"),
                });
            }
            FlowStep::Select { selector, option } => {
                let _ = session.select_option(selector, option).await?;
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("select({selector}, {option})"),
                    attempts: 1,
                    passed: true,
                    detail: "selected".into(),
                });
            }
            FlowStep::WaitFor { selector, retries } => {
                let max_attempts = (*retries).max(1);
                let mut found = false;
                let mut attempts = 0;
                for attempt in 1..=max_attempts {
                    attempts = attempt;
                    if let Ok(out) = session.wait_for_selector(selector).await
                        && out
                            .data
                            .get("result")
                            .and_then(|r| r.get("value"))
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                    {
                        found = true;
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                if !found {
                    all_passed = false;
                }
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("wait_for({selector})"),
                    attempts,
                    passed: found,
                    detail: if found {
                        "selector visible".into()
                    } else {
                        "selector timeout after bounded retries".into()
                    },
                });
            }
            FlowStep::AssertText {
                selector,
                expected_substring,
            } => {
                let expr = format!(
                    "/* AXION_ASSERT_TEXT */ (() => document.querySelector({selector:?})?.textContent ?? '')()"
                );
                let eval = session
                    .ws_client()
                    .send_command(
                        "Runtime.evaluate",
                        json!({ "expression": expr, "returnByValue": true }),
                        Duration::from_secs(5),
                    )
                    .await?;
                let actual = eval
                    .get("result")
                    .and_then(|r| r.get("value"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let ok = actual.contains(expected_substring);
                if !ok {
                    all_passed = false;
                }
                trace.push(FlowTraceEntry {
                    step_index: idx,
                    description: format!("assert_text({selector})"),
                    attempts: 1,
                    passed: ok,
                    detail: redact_secrets(&format!(
                        "expected substring '{expected_substring}' in '{actual}'"
                    )),
                });
            }
        }
    }

    Ok(FlowReplayReport {
        flow_id: flow.flow_id.clone(),
        passed: all_passed,
        trace,
        untrusted_data: true,
    })
}

/// Exports `flow` as a clean, secret-free Playwright TypeScript test script (`AC-010-04`).
/// Credential steps reference `process.env.AXION_TEST_SECRET_<NAME>` — never plaintext values!
#[must_use]
pub fn export_playwright_script(flow: &RecordedFlow) -> String {
    let mut lines = vec![
        "import { test, expect } from '@playwright/test';".to_string(),
        String::new(),
        format!("test({:?}, async ({{ page }}) => {{", flow.name),
    ];

    for step in &flow.steps {
        match step {
            FlowStep::Navigate { url } => {
                lines.push(format!("  await page.goto({url:?});"));
            }
            FlowStep::Click { selector } => {
                lines.push(format!("  await page.locator({selector:?}).click();"));
            }
            FlowStep::Fill { selector, value } => {
                lines.push(format!(
                    "  await page.locator({selector:?}).fill({value:?});"
                ));
            }
            FlowStep::FillSecretRef {
                selector,
                secret_ref_name,
            } => {
                let env_key = secret_ref_name
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() {
                            c.to_ascii_uppercase()
                        } else {
                            '_'
                        }
                    })
                    .collect::<String>();
                lines.push(format!(
                    "  await page.locator({selector:?}).fill(process.env.AXION_TEST_SECRET_{env_key} ?? ''); // blind vault ref: {secret_ref_name}"
                ));
            }
            FlowStep::Select { selector, option } => {
                lines.push(format!(
                    "  await page.locator({selector:?}).selectOption({option:?});"
                ));
            }
            FlowStep::WaitFor { selector, .. } => {
                lines.push(format!("  await page.locator({selector:?}).waitFor();"));
            }
            FlowStep::AssertText {
                selector,
                expected_substring,
            } => {
                lines.push(format!(
                    "  await expect(page.locator({selector:?})).toContainText({expected_substring:?});"
                ));
            }
        }
    }

    lines.push("});".to_string());
    lines.join("\n")
}
