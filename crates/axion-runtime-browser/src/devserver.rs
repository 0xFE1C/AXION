//! Local Dev-Server URL Detection & File-Change Auto-Refresh (`Feature 010`, `REQ-010-07`, `AC-010-07`).

use crate::BrowserError;
use crate::ws_cdp::CdpBrowserSession;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Outcome of scanning a project run command's output for a local dev-server URL (`REQ-010-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DevServerDetection {
    Detected {
        url: String,
        framework_hint: String,
    },
    /// `REQ-010-07` §8 fallback: offer manual URL entry and Refresh button.
    ManualFallback {
        reason: String,
        suggested_url: String,
    },
}

/// Strips ANSI terminal escape codes and detects the first local dev-server URL
/// (`http://localhost:<port>` or `http://127.0.0.1:<port>`) emitted by Vite, Next.js,
/// Trunk, Webpack, Cargo, or Python servers (`AC-010-07`).
#[must_use]
pub fn detect_dev_server_url(stdout_or_stderr: &str) -> DevServerDetection {
    let clean = strip_ansi_codes(stdout_or_stderr);
    let lower = clean.to_ascii_lowercase();
    let framework_hint = if lower.contains("vite") {
        "vite"
    } else if lower.contains("next.js") || lower.contains("next dev") {
        "nextjs"
    } else if lower.contains("trunk") {
        "trunk"
    } else if lower.contains("webpack") {
        "webpack"
    } else {
        "local-dev-server"
    };

    for token in clean.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | '(' | ')' | '[' | ']' | ',' | ';' | '>' | '<'
            )
        });
        let candidate = trimmed.trim_end_matches('.');
        if let Some(normalized) = normalize_local_url(candidate) {
            return DevServerDetection::Detected {
                url: normalized,
                framework_hint: framework_hint.to_string(),
            };
        }
    }

    DevServerDetection::ManualFallback {
        reason: "No local dev-server URL detected in command output; enter a URL manually or click Refresh.".into(),
        suggested_url: "http://127.0.0.1:5173".into(),
    }
}

/// Watches a set of workspace files via `blake3` content hashes and triggers CDP `Page.reload`
/// whenever any watched file changes (`AC-010-07`).
#[derive(Debug, Default)]
pub struct WorkspaceReloadWatcher {
    snapshots: BTreeMap<PathBuf, [u8; 32]>,
}

impl WorkspaceReloadWatcher {
    /// Captures initial `blake3` digests for all `paths`.
    pub fn watch_files(paths: &[PathBuf]) -> Result<Self, BrowserError> {
        let mut snapshots = BTreeMap::new();
        for path in paths {
            snapshots.insert(path.clone(), hash_file(path)?);
        }
        Ok(Self { snapshots })
    }

    /// Checks whether any watched file changed since last poll and refreshes `session` via CDP if so.
    pub async fn poll_and_refresh_if_changed(
        &mut self,
        session: &mut CdpBrowserSession,
    ) -> Result<Vec<PathBuf>, BrowserError> {
        let mut changed = Vec::new();
        for (path, old_hash) in &mut self.snapshots {
            if let Ok(new_hash) = hash_file(path)
                && new_hash != *old_hash
            {
                *old_hash = new_hash;
                changed.push(path.clone());
            }
        }
        if !changed.is_empty() {
            let _ = session.reload().await?;
        }
        Ok(changed)
    }
}

fn hash_file(path: &Path) -> Result<[u8; 32], BrowserError> {
    let bytes = std::fs::read(path).map_err(|err| {
        BrowserError::Composite(format!(
            "failed reading watched file '{}': {err}",
            path.display()
        ))
    })?;
    Ok(*blake3::hash(&bytes).as_bytes())
}

fn normalize_local_url(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }
    let after_scheme = raw.split_once("://")?.1;
    let host_port = after_scheme.split('/').next()?;
    let host = host_port.split(':').next()?.to_ascii_lowercase();
    if matches!(
        host.as_str(),
        "localhost" | "127.0.0.1" | "0.0.0.0" | "[::1]"
    ) {
        let normalized = if host == "0.0.0.0" {
            raw.replacen("0.0.0.0", "127.0.0.1", 1)
        } else {
            raw.to_string()
        };
        return Some(normalized);
    }
    None
}

fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            let _ = chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
