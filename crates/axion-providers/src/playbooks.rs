//! Provider Connection Playbooks Registry, Validator, Secret Scanner & Freshness Check
//! (`Feature 024`, `REQ-024-01`..`07`, `AC-024-01`..`07`, `NFR-024-01`..`04`, `ADR-0026`).
//!
//! Loads all 9 provider playbooks from `.specs/plan/providers/*.md`, ties them to the active
//! [`CapabilityFile`](crate::capability_file::CapabilityFile) revision (`NFR-024-04`), enforces
//! required sections, secret hygiene (`NFR-024-03`), and permanent ADR-0026 removal of L6/L7,
//! cookie capture, `localStorage` token capture, and `storageState` capture.

use crate::ProviderError;
use axion_core::permissions::redact_secrets;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};

/// Single row parsed from a playbook's `## 2. L0-L5 matrix` table (`REQ-024-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookMatrixRow {
    pub level: String,
    pub technique: String,
    pub status: String,
    pub exact_steps: String,
    pub credential_location: String,
    pub endpoint_protocol: String,
    pub verification: String,
    pub fallback: String,
}

/// Parsed, validated provider connection playbook ready for the Connection Center UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookDocument {
    pub file_name: String,
    pub provider_id: String,
    pub display_name: String,
    pub capability_revision: u64,
    pub release_blocking: bool,
    pub release_status_label: String,
    pub last_verified_date: String,
    pub matrix_rows: Vec<PlaybookMatrixRow>,
    pub instructions_summary: String,
    pub disclosure_summary: String,
    pub sources_access_date: Option<String>,
    pub sources: Vec<String>,
    pub raw_markdown: String,
}

/// Outcome of a bounded `< 60 s` playbook verification step (`NFR-024-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookVerificationResult {
    pub provider_id: String,
    pub ok: bool,
    pub timed_out: bool,
    pub elapsed_ms: u64,
    pub message: String,
    pub next_action: String,
}

/// Registry holding all loaded provider connection playbooks (`Feature 024`).
#[derive(Debug, Clone, Default)]
pub struct PlaybookRegistry {
    pub capability_revision: u64,
    pub playbooks: Vec<PlaybookDocument>,
}

impl PlaybookRegistry {
    /// Loads every `*.md` playbook (excluding `README.md`) from `providers_dir`.
    pub fn load_from_dir(
        providers_dir: &Path,
        capability_revision: u64,
    ) -> Result<Self, ProviderError> {
        let entries = std::fs::read_dir(providers_dir).map_err(|err| {
            ProviderError::InvalidConfig(format!(
                "failed to read playbooks directory '{}': {err}",
                providers_dir.display()
            ))
        })?;

        let mut paths = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("md")
                && path.file_name().and_then(|n| n.to_str()) != Some("README.md")
            {
                paths.push(path);
            }
        }
        paths.sort();

        let mut playbooks = Vec::with_capacity(paths.len());
        for path in paths {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown.md")
                .to_string();
            let raw = std::fs::read_to_string(&path).map_err(|err| {
                ProviderError::InvalidConfig(format!(
                    "failed to read playbook '{}': {err}",
                    path.display()
                ))
            })?;
            playbooks.push(parse_playbook_markdown(
                &file_name,
                &raw,
                capability_revision,
            ));
        }

        Ok(Self {
            capability_revision,
            playbooks,
        })
    }

    /// Looks up a parsed playbook by canonical `provider_id`.
    #[must_use]
    pub fn get(&self, provider_id: &str) -> Option<&PlaybookDocument> {
        self.playbooks
            .iter()
            .find(|p| p.provider_id.eq_ignore_ascii_case(provider_id))
    }

    /// Returns all release-blocking v1 providers according to the playbooks (`AC-024-05`).
    #[must_use]
    pub fn release_blocking_ids(&self) -> Vec<&str> {
        self.playbooks
            .iter()
            .filter(|p| p.release_blocking)
            .map(|p| p.provider_id.as_str())
            .collect()
    }
}

impl PlaybookDocument {
    /// Validates required sections and fields per `REQ-024-01`, `REQ-024-02`, and `AC-024-01`.
    pub fn validate_required_sections(&self) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();
        for heading in [
            "## 1. Products and accounts",
            "## 2. L0-L5 matrix",
            "## 3. Diagnostics checklist",
            "## 4. Disclosure and ToS",
            "## 5. Fixtures and tests",
            "## 6. Open unknowns",
            "## 7. Sources",
        ] {
            if !self.raw_markdown.contains(heading) {
                errs.push(format!("{}: missing heading '{heading}'", self.file_name));
            }
        }
        if self.matrix_rows.is_empty() {
            errs.push(format!("{}: empty L0-L5 matrix", self.file_name));
        }
        for row in &self.matrix_rows {
            if row.credential_location.is_empty()
                || row.verification.is_empty()
                || row.fallback.is_empty()
            {
                errs.push(format!(
                    "{}: incomplete matrix row for level '{}'",
                    self.file_name, row.level
                ));
            }
        }
        if self.last_verified_date.is_empty() {
            errs.push(format!("{}: missing last-verified date", self.file_name));
        }
        if self.disclosure_summary.is_empty() {
            errs.push(format!(
                "{}: empty Disclosure and ToS section",
                self.file_name
            ));
        }
        if self.sources.is_empty() {
            errs.push(format!("{}: missing primary sources", self.file_name));
        }
        if self.sources_access_date.is_none() {
            errs.push(format!(
                "{}: missing access date on Sources heading (REQ-024-02)",
                self.file_name
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }

    /// Scans the playbook text for any leaked credential, cookie, or token value (`AC-024-04`, `NFR-024-03`).
    #[must_use]
    pub fn scan_for_secrets(&self) -> Vec<String> {
        let mut findings = Vec::new();
        for (idx, line) in self.raw_markdown.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim();
            // Skip explicit redaction/exclusion footer lines.
            if trimmed.starts_with("No credential value, cookie") {
                continue;
            }
            for token in trimmed.split_whitespace() {
                let cleaned = token.trim_matches(|c: char| {
                    matches!(
                        c,
                        '`' | '"' | '\'' | '(' | ')' | ',' | '.' | ';' | ':' | '[' | ']'
                    )
                });
                // Ignore documented placeholder prefixes ending with ellipsis (`sk-ant-oat01-...`).
                if cleaned.ends_with("...") || cleaned.contains("...") {
                    continue;
                }
                let looks_like_key = (cleaned.starts_with("sk-") && cleaned.len() >= 24)
                    || (cleaned.starts_with("AIza") && cleaned.len() >= 24)
                    || (cleaned.starts_with("ghp_") && cleaned.len() >= 24)
                    || (cleaned.starts_with("eyJ")
                        && cleaned.matches('.').count() == 2
                        && cleaned.len() >= 40);
                if looks_like_key {
                    findings.push(format!(
                        "{}:{line_no}: suspected secret token detected",
                        self.file_name
                    ));
                }
            }
            let lower = trimmed.to_ascii_lowercase();
            if lower.contains("set-cookie:") || lower.contains("cookie: session") {
                findings.push(format!(
                    "{}:{line_no}: raw HTTP cookie header detected",
                    self.file_name
                ));
            }
        }
        findings
    }

    /// Verifies ADR-0026 compliance: zero L6/L7 rows and zero supported cookie/JWT/storageState
    /// capture or browser-transport steps (`AC-024-07`, `REQ-024-07`).
    #[must_use]
    pub fn scan_adr0026_compliance(&self) -> Vec<String> {
        let mut violations = Vec::new();
        for row in &self.matrix_rows {
            let lvl = row.level.trim().to_ascii_uppercase();
            if lvl == "L6" || lvl == "L7" {
                violations.push(format!(
                    "{}: contains permanently removed level {lvl}",
                    self.file_name
                ));
            }
            let row_lower = format!("{} {} {}", row.technique, row.status, row.exact_steps)
                .to_ascii_lowercase();
            let is_supported = !row_lower.contains("n/a")
                && !row_lower.contains("prohibited")
                && !row_lower.contains("excluded")
                && !row_lower.contains("removed");
            if is_supported
                && (row_lower.contains("cookie")
                    || row_lower.contains("storagestate")
                    || row_lower.contains("localstorage")
                    || row_lower.contains("web jwt")
                    || row_lower.contains("browser transport"))
            {
                violations.push(format!(
                    "{}: supported row {} references excluded ADR-0026 capture/transport",
                    self.file_name, row.level
                ));
            }
        }

        // Also scan non-exclusion lines in body (skipping section 7 source citations & exclusion banners).
        let mut in_sources = false;
        for (idx, line) in self.raw_markdown.lines().enumerate() {
            let line_no = idx + 1;
            if line.starts_with("## 7. Sources") {
                in_sources = true;
                continue;
            }
            if in_sources {
                continue;
            }
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("| l6 |") || lower.starts_with("| l7 |") {
                violations.push(format!("{}:{line_no}: forbidden L6/L7 row", self.file_name));
            }
            let mentions_excluded_tech = lower.contains("storagestate")
                || lower.contains("localstorage")
                || lower.contains("web jwt")
                || lower.contains("cookie capture")
                || lower.contains("browser transport");
            let is_disclaimer = lower.contains("excluded")
                || lower.contains("removed")
                || lower.contains("do not")
                || lower.contains("never")
                || lower.contains("prohibited")
                || lower.contains("no credential value");
            if mentions_excluded_tech && !is_disclaimer {
                violations.push(format!(
                    "{}:{line_no}: non-exclusion reference to ADR-0026 excluded capture/transport",
                    self.file_name
                ));
            }
        }
        violations
    }

    /// Checks whether `last_verified_date` (`YYYY-MM-DD`) is within `max_days` of `today_ymd` (`NFR-024-01`).
    #[must_use]
    pub fn is_fresh_within_days(&self, today_ymd: &str, max_days: i64) -> bool {
        let Some(verified_days) = parse_ymd_serial(&self.last_verified_date) else {
            return false;
        };
        let Some(today_days) = parse_ymd_serial(today_ymd) else {
            return false;
        };
        let age = today_days - verified_days;
        (0..=max_days).contains(&age)
    }
}

/// Runs a bounded verification probe against `verify_url` enforcing `NFR-024-02` (`< 60 s` or
/// explicit timeout with next ladder action).
pub async fn verify_playbook_endpoint_bounded(
    provider_id: &str,
    verify_url: &str,
    timeout: Duration,
) -> PlaybookVerificationResult {
    let bounded = timeout.min(Duration::from_secs(60));
    let started = Instant::now();
    let client = reqwest::Client::new();
    match tokio::time::timeout(bounded, client.get(verify_url).send()).await {
        Ok(Ok(resp)) if resp.status().is_success() => PlaybookVerificationResult {
            provider_id: provider_id.to_string(),
            ok: true,
            timed_out: false,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: format!(
                "Playbook endpoint verified (HTTP {}).",
                resp.status().as_u16()
            ),
            next_action: "Ready for turns.".into(),
        },
        Ok(Ok(resp)) => PlaybookVerificationResult {
            provider_id: provider_id.to_string(),
            ok: false,
            timed_out: false,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: format!("Verification returned HTTP {}.", resp.status().as_u16()),
            next_action:
                "Run 7-step diagnostics and try the next ladder level (or L2 Manual Capture)."
                    .into(),
        },
        Ok(Err(err)) => PlaybookVerificationResult {
            provider_id: provider_id.to_string(),
            ok: false,
            timed_out: false,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: format!(
                "Verification request error: {}",
                redact_secrets(&err.to_string())
            ),
            next_action: "Check network or fall back to next ladder level / local Ollama.".into(),
        },
        Err(_) => PlaybookVerificationResult {
            provider_id: provider_id.to_string(),
            ok: false,
            timed_out: true,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            message: format!(
                "Playbook verification timed out after {} ms (NFR-024-02 limit).",
                bounded.as_millis()
            ),
            next_action: "Try next ladder level, save-and-retry, or switch to local Ollama.".into(),
        },
    }
}

fn parse_playbook_markdown(
    file_name: &str,
    raw: &str,
    capability_revision: u64,
) -> PlaybookDocument {
    let provider_id = canonical_provider_id(file_name);
    let display_name = raw
        .lines()
        .find_map(|l| {
            l.strip_prefix("# Provider Playbook — ")
                .or_else(|| l.strip_prefix("# "))
        })
        .map(str::trim)
        .unwrap_or(&provider_id)
        .to_string();

    let status_line = raw
        .lines()
        .find(|l| l.starts_with("Status:"))
        .unwrap_or_default();

    let last_verified_date = extract_ymd_after(status_line, "Last verified:").unwrap_or_default();

    let release_lower = status_line.to_ascii_lowercase();
    let release_blocking =
        release_lower.contains("release-blocking v1") || release_lower.contains("local runtime");
    let release_status_label = if release_lower.contains("not release-blocking") {
        "Supported (non-blocking v1)".to_string()
    } else if release_lower.contains("release-blocking v1") {
        "Release-blocking (v1)".to_string()
    } else if release_lower.contains("local runtime") {
        "Release-blocking (local runtime)".to_string()
    } else if release_lower.contains("deferred") {
        "Deferred (Custom Adapter)".to_string()
    } else {
        "Tolerated (non-blocking)".to_string()
    };

    let matrix_rows = parse_matrix_rows(raw);
    let instructions_summary = build_instructions_summary(raw, &matrix_rows);
    let disclosure_summary = extract_section_bullets(raw, "## 4. Disclosure and ToS").join(" ");
    let sources_heading = raw
        .lines()
        .find(|l| l.starts_with("## 7. Sources"))
        .unwrap_or_default();
    let sources_access_date = extract_ymd_after(sources_heading, "accessed");
    let sources = extract_section_bullets(raw, "## 7. Sources");

    PlaybookDocument {
        file_name: file_name.to_string(),
        provider_id,
        display_name,
        capability_revision,
        release_blocking,
        release_status_label,
        last_verified_date,
        matrix_rows,
        instructions_summary,
        disclosure_summary,
        sources_access_date,
        sources,
        raw_markdown: raw.to_string(),
    }
}

fn canonical_provider_id(file_name: &str) -> String {
    match file_name.trim_end_matches(".md") {
        "openai-chatgpt" => "openai".into(),
        "anthropic-claude" => "anthropic".into(),
        "google-gemini-antigravity" => "gemini".into(),
        "github-copilot" => "copilot".into(),
        "kimi-moonshot" => "kimi".into(),
        "zai-glm" => "zai".into(),
        other => other.to_string(),
    }
}

fn extract_ymd_after(haystack: &str, marker: &str) -> Option<String> {
    let idx = haystack.find(marker)?;
    let tail = haystack[idx + marker.len()..].trim_start();
    let bytes = tail.as_bytes();
    if bytes.len() >= 10
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Some(tail[0..10].to_string());
    }
    None
}

fn parse_matrix_rows(raw: &str) -> Vec<PlaybookMatrixRow> {
    let mut rows = Vec::new();
    let mut in_matrix = false;
    for line in raw.lines() {
        if line.starts_with("## 2. L0-L5 matrix") {
            in_matrix = true;
            continue;
        }
        if in_matrix && line.starts_with("## ") {
            break;
        }
        if !in_matrix || !line.trim_start().starts_with('|') {
            continue;
        }
        let cols: Vec<String> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_string())
            .collect();
        if cols.len() < 8 {
            continue;
        }
        if cols[0].eq_ignore_ascii_case("Level") || cols[0].starts_with("---") {
            continue;
        }
        rows.push(PlaybookMatrixRow {
            level: cols[0].clone(),
            technique: cols[1].clone(),
            status: cols[2].clone(),
            exact_steps: cols[3].clone(),
            credential_location: cols[4].clone(),
            endpoint_protocol: cols[5].clone(),
            verification: cols[6].clone(),
            fallback: cols[7].clone(),
        });
    }
    rows
}

fn extract_section_bullets(raw: &str, heading_prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in raw.lines() {
        if line.starts_with(heading_prefix) {
            in_section = true;
            continue;
        }
        if in_section && (line.starts_with("## ") || line.trim() == "---") {
            break;
        }
        if !in_section {
            continue;
        }
        let trimmed = line.trim();
        if let Some(item) = trimmed.strip_prefix("- ") {
            out.push(item.trim().to_string());
        }
    }
    out
}

fn build_instructions_summary(raw: &str, rows: &[PlaybookMatrixRow]) -> String {
    let mut steps = Vec::new();
    let mut in_how = false;
    for line in raw.lines() {
        if line.starts_with("### How to connect") || line.starts_with("### Antigravity specifics") {
            in_how = true;
            continue;
        }
        if in_how && line.starts_with('#') {
            break;
        }
        if in_how {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                steps.push(trimmed.to_string());
            }
        }
    }
    if !steps.is_empty() {
        return steps
            .into_iter()
            .take(3)
            .map(|s| s.replace("**", "").replace('`', ""))
            .collect::<Vec<_>>()
            .join("\n");
    }
    rows.iter()
        .find(|r| r.status.to_ascii_lowercase().contains("official"))
        .or_else(|| rows.first())
        .map(|r| format!("{} ({}): {}", r.level, r.technique, r.exact_steps))
        .unwrap_or_else(|| "Configure via Guided Manual Capture (L2) or Wire It Yourself.".into())
}

fn parse_ymd_serial(ymd: &str) -> Option<i64> {
    let parts: Vec<&str> = ymd.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant civil-from-days inverse for exact Gregorian day difference.
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}
