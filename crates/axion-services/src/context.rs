//! OS-Style 4-Tier Context Virtualization & Async Parallel Compactor (`T011`, `ADR-004`).
//!
//! Guarantees zero-reset infinite sessions (`INV-002`) and lossless `StateCheckpoint`
//! preservation of file hashes, symbol digests, invariants, and pending DAG refs (`INV-003`).

use crate::ServiceError;
use axion_providers::ir::{CanonicalMessage, ContentPart, MessageRole};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, Hash32, IdBytes, StateCheckpointRecord,
};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

/// Soft occupancy ratio (`65%`) at which background parallel compaction triggers.
pub const SOFT_COMPACTION_THRESHOLD: f32 = 0.65;

/// Hard occupancy ratio (`75%`) at which compaction runs before admitting further L1 growth.
pub const HARD_COMPACTION_THRESHOLD: f32 = 0.75;

/// Context Virtualization finite state machine (`domain-types.md` Section 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompactionState {
    Healthy,
    CompactingAsync,
    HardCompacting,
    CheckpointReady,
    DegradedRetry,
}

/// Real-time telemetry pushed to `WorkbenchView`'s `ContextHealthPill`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContextHealthSnapshot {
    pub session_id: IdBytes,
    pub l1_tokens_used: u32,
    pub l1_tokens_budget: u32,
    pub usage_percent: u8,
    pub compaction_generation: u32,
    pub compacting_in_background: bool,
    pub l2_event_count: usize,
    pub l3_memory_slices_active: usize,
    pub state: CompactionState,
}

/// Assembled L1 active working context handed to `AiGateway` for the next LLM turn.
#[derive(Debug, Clone)]
pub struct AssembledL1Context {
    pub system_prompt: String,
    pub messages: Vec<CanonicalMessage>,
    pub health: ContextHealthSnapshot,
}

/// Structured input given to a [`CompactionSummarizer`] when producing a `StateCheckpoint`.
#[derive(Debug, Clone)]
pub struct CompactionInput {
    pub session_id: IdBytes,
    pub next_generation: u32,
    pub events_to_compact: Vec<EpisodicEventRecord>,
    pub previous_checkpoint: Option<StateCheckpointRecord>,
    pub verified_file_hashes: BTreeMap<String, Hash32>,
    pub symbol_digests: Vec<String>,
    pub active_invariants: Vec<String>,
    pub pending_dag_refs: Vec<String>,
}

/// Strategy trait for synthesizing a concise executive summary during compaction.
pub trait CompactionSummarizer: Send + Sync {
    /// Distills `input` into a dense executive summary paragraph.
    fn summarize(&self, input: &CompactionInput) -> Result<String, ServiceError>;
}

/// Fast, deterministic, offline-safe structural summarizer used as default & fallback.
#[derive(Debug, Default)]
pub struct DeterministicStructuralSummarizer;

impl CompactionSummarizer for DeterministicStructuralSummarizer {
    fn summarize(&self, input: &CompactionInput) -> Result<String, ServiceError> {
        let mut user_turns = 0usize;
        let mut assistant_turns = 0usize;
        let mut tool_calls = 0usize;
        let mut last_user_snippet = String::new();

        for ev in &input.events_to_compact {
            match &ev.kind {
                EpisodicEventKind::UserMessage { text, .. } => {
                    user_turns += 1;
                    last_user_snippet = text.chars().take(120).collect();
                }
                EpisodicEventKind::AssistantMessage { .. } => assistant_turns += 1,
                EpisodicEventKind::ToolInvocation { .. } => tool_calls += 1,
                _ => {}
            }
        }

        let prev_note = input
            .previous_checkpoint
            .as_ref()
            .map(|p| format!("Prior gen #{}: {}. ", p.generation, p.executive_summary))
            .unwrap_or_default();

        Ok(format!(
            "{prev_note}Compacted gen #{} covering {} events ({user_turns} user, {assistant_turns} assistant, {tool_calls} tools). Verified files: {}; symbols: {}; invariants: {}; pending DAG: {}. Latest intent: {}",
            input.next_generation,
            input.events_to_compact.len(),
            input.verified_file_hashes.len(),
            input.symbol_digests.len(),
            input.active_invariants.len(),
            input.pending_dag_refs.len(),
            last_user_snippet
        ))
    }
}

/// Fast heuristic token estimator (`~4 chars/token`, minimum 1 for non-empty strings).
#[must_use]
pub fn estimate_tokens(text: &str) -> u32 {
    if text.is_empty() {
        return 0;
    }
    let chars = text.chars().count();
    u32::try_from(chars.div_ceil(4)).unwrap_or(u32::MAX)
}

/// Coordinates 4-tier memory assembly (`L1/L2/L3/L4`) and async parallel background compaction.
#[derive(Clone, Default)]
pub struct ContextVirtualizer {
    compacting_sessions: Arc<Mutex<HashSet<IdBytes>>>,
}

impl std::fmt::Debug for ContextVirtualizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContextVirtualizer").finish_non_exhaustive()
    }
}

impl ContextVirtualizer {
    /// Returns `true` if a background compactor task is currently active for `session_id`.
    #[must_use]
    pub fn is_compacting(&self, session_id: IdBytes) -> bool {
        self.compacting_sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&session_id)
    }

    /// Assembles the volatile L1 working context from:
    /// - Base system prompt + on-demand L3 Semantic/CodeGraph slices + L4 Skills
    /// - Latest `StateCheckpoint` (if `compaction_generation > 0`)
    /// - Uncompacted L2 episodic tail (`seq > checkpoint.compacted_up_to_seq`)
    ///
    /// Never mutates or truncates the L2 episodic log (`INV-002`).
    pub fn assemble_l1(
        &self,
        store: &AxionStore,
        session_id: IdBytes,
        base_system_prompt: &str,
        l3_slices: &[String],
        l4_skills: &[String],
    ) -> Result<AssembledL1Context, ServiceError> {
        let session = store
            .get_session(session_id)?
            .ok_or_else(|| ServiceError::CompactionFailed("session not found".to_string()))?;

        let all_events = store.list_events(session_id, 0, usize::MAX)?;
        let l2_event_count = all_events.len();
        let latest_cp = store.latest_state_checkpoint(session_id)?;

        let mut system_parts = vec![base_system_prompt.to_string()];
        if !l3_slices.is_empty() {
            system_parts.push(format!(
                "## L3 Structural & Semantic Context\n{}",
                l3_slices.join("\n---\n")
            ));
        }
        if !l4_skills.is_empty() {
            system_parts.push(format!(
                "## L4 Procedural Skills\n{}",
                l4_skills.join("\n---\n")
            ));
        }
        let system_prompt = system_parts.join("\n\n");

        let mut messages = Vec::new();
        let mut l1_tokens = estimate_tokens(&system_prompt);

        let compacted_up_to = if let Some(ref cp) = latest_cp {
            let cp_block = render_checkpoint_block(cp);
            l1_tokens =
                l1_tokens.saturating_add(cp.checkpoint_tokens.max(estimate_tokens(&cp_block)));
            messages.push(CanonicalMessage {
                role: MessageRole::System,
                parts: vec![ContentPart::Text { text: cp_block }],
                cache_breakpoint: true,
            });
            cp.compacted_up_to_seq
        } else {
            0
        };

        for ev in all_events.into_iter().filter(|e| e.seq > compacted_up_to) {
            if let Some(msg) = event_to_canonical_message(&ev) {
                l1_tokens = l1_tokens.saturating_add(ev.token_estimate.max(1));
                messages.push(msg);
            }
        }

        let budget = session.l1_tokens_budget.max(1);
        let ratio = l1_tokens as f32 / budget as f32;
        let usage_percent = ((ratio * 100.0).round() as i32).clamp(0, 100) as u8;
        let compacting = self.is_compacting(session_id);

        let state = if compacting {
            CompactionState::CompactingAsync
        } else if ratio >= HARD_COMPACTION_THRESHOLD {
            CompactionState::HardCompacting
        } else if ratio >= SOFT_COMPACTION_THRESHOLD {
            CompactionState::CompactingAsync
        } else {
            CompactionState::Healthy
        };

        Ok(AssembledL1Context {
            system_prompt,
            messages,
            health: ContextHealthSnapshot {
                session_id,
                l1_tokens_used: l1_tokens,
                l1_tokens_budget: budget,
                usage_percent,
                compaction_generation: latest_cp
                    .map_or(session.compaction_generation, |c| c.generation),
                compacting_in_background: compacting,
                l2_event_count,
                l3_memory_slices_active: l3_slices.len(),
                state,
            },
        })
    }

    /// Executes lossless compaction synchronously (or inside a spawned async worker),
    /// committing `StateCheckpointRecord` (`generation + 1`) while retaining the entire L2 log.
    #[allow(clippy::too_many_arguments)]
    pub fn compact_session_now(
        &self,
        store: &AxionStore,
        summarizer: &dyn CompactionSummarizer,
        session_id: IdBytes,
        verified_file_hashes: BTreeMap<String, Hash32>,
        symbol_digests: Vec<String>,
        active_invariants: Vec<String>,
        pending_dag_refs: Vec<String>,
        keep_recent_tail: usize,
    ) -> Result<StateCheckpointRecord, ServiceError> {
        let mut session = store
            .get_session(session_id)?
            .ok_or_else(|| ServiceError::CompactionFailed("session not found".to_string()))?;

        let prev_cp = store.latest_state_checkpoint(session_id)?;
        let prev_seq = prev_cp.as_ref().map_or(0, |c| c.compacted_up_to_seq);
        let next_gen = prev_cp
            .as_ref()
            .map_or(1, |c| c.generation.saturating_add(1));

        let uncompacted: Vec<EpisodicEventRecord> = store
            .list_events(session_id, prev_seq.saturating_add(1), usize::MAX)?
            .into_iter()
            .filter(|e| !matches!(e.kind, EpisodicEventKind::CompactionMarker { .. }))
            .collect();

        if uncompacted.is_empty() {
            return Err(ServiceError::CompactionFailed(
                "no uncompacted episodic events available".to_string(),
            ));
        }

        let compact_count = uncompacted.len().saturating_sub(keep_recent_tail).max(1);
        let events_to_compact = uncompacted[..compact_count].to_vec();
        let compacted_up_to_seq = events_to_compact.last().map_or(prev_seq, |e| e.seq);

        // Merge prior checkpoint invariants & verified file hashes so nothing is lost across generations (INV-003).
        let mut merged_hashes = prev_cp
            .as_ref()
            .map(|c| c.verified_file_hashes.clone())
            .unwrap_or_default();
        merged_hashes.extend(verified_file_hashes);

        let mut merged_invariants = prev_cp
            .as_ref()
            .map(|c| c.active_invariants.clone())
            .unwrap_or_default();
        for inv in active_invariants {
            if !merged_invariants.contains(&inv) {
                merged_invariants.push(inv);
            }
        }

        let mut merged_symbols = prev_cp
            .as_ref()
            .map(|c| c.symbol_digests.clone())
            .unwrap_or_default();
        for sym in symbol_digests {
            if !merged_symbols.contains(&sym) {
                merged_symbols.push(sym);
            }
        }

        let input = CompactionInput {
            session_id,
            next_generation: next_gen,
            events_to_compact,
            previous_checkpoint: prev_cp,
            verified_file_hashes: merged_hashes.clone(),
            symbol_digests: merged_symbols.clone(),
            active_invariants: merged_invariants.clone(),
            pending_dag_refs: pending_dag_refs.clone(),
        };

        let executive_summary = summarizer.summarize(&input)?;
        let checkpoint_tokens = estimate_tokens(&executive_summary)
            .saturating_add(u32::try_from(merged_hashes.len() * 12).unwrap_or(0))
            .saturating_add(u32::try_from(merged_invariants.len() * 8).unwrap_or(0));

        let checkpoint = StateCheckpointRecord {
            session_id,
            generation: next_gen,
            compacted_up_to_seq,
            created_at_ms: now_ms(),
            executive_summary,
            verified_file_hashes: merged_hashes,
            symbol_digests: merged_symbols,
            active_invariants: merged_invariants,
            pending_dag_refs,
            checkpoint_tokens,
        };

        store.put_state_checkpoint(&checkpoint)?;

        let cp_hash = *blake3::hash(checkpoint.executive_summary.as_bytes()).as_bytes();
        let marker_seq = store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::CompactionMarker {
                generation: next_gen,
                compacted_up_to_seq,
                checkpoint_checksum: cp_hash,
            },
            token_estimate: 0,
            git_ref: None,
            artifact_path: None,
        })?;

        let remaining_tail_tokens: u32 = uncompacted[compact_count..]
            .iter()
            .map(|e| e.token_estimate)
            .sum();

        session.compaction_generation = next_gen;
        session.l1_tokens_used = checkpoint
            .checkpoint_tokens
            .saturating_add(remaining_tail_tokens);
        session.last_event_seq = marker_seq;
        session.updated_at_ms = now_ms();
        store.upsert_session(&session)?;

        Ok(checkpoint)
    }

    /// Spawns asynchronous parallel background compaction when L1 crosses `65%` (`ADR-004`).
    /// Deduplicates concurrent compaction attempts per `session_id`.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_background_compaction(
        &self,
        store: AxionStore,
        summarizer: Arc<dyn CompactionSummarizer>,
        session_id: IdBytes,
        verified_file_hashes: BTreeMap<String, Hash32>,
        symbol_digests: Vec<String>,
        active_invariants: Vec<String>,
        pending_dag_refs: Vec<String>,
        keep_recent_tail: usize,
    ) -> Option<tokio::task::JoinHandle<Result<StateCheckpointRecord, ServiceError>>> {
        {
            let mut active = self
                .compacting_sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !active.insert(session_id) {
                return None;
            }
        }

        let this = self.clone();
        let cleanup_sessions = Arc::clone(&self.compacting_sessions);
        Some(tokio::spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                this.compact_session_now(
                    &store,
                    summarizer.as_ref(),
                    session_id,
                    verified_file_hashes,
                    symbol_digests,
                    active_invariants,
                    pending_dag_refs,
                    keep_recent_tail,
                )
            })
            .await
            .map_err(|err| ServiceError::CompactionFailed(err.to_string()))
            .and_then(|inner| inner);

            let mut active = cleanup_sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            active.remove(&session_id);
            res
        }))
    }
}

fn render_checkpoint_block(cp: &StateCheckpointRecord) -> String {
    let files: Vec<String> = cp
        .verified_file_hashes
        .iter()
        .map(|(path, hash)| format!("- {path}: {}", blake3::Hash::from(*hash).to_hex()))
        .collect();
    format!(
        "[AXION STATE CHECKPOINT GEN #{} (up to L2 seq #{})]\nSummary: {}\nActive Invariants: {}\nSymbol Digests: {}\nPending DAG Refs: {}\nVerified File Hashes:\n{}",
        cp.generation,
        cp.compacted_up_to_seq,
        cp.executive_summary,
        cp.active_invariants.join("; "),
        cp.symbol_digests.join(", "),
        cp.pending_dag_refs.join(", "),
        files.join("\n")
    )
}

fn event_to_canonical_message(ev: &EpisodicEventRecord) -> Option<CanonicalMessage> {
    match &ev.kind {
        EpisodicEventKind::UserMessage { text, .. } => Some(CanonicalMessage {
            role: MessageRole::User,
            parts: vec![ContentPart::Text { text: text.clone() }],
            cache_breakpoint: false,
        }),
        EpisodicEventKind::AssistantMessage {
            text,
            reasoning_summary,
            ..
        } => {
            let mut parts = Vec::new();
            if let Some(r) = reasoning_summary {
                parts.push(ContentPart::Thinking {
                    text: r.clone(),
                    signature: None,
                });
            }
            parts.push(ContentPart::Text { text: text.clone() });
            Some(CanonicalMessage {
                role: MessageRole::Assistant,
                parts,
                cache_breakpoint: false,
            })
        }
        EpisodicEventKind::ToolInvocation {
            call_id,
            tool_name,
            args_json,
        } => Some(CanonicalMessage {
            role: MessageRole::Assistant,
            parts: vec![ContentPart::ToolCall {
                tool_call_id: call_id.clone(),
                tool_name: tool_name.clone(),
                arguments_json: args_json.clone(),
            }],
            cache_breakpoint: false,
        }),
        EpisodicEventKind::ToolResult {
            call_id,
            tool_name,
            ok,
            output_json,
        } => Some(CanonicalMessage {
            role: MessageRole::Tool,
            parts: vec![ContentPart::ToolResult {
                tool_call_id: call_id.clone(),
                tool_name: tool_name.clone(),
                content: output_json.clone(),
                is_error: !*ok,
            }],
            cache_breakpoint: false,
        }),
        EpisodicEventKind::CompactionMarker { .. }
        | EpisodicEventKind::SavepointCreated { .. }
        | EpisodicEventKind::SavepointRestored { .. }
        | EpisodicEventKind::ApprovalEvent { .. }
        | EpisodicEventKind::SystemNotice { .. } => None,
    }
}
