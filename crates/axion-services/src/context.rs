//! OS-Style 4-Tier Context Virtualization & Async Parallel Compactor (`T011`, `ADR-004`).
//!
//! Guarantees zero-reset infinite sessions (`INV-002`) and lossless `StateCheckpoint`
//! preservation of file hashes, symbol digests, invariants, and pending DAG refs (`INV-003`).

use crate::ServiceError;
use crate::sandbox::SandboxedExecutor;
use axion_providers::ir::{CanonicalMessage, ContentPart, MessageRole};
use axion_storage::schema::{
    EpisodicEventKind, EpisodicEventRecord, Hash32, IdBytes, PermissionTier, StateCheckpointRecord,
};
use axion_storage::{AxionStore, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Maximum events pulled into memory during a single compaction batch (`NFR-006-03`).
pub const MAX_COMPACT_BATCH_EVENTS: usize = 256;

/// Category of a pinned context record preserved across compaction (`REQ-006-02`, `AC-006-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinnedContextKind {
    ManualPin,
    FileMention,
    FolderMention,
    UrlMention,
    SessionMention,
}

/// Pinned context or resolved `@` mention that MUST survive compaction (`AC-006-02`, `AC-006-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedContextItem {
    pub pin_id: String,
    pub kind: PinnedContextKind,
    pub label: String,
    pub content: String,
    pub token_estimate: u32,
}

/// Manual trim suggestion returned if compaction fails (`REQ-006-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualTrimSuggestion {
    pub reason: String,
    pub trimmable_event_seqs: Vec<u64>,
    pub recoverable_tokens: u32,
}

/// Result of bounded budget-enforcing compaction (`AC-006-02`, `AC-006-06`, `NFR-006-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetCompactionReport {
    pub tokens_before: u32,
    pub tokens_after: u32,
    pub tokens_budget: u32,
    pub generations_executed: u32,
    pub preserved_pinned_count: usize,
    pub max_batch_events_loaded: usize,
}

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

        let pinned_items = Self::list_pinned_context(store, session_id)?;
        let mut system_parts = vec![base_system_prompt.to_string()];
        if !pinned_items.is_empty() {
            let rendered_pins: Vec<String> = pinned_items
                .iter()
                .map(|p| format!("[PIN:{:?}] {}: {}", p.kind, p.label, p.content))
                .collect();
            system_parts.push(format!(
                "## Pinned Context & Resolved @ Mentions\n{}",
                rendered_pins.join("\n")
            ));
        }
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

    /// Persists a pinned context item or resolved `@` mention for `session_id` (`REQ-006-02`).
    pub fn pin_context_item(
        store: &AxionStore,
        session_id: IdBytes,
        mut item: PinnedContextItem,
    ) -> Result<Vec<PinnedContextItem>, ServiceError> {
        if item.token_estimate == 0 {
            item.token_estimate = estimate_tokens(&item.content).max(1);
        }
        let mut items = Self::list_pinned_context(store, session_id)?;
        if let Some(existing) = items.iter_mut().find(|p| p.pin_id == item.pin_id) {
            *existing = item;
        } else {
            items.push(item);
        }
        store.put_meta(&pinned_context_key(session_id), &items)?;
        Ok(items)
    }

    /// Lists all pinned context items & resolved `@` mentions persisted for `session_id`.
    pub fn list_pinned_context(
        store: &AxionStore,
        session_id: IdBytes,
    ) -> Result<Vec<PinnedContextItem>, ServiceError> {
        Ok(store
            .get_meta::<Vec<PinnedContextItem>>(&pinned_context_key(session_id))?
            .unwrap_or_default())
    }

    /// Clones pinned context items when forking a session (`AC-006-03`).
    pub fn clone_pinned_context_for_fork(
        store: &AxionStore,
        source_session_id: IdBytes,
        target_session_id: IdBytes,
    ) -> Result<Vec<PinnedContextItem>, ServiceError> {
        let items = Self::list_pinned_context(store, source_session_id)?;
        store.put_meta(&pinned_context_key(target_session_id), &items)?;
        Ok(items)
    }

    /// Resolves `@` mentions of files, folders, URLs, and earlier sessions (`REQ-006-02`)
    /// and pins them so compaction never drops them (`AC-006-02`, `AC-006-06`).
    pub fn resolve_and_pin_mentions(
        store: &AxionStore,
        session_id: IdBytes,
        workspace_root: &Path,
        text: &str,
        sandbox: Option<&SandboxedExecutor>,
    ) -> Result<Vec<PinnedContextItem>, ServiceError> {
        let mut resolved = Vec::new();
        for raw_token in text.split_whitespace() {
            let Some(rest) = raw_token.strip_prefix('@') else {
                continue;
            };
            let clean = rest.trim_end_matches([',', '.', ';', ':', ')', ']']);
            if clean.is_empty() {
                continue;
            }
            if let Some(url) = clean.strip_prefix("url:") {
                if let Some(sb) = sandbox {
                    sb.check_egress_url(
                        store,
                        Some(session_id),
                        PermissionTier::WorkspaceWrite,
                        url,
                    )?;
                }
                let item = PinnedContextItem {
                    pin_id: format!("url:{url}"),
                    kind: PinnedContextKind::UrlMention,
                    label: format!("@url:{url}"),
                    content: format!("Referenced URL: {url}"),
                    token_estimate: estimate_tokens(url).saturating_add(4),
                };
                Self::pin_context_item(store, session_id, item.clone())?;
                resolved.push(item);
            } else if let Some(sess_hex) = clean.strip_prefix("session:") {
                let summary = if let Some(target_id) = decode_session_hex(sess_hex) {
                    let prior = store.get_session(target_id)?;
                    let events = store.list_events(target_id, 0, 8)?;
                    let title = prior
                        .map(|s| s.title)
                        .unwrap_or_else(|| sess_hex.to_string());
                    format!(
                        "Prior session '{title}' ({} sampled event(s))",
                        events.len()
                    )
                } else {
                    format!("Prior session reference '{sess_hex}'")
                };
                let item = PinnedContextItem {
                    pin_id: format!("session:{sess_hex}"),
                    kind: PinnedContextKind::SessionMention,
                    label: format!("@session:{sess_hex}"),
                    content: summary.clone(),
                    token_estimate: estimate_tokens(&summary).max(1),
                };
                Self::pin_context_item(store, session_id, item.clone())?;
                resolved.push(item);
            } else {
                let rel = clean
                    .strip_prefix("file:")
                    .or_else(|| clean.strip_prefix("folder:"))
                    .unwrap_or(clean);
                let full_path = if let Some(sb) = sandbox {
                    sb.resolve_confined_path(
                        store,
                        Some(session_id),
                        PermissionTier::WorkspaceWrite,
                        rel,
                    )?
                } else {
                    workspace_root.join(rel)
                };
                if full_path.is_dir() {
                    let mut names = Vec::new();
                    if let Ok(rd) = std::fs::read_dir(&full_path) {
                        for entry in rd.flatten().take(32) {
                            names.push(entry.file_name().to_string_lossy().to_string());
                        }
                    }
                    names.sort();
                    let content = format!("Folder '{rel}' entries: {}", names.join(", "));
                    let item = PinnedContextItem {
                        pin_id: format!("folder:{rel}"),
                        kind: PinnedContextKind::FolderMention,
                        label: format!("@{rel}"),
                        content: content.clone(),
                        token_estimate: estimate_tokens(&content).max(1),
                    };
                    Self::pin_context_item(store, session_id, item.clone())?;
                    resolved.push(item);
                } else if full_path.is_file() {
                    let raw = std::fs::read_to_string(&full_path).unwrap_or_default();
                    let snippet: String = raw.chars().take(600).collect();
                    let item = PinnedContextItem {
                        pin_id: format!("file:{rel}"),
                        kind: PinnedContextKind::FileMention,
                        label: format!("@{rel}"),
                        content: snippet.clone(),
                        token_estimate: estimate_tokens(&snippet).max(1),
                    };
                    Self::pin_context_item(store, session_id, item.clone())?;
                    resolved.push(item);
                }
            }
        }
        Ok(resolved)
    }

    /// Runs bounded-memory compaction (`MAX_COMPACT_BATCH_EVENTS` per pass, `NFR-006-03`)
    /// until L1 token occupancy drops below budget while preserving all pinned items and
    /// resolved `@` mentions (`AC-006-02`, `AC-006-06`).
    ///
    /// On summarizer failure (`REQ-006-02` §8), stops cleanly and returns a
    /// `ServiceError::CompactionFailed` error including manual-trim candidates.
    pub fn compact_to_budget(
        &self,
        store: &AxionStore,
        summarizer: &dyn CompactionSummarizer,
        session_id: IdBytes,
        base_system_prompt: &str,
        keep_recent_tail: usize,
    ) -> Result<BudgetCompactionReport, ServiceError> {
        let initial = self.assemble_l1(store, session_id, base_system_prompt, &[], &[])?;
        let tokens_before = initial.health.l1_tokens_used;
        let tokens_budget = initial.health.l1_tokens_budget;
        let pinned_items = Self::list_pinned_context(store, session_id)?;

        let mut generations_executed = 0u32;
        let mut max_batch_events_loaded = 0usize;

        for _ in 0..32 {
            let current = self.assemble_l1(store, session_id, base_system_prompt, &[], &[])?;
            if current.health.l1_tokens_used <= tokens_budget {
                return Ok(BudgetCompactionReport {
                    tokens_before,
                    tokens_after: current.health.l1_tokens_used,
                    tokens_budget,
                    generations_executed,
                    preserved_pinned_count: pinned_items.len(),
                    max_batch_events_loaded,
                });
            }

            let prev_cp = store.latest_state_checkpoint(session_id)?;
            let prev_seq = prev_cp.as_ref().map_or(0, |c| c.compacted_up_to_seq);
            let next_gen = prev_cp
                .as_ref()
                .map_or(1, |c| c.generation.saturating_add(1));

            // Bounded-memory batch load (`NFR-006-03`): never materialize more than `MAX_COMPACT_BATCH_EVENTS`.
            let batch: Vec<EpisodicEventRecord> = store
                .list_events(
                    session_id,
                    prev_seq.saturating_add(1),
                    MAX_COMPACT_BATCH_EVENTS,
                )?
                .into_iter()
                .filter(|e| !matches!(e.kind, EpisodicEventKind::CompactionMarker { .. }))
                .collect();
            max_batch_events_loaded = max_batch_events_loaded.max(batch.len());

            if batch.is_empty() {
                break;
            }
            let total_remaining = store
                .list_events(session_id, prev_seq.saturating_add(1), usize::MAX)?
                .into_iter()
                .filter(|e| !matches!(e.kind, EpisodicEventKind::CompactionMarker { .. }))
                .count();
            let compact_count = if total_remaining > keep_recent_tail {
                batch
                    .len()
                    .min(total_remaining.saturating_sub(keep_recent_tail))
                    .max(1)
            } else {
                // Even within the tail, if still over budget, compact oldest tail items while keeping at least 1.
                if batch.len() <= 1 {
                    break;
                }
                batch.len().saturating_sub(1)
            };

            let events_to_compact = batch[..compact_count].to_vec();
            let compacted_up_to_seq = events_to_compact.last().map_or(prev_seq, |e| e.seq);

            let input = CompactionInput {
                session_id,
                next_generation: next_gen,
                events_to_compact: events_to_compact.clone(),
                previous_checkpoint: prev_cp.clone(),
                verified_file_hashes: prev_cp
                    .as_ref()
                    .map(|c| c.verified_file_hashes.clone())
                    .unwrap_or_default(),
                symbol_digests: prev_cp
                    .as_ref()
                    .map(|c| c.symbol_digests.clone())
                    .unwrap_or_default(),
                active_invariants: prev_cp
                    .as_ref()
                    .map(|c| c.active_invariants.clone())
                    .unwrap_or_default(),
                pending_dag_refs: prev_cp
                    .as_ref()
                    .map(|c| c.pending_dag_refs.clone())
                    .unwrap_or_default(),
            };

            let raw_summary = match summarizer.summarize(&input) {
                Ok(s) => s,
                Err(err) => {
                    // REQ-006-02 §8 fallback: stop cleanly and offer manual context trimming candidates.
                    let trim_seqs: Vec<u64> = events_to_compact.iter().map(|e| e.seq).collect();
                    let recoverable: u32 = events_to_compact.iter().map(|e| e.token_estimate).sum();
                    return Err(ServiceError::CompactionFailed(format!(
                        "{err} — turn stopped cleanly. Manual context trimming available for {} event(s) (seqs {:?}, ~{} tokens).",
                        trim_seqs.len(),
                        trim_seqs,
                        recoverable
                    )));
                }
            };
            // Keep summary compact so cumulative generations never grow unboundedly.
            let executive_summary: String = raw_summary.chars().take(360).collect();
            let checkpoint_tokens = estimate_tokens(&executive_summary).max(1);

            let checkpoint = StateCheckpointRecord {
                session_id,
                generation: next_gen,
                compacted_up_to_seq,
                created_at_ms: now_ms(),
                executive_summary,
                verified_file_hashes: input.verified_file_hashes,
                symbol_digests: input.symbol_digests,
                active_invariants: input.active_invariants,
                pending_dag_refs: input.pending_dag_refs,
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

            if let Some(mut session) = store.get_session(session_id)? {
                session.compaction_generation = next_gen;
                session.last_event_seq = marker_seq;
                session.updated_at_ms = now_ms();
                store.upsert_session(&session)?;
            }

            generations_executed = generations_executed.saturating_add(1);
        }

        let final_ctx = self.assemble_l1(store, session_id, base_system_prompt, &[], &[])?;
        if let Some(mut session) = store.get_session(session_id)? {
            session.l1_tokens_used = final_ctx.health.l1_tokens_used;
            store.upsert_session(&session)?;
        }

        Ok(BudgetCompactionReport {
            tokens_before,
            tokens_after: final_ctx.health.l1_tokens_used,
            tokens_budget,
            generations_executed,
            preserved_pinned_count: pinned_items.len(),
            max_batch_events_loaded,
        })
    }
}

fn pinned_context_key(session_id: IdBytes) -> String {
    let mut hex = String::with_capacity(32);
    for b in session_id {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    format!("pinned_ctx:{hex}")
}

fn decode_session_hex(hex: &str) -> Option<IdBytes> {
    if hex.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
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
