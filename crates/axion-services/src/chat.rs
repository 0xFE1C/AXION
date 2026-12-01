//! Event-sourced multi-provider chat controller (`M1 Chat Core`, `Feature 004` + `Feature 009`).
//!
//! Coordinates `AxionStore` (`redb` ACID event log + per-session UI state) with `AiGateway`
//! across OpenAI Responses, OpenAI Chat Completions, Anthropic Messages, Google Gemini Native,
//! and local Ollama endpoints so users can chat across three+ providers in one session and
//! restore the full transcript, token/cost meter, and right-dock state cleanly across restarts.

use crate::ServiceError;
use axion_providers::accounting::{CostEstimate, SessionUsageMeter};
use axion_providers::capabilities::resolve_model_capabilities;
use axion_providers::gateway::AiGateway;
use axion_providers::handoff::{LossyConversion, adapt_messages_for_target};
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint, ToolSpec, UsageMetrics,
};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, IdBytes, ReasoningEffort, SessionRecord,
    SessionUiStateRecord,
};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

/// UI-ready transcript row projected purely from persisted `redb` episodic events (`ADR-0004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedTimelineRow {
    pub entry_id: String,
    /// `"text" | "reasoning" | "tool_call" | "diff" | "approval" | "artifact" | "error"`
    pub entry_kind: String,
    pub author_role: String,
    pub title: String,
    pub body: String,
    pub status: String,
    pub savepoint_id: String,
    pub expanded: bool,
}

/// Completed multi-provider turn summary persisted to `redb`.
#[derive(Debug, Clone)]
pub struct ChatTurnOutput {
    pub session_id: IdBytes,
    pub user_event_seq: u64,
    pub assistant_event_seq: u64,
    pub provider_id: String,
    pub model_id: String,
    pub reasoning_text: String,
    pub assistant_text: String,
    pub tool_calls: Vec<(String, String, String)>,
    pub usage: UsageMetrics,
    pub cost: CostEstimate,
    pub lossy_conversions: Vec<LossyConversion>,
    pub stop_reason: String,
}

/// Complete session snapshot restored after restarting AXION (`AC-009-05`, M1 exit).
#[derive(Debug, Clone)]
pub struct RestoredSessionState {
    pub session: SessionRecord,
    pub events: Vec<EpisodicEventRecord>,
    pub timeline_rows: Vec<ProjectedTimelineRow>,
    pub ui_state: SessionUiStateRecord,
    pub usage_meter: SessionUsageMeter,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
}

fn session_usage_meta_key(session_id: IdBytes) -> String {
    let mut hex = String::with_capacity(32);
    for b in session_id {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    format!("session_usage:{hex}")
}

/// Stateless coordinator driving event-sourced chat turns and per-session dock state.
pub struct ChatSessionController;

impl ChatSessionController {
    /// Appends a user turn, streams from `endpoint` via `gateway`, invokes `on_delta` for each
    /// canonical stream event, persists the assistant/tool events and usage meter to `redb`, and
    /// updates session provider/model routing without rebuilding the transcript.
    #[allow(clippy::too_many_arguments)]
    pub async fn send_turn_with_gateway<F>(
        store: &AxionStore,
        gateway: &AiGateway,
        session_id: IdBytes,
        endpoint: &ProviderEndpoint,
        model_id: &str,
        prompt_text: &str,
        attachments: Vec<String>,
        tools: Vec<ToolSpec>,
        reasoning_effort: ReasoningEffort,
        mut on_delta: F,
    ) -> Result<ChatTurnOutput, ServiceError>
    where
        F: FnMut(&CanonicalStreamEvent),
    {
        let mut session = store.get_session(session_id)?.ok_or_else(|| {
            ServiceError::CompactionFailed("session not found for chat turn".to_string())
        })?;

        let user_seq = store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: prompt_text.to_string(),
                attachments,
            },
            token_estimate: u32::try_from(prompt_text.len().div_ceil(4)).unwrap_or(1),
            git_ref: None,
            artifact_path: None,
        })?;

        let all_events = store.list_events(session_id, 0, usize::MAX)?;
        let canonical_history = events_to_canonical_messages(&all_events);
        let target_caps = resolve_model_capabilities(model_id, None);
        let handoff =
            adapt_messages_for_target(&canonical_history, &endpoint.provider_id, &target_caps);

        let req = CanonicalRequest {
            provider_id: endpoint.provider_id.clone(),
            model_id: model_id.to_string(),
            system_prompt: Some("You are AXION, a local-first AI workbench.".to_string()),
            system_cache_control: target_caps.caching,
            previous_response_id: None,
            messages: handoff.adapted_messages,
            tools,
            reasoning_effort,
            reasoning_budget_tokens: None,
            max_output_tokens: Some(1024),
            temperature: Some(0.2),
            stream: true,
            background: false,
        };

        let (tx, mut rx) = mpsc::channel(64);
        let stream_res = gateway.stream_request(endpoint, &req, tx).await;
        if let Err(err) = stream_res {
            let _ = store.append_event(EpisodicEventRecord {
                session_id,
                seq: 0,
                timestamp_ms: now_ms(),
                kind: EpisodicEventKind::SystemNotice {
                    code: err.code().to_string(),
                    message: err.to_string(),
                },
                token_estimate: 16,
                git_ref: None,
                artifact_path: None,
            });
            return Err(ServiceError::Provider(err));
        }

        let mut reasoning_text = String::new();
        let mut assistant_text = String::new();
        let mut tool_calls: Vec<(usize, String, String, String)> = Vec::new();
        let mut usage = UsageMetrics::default();
        let mut stop_reason = String::from("stop");

        while let Some(item) = rx.recv().await {
            let ev = item?;
            on_delta(&ev);
            match ev {
                CanonicalStreamEvent::ReasoningDelta(r) => reasoning_text.push_str(&r),
                CanonicalStreamEvent::TextDelta(t) => assistant_text.push_str(&t),
                CanonicalStreamEvent::ToolCallStart {
                    index,
                    tool_call_id,
                    tool_name,
                } => tool_calls.push((index, tool_call_id, tool_name, String::new())),
                CanonicalStreamEvent::ToolCallArgsDelta {
                    index,
                    arguments_delta,
                } => {
                    if let Some(entry) = tool_calls.iter_mut().find(|c| c.0 == index) {
                        entry.3.push_str(&arguments_delta);
                    }
                }
                CanonicalStreamEvent::Usage(u) => usage = u,
                CanonicalStreamEvent::Completed { stop_reason: sr } => stop_reason = sr,
                CanonicalStreamEvent::ResponseId(_)
                | CanonicalStreamEvent::ThinkingSignature(_) => {}
            }
        }

        let assistant_seq = store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::AssistantMessage {
                text: assistant_text.clone(),
                reasoning_summary: if reasoning_text.is_empty() {
                    None
                } else {
                    Some(reasoning_text.clone())
                },
                model_id: format!("{}/{model_id}", endpoint.provider_id),
            },
            token_estimate: usage.output_tokens.max(1),
            git_ref: None,
            artifact_path: None,
        })?;

        let finalized_tools: Vec<(String, String, String)> = tool_calls
            .into_iter()
            .map(|(_, id, name, args)| (id, name, args))
            .collect();
        for (call_id, tool_name, args_json) in &finalized_tools {
            let _ = store.append_event(EpisodicEventRecord {
                session_id,
                seq: 0,
                timestamp_ms: now_ms(),
                kind: EpisodicEventKind::ToolInvocation {
                    call_id: call_id.clone(),
                    tool_name: tool_name.clone(),
                    args_json: args_json.clone(),
                },
                token_estimate: 16,
                git_ref: None,
                artifact_path: None,
            })?;
        }

        let usage_key = session_usage_meta_key(session_id);
        let mut meter = store
            .get_meta::<SessionUsageMeter>(&usage_key)?
            .unwrap_or_default();
        let cost = meter.record_turn(
            endpoint.provider_id.clone(),
            model_id.to_string(),
            usage.clone(),
            target_caps.pricing.as_ref(),
        );
        store.put_meta(&usage_key, &meter)?;

        session.active_provider_id = endpoint.provider_id.clone();
        session.active_model_id = model_id.to_string();
        session.reasoning_effort = reasoning_effort;
        session.last_event_seq = assistant_seq;
        session.updated_at_ms = now_ms();
        store.upsert_session(&session)?;

        Ok(ChatTurnOutput {
            session_id,
            user_event_seq: user_seq,
            assistant_event_seq: assistant_seq,
            provider_id: endpoint.provider_id.clone(),
            model_id: model_id.to_string(),
            reasoning_text,
            assistant_text,
            tool_calls: finalized_tools,
            usage,
            cost,
            lossy_conversions: handoff.conversions,
            stop_reason,
        })
    }

    /// Saves normalized per-session right-dock and scroll state in `redb` (`AC-009-03`, `AC-009-05`).
    pub fn save_ui_state(
        store: &AxionStore,
        session_id: IdBytes,
        active_dock_tab: &str,
        dock_width_px: u32,
        dock_open: bool,
        scroll_at_bottom: bool,
        scroll_offset_px: i32,
    ) -> Result<SessionUiStateRecord, ServiceError> {
        let state = SessionUiStateRecord {
            session_id,
            active_dock_tab: active_dock_tab.to_string(),
            dock_width_px,
            dock_open,
            scroll_at_bottom,
            scroll_offset_px,
            updated_at_ms: now_ms(),
        }
        .normalized();
        store.save_session_ui_state(&state)?;
        Ok(state)
    }

    /// Restores a complete persisted session (metadata, event-sourced transcript, usage totals,
    /// and right-dock state) after restart (`AC-009-05`, M1 exit).
    pub fn restore_session(
        store: &AxionStore,
        session_id: IdBytes,
    ) -> Result<RestoredSessionState, ServiceError> {
        let session = store.get_session(session_id)?.ok_or_else(|| {
            ServiceError::CompactionFailed("persisted session not found".to_string())
        })?;
        let events = store.list_events(session_id, 0, usize::MAX)?;
        let ui_state = store
            .get_session_ui_state(session_id)?
            .unwrap_or_else(|| SessionUiStateRecord::default_for(session_id, now_ms()));
        let usage_key = session_usage_meta_key(session_id);
        let usage_meter = store
            .get_meta::<SessionUsageMeter>(&usage_key)?
            .unwrap_or_default();
        let total_input_tokens = usage_meter.total_input_tokens;
        let total_output_tokens = usage_meter.total_output_tokens;
        let timeline_rows = project_events_to_timeline(&events);

        Ok(RestoredSessionState {
            session,
            events,
            timeline_rows,
            ui_state,
            usage_meter,
            total_input_tokens,
            total_output_tokens,
        })
    }
}

/// Projects persisted `redb` episodic events into UI transcript rows covering all 7 event kinds.
#[must_use]
pub fn project_events_to_timeline(events: &[EpisodicEventRecord]) -> Vec<ProjectedTimelineRow> {
    let mut rows = Vec::with_capacity(events.len());
    for ev in events {
        match &ev.kind {
            EpisodicEventKind::UserMessage { text, .. } => {
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: "text".to_string(),
                    author_role: "user".to_string(),
                    title: "Operator".to_string(),
                    body: text.clone(),
                    status: "done".to_string(),
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::AssistantMessage {
                text,
                reasoning_summary,
                model_id,
            } => {
                if let Some(thinking) = reasoning_summary
                    && !thinking.trim().is_empty()
                {
                    rows.push(ProjectedTimelineRow {
                        entry_id: format!("ev-{}-thinking", ev.seq),
                        entry_kind: "reasoning".to_string(),
                        author_role: "architect".to_string(),
                        title: model_id.clone(),
                        body: thinking.clone(),
                        status: "done".to_string(),
                        savepoint_id: String::new(),
                        expanded: false,
                    });
                }
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: "text".to_string(),
                    author_role: "implementer".to_string(),
                    title: model_id.clone(),
                    body: text.clone(),
                    status: "done".to_string(),
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::ToolInvocation {
                tool_name,
                args_json,
                ..
            } => {
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: "tool_call".to_string(),
                    author_role: "implementer".to_string(),
                    title: tool_name.clone(),
                    body: args_json.clone(),
                    status: "done".to_string(),
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::ToolResult {
                tool_name,
                ok,
                output_json,
                ..
            } => {
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: if *ok {
                        "tool_call".to_string()
                    } else {
                        "error".to_string()
                    },
                    author_role: "qa_verifier".to_string(),
                    title: format!("{tool_name} result"),
                    body: output_json.clone(),
                    status: if *ok {
                        "done".to_string()
                    } else {
                        "error".to_string()
                    },
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::ApprovalEvent { decision, .. } => {
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: "approval".to_string(),
                    author_role: "qa_verifier".to_string(),
                    title: "HITL Approval".to_string(),
                    body: decision.clone(),
                    status: "done".to_string(),
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::SystemNotice { code, message } => {
                let is_err = code.contains("ERR");
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: if is_err {
                        "error".to_string()
                    } else {
                        "artifact".to_string()
                    },
                    author_role: "researcher".to_string(),
                    title: code.clone(),
                    body: message.clone(),
                    status: if is_err {
                        "error".to_string()
                    } else {
                        "done".to_string()
                    },
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::CompactionMarker {
                generation,
                compacted_up_to_seq,
                ..
            } => {
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: "artifact".to_string(),
                    author_role: "architect".to_string(),
                    title: format!("Compaction Checkpoint #{generation}"),
                    body: format!("Compacted lossless history through seq #{compacted_up_to_seq}"),
                    status: "done".to_string(),
                    savepoint_id: String::new(),
                    expanded: false,
                });
            }
            EpisodicEventKind::SavepointCreated {
                savepoint_id,
                reason,
            }
            | EpisodicEventKind::SavepointRestored {
                savepoint_id,
                reason,
            } => {
                rows.push(ProjectedTimelineRow {
                    entry_id: format!("ev-{}", ev.seq),
                    entry_kind: "diff".to_string(),
                    author_role: "implementer".to_string(),
                    title: reason.clone(),
                    body: format!("Savepoint event ({reason})"),
                    status: "done".to_string(),
                    savepoint_id: format!("{:02x}{:02x}", savepoint_id[0], savepoint_id[1]),
                    expanded: false,
                });
            }
        }
    }
    rows
}

fn events_to_canonical_messages(events: &[EpisodicEventRecord]) -> Vec<CanonicalMessage> {
    let mut out = Vec::new();
    for ev in events {
        match &ev.kind {
            EpisodicEventKind::UserMessage { text, .. } => {
                out.push(CanonicalMessage {
                    role: MessageRole::User,
                    parts: vec![ContentPart::Text { text: text.clone() }],
                    cache_breakpoint: false,
                });
            }
            EpisodicEventKind::AssistantMessage {
                text,
                reasoning_summary,
                ..
            } => {
                let mut parts = Vec::new();
                if let Some(thinking) = reasoning_summary {
                    parts.push(ContentPart::Thinking {
                        text: thinking.clone(),
                        signature: None,
                    });
                }
                if !text.is_empty() {
                    parts.push(ContentPart::Text { text: text.clone() });
                }
                if !parts.is_empty() {
                    out.push(CanonicalMessage {
                        role: MessageRole::Assistant,
                        parts,
                        cache_breakpoint: false,
                    });
                }
            }
            EpisodicEventKind::ToolInvocation {
                call_id,
                tool_name,
                args_json,
            } => {
                out.push(CanonicalMessage {
                    role: MessageRole::Assistant,
                    parts: vec![ContentPart::ToolCall {
                        tool_call_id: call_id.clone(),
                        tool_name: tool_name.clone(),
                        arguments_json: args_json.clone(),
                    }],
                    cache_breakpoint: false,
                });
            }
            EpisodicEventKind::ToolResult {
                call_id,
                tool_name,
                ok,
                output_json,
            } => {
                out.push(CanonicalMessage {
                    role: MessageRole::Tool,
                    parts: vec![ContentPart::ToolResult {
                        tool_call_id: call_id.clone(),
                        tool_name: tool_name.clone(),
                        content: output_json.clone(),
                        is_error: !*ok,
                    }],
                    cache_breakpoint: false,
                });
            }
            _ => {}
        }
    }
    out
}
