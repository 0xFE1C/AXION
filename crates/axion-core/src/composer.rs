//! Pure composer parser for `@` context mentions, `/` slash commands, and attachments
//! (`REQ-009-02`, `AC-009-02`, `NFR-009-02`). Zero I/O; runs directly in `axion-core`.

use serde::{Deserialize, Serialize};

/// Category of an `@` context reference parsed from composer input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MentionKind {
    File,
    Symbol,
    Workspace,
}

/// Structured `@` context mention extracted from the prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposerMention {
    pub kind: MentionKind,
    pub target: String,
    pub raw_token: String,
}

/// Structured leading `/` slash command extracted from the prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashCommand {
    pub name: String,
    pub argument: String,
}

/// File or image attachment bound to the composer prior to submission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentItem {
    pub path: String,
    pub display_name: String,
    pub mime_type: String,
}

/// Result of parsing raw composer input text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedComposerInput {
    pub slash_command: Option<SlashCommand>,
    pub mentions: Vec<ComposerMention>,
    pub prompt_body: String,
}

/// Built-in slash command catalog shown in composer suggestions (`AC-009-02`).
pub const SLASH_COMMANDS: &[(&str, &str)] = &[
    ("/compact", "Compact L1 context window now"),
    ("/model", "Switch active provider and model"),
    ("/mode", "Switch Standard / Agent Team / Autonomous mode"),
    ("/clear", "Start a clean session thread"),
    ("/export", "Export current session as portable JSON"),
    ("/help", "Show keyboard shortcuts and commands"),
];

/// Parses leading `/` slash commands and inline `@` context mentions cleanly.
#[must_use]
pub fn parse_composer_input(raw: &str) -> ParsedComposerInput {
    let trimmed = raw.trim();
    let mut slash_command = None;
    let body_after_slash = if let Some(rest) = trimmed.strip_prefix('/') {
        let mut parts = rest.splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("").trim();
        let arg = parts.next().unwrap_or("").trim();
        if !cmd.is_empty() {
            slash_command = Some(SlashCommand {
                name: format!("/{cmd}"),
                argument: arg.to_string(),
            });
            arg
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let mut mentions = Vec::new();
    for token in body_after_slash.split_whitespace() {
        let Some(after_at) = token.strip_prefix('@') else {
            continue;
        };
        let cleaned = after_at.trim_end_matches([',', '.', ';', ':', ')', ']']);
        if cleaned.is_empty() {
            continue;
        }
        let (kind, target) = if let Some(sym) = cleaned.strip_prefix("symbol:") {
            (MentionKind::Symbol, sym)
        } else if let Some(file) = cleaned.strip_prefix("file:") {
            (MentionKind::File, file)
        } else if cleaned.eq_ignore_ascii_case("workspace") {
            (MentionKind::Workspace, "workspace")
        } else {
            (MentionKind::File, cleaned)
        };
        if !target.is_empty() {
            mentions.push(ComposerMention {
                kind,
                target: target.to_string(),
                raw_token: format!("@{cleaned}"),
            });
        }
    }

    ParsedComposerInput {
        slash_command,
        mentions,
        prompt_body: body_after_slash.to_string(),
    }
}

/// Returns matching `/` slash command suggestions for live composer autocomplete (`AC-009-02`).
#[must_use]
pub fn suggest_slash_commands(input: &str) -> Vec<String> {
    let trimmed = input.trim_start();
    if !trimmed.starts_with('/') || trimmed.contains(' ') {
        return Vec::new();
    }
    let query = trimmed.to_ascii_lowercase();
    SLASH_COMMANDS
        .iter()
        .filter(|(cmd, _)| cmd.starts_with(&query))
        .map(|(cmd, desc)| format!("{cmd} — {desc}"))
        .collect()
}

/// Returns matching `@` context mention suggestions from workspace files/symbols (`AC-009-02`).
#[must_use]
pub fn suggest_context_mentions(input: &str, workspace_entries: &[String]) -> Vec<String> {
    let Some(last_token) = input.split_whitespace().last() else {
        return Vec::new();
    };
    let Some(query) = last_token.strip_prefix('@') else {
        return Vec::new();
    };
    let q_lower = query.to_ascii_lowercase();
    let mut out = Vec::new();
    if "workspace".starts_with(&q_lower) {
        out.push("@workspace".to_string());
    }
    for entry in workspace_entries {
        if q_lower.is_empty() || entry.to_ascii_lowercase().contains(&q_lower) {
            out.push(format!("@{entry}"));
            if out.len() >= 8 {
                break;
            }
        }
    }
    out
}

/// Infers a clean [`AttachmentItem`] from a dropped or picked local path.
#[must_use]
pub fn attachment_from_path(path: &str) -> AttachmentItem {
    let trimmed = path.trim();
    let display_name = trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string();
    let lower = display_name.to_ascii_lowercase();
    let mime_type = if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".json") {
        "application/json"
    } else {
        "text/plain"
    }
    .to_string();

    AttachmentItem {
        path: trimmed.to_string(),
        display_name,
        mime_type,
    }
}
