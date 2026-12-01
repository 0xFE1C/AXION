//! Streaming, Cancelable, Budget-Enforced Agent Runtime (`Feature 006`, `REQ-006-01`..`05`,
//! `AC-006-01`..`06`, `NFR-006-01`..`04`).
//!
//! Orchestrates the iterative model -> tool -> feedback loop off the UI thread (`NFR-006-02`),
//! enforces step/token/cost/time budgets (`AC-006-04`), maintains a visible task plan, supports
//! `<= 1 s` cancellation with partial transcript preservation (`AC-006-01`), session resume/fork
//! (`AC-006-03`), and byte-identical deterministic replay with [`DeterministicMockProvider`]
//! (`AC-006-05`).

use crate::ServiceError;
use crate::checkpoints::{WorkspaceCheckpointManager, WorkspaceCheckpointRecord};
use crate::context::{ContextVirtualizer, PinnedContextItem};
use crate::killswitch::{CancellationSignal, KillSwitchCoordinator, SubsystemKind};
use crate::sandbox::SandboxedExecutor;
use crate::tools::{NativeToolRegistry, PendingToolCall, ToolDispatchOutcome};
use axion_core::permissions::{ApprovalPrompt, PermissionPolicy, redact_secrets};
use axion_providers::accounting::{CostEstimate, estimate_usage_cost};
use axion_providers::capabilities::resolve_model_capabilities;
use axion_providers::ir::{
    CanonicalMessage, CanonicalRequest, CanonicalStreamEvent, ContentPart, MessageRole,
    ProviderEndpoint, UsageMetrics,
};
use axion_providers::mock::{DeterministicMockProvider, ScriptedTurn};
use axion_storage::schema::{
    ApprovalStatus, EpisodicEventKind, EpisodicEventRecord, IdBytes, PermissionTier,
    ReasoningEffort, SessionRecord,
};
use axion_storage::{AxionStore, next_ulid_bytes, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Conservative fallback step limit when token/cost budget accounting is unavailable (`REQ-006-04` §8).
pub const CONSERVATIVE_FALLBACK_MAX_STEPS: u32 = 4;

/// Lifecycle state of one item in the visible [`AgentPlan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanTaskStatus {
    Pending,
    InProgress,
    Completed,
    Blocked,
}

/// One step in the visible plan rendered in the `Tasks` dock tab (`REQ-006-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanTask {
    pub id: String,
    pub title: String,
    pub status: PlanTaskStatus,
}

/// Visible task plan persisted per session (`REQ-006-04`, `AC-006-04`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AgentPlan {
    pub goal: String,
    pub tasks: Vec<PlanTask>,
}

impl AgentPlan {
    /// Projects tasks into concise display strings for `WorkbenchView::dock-tasks-list`.
    #[must_use]
    pub fn display_lines(&self) -> Vec<String> {
        self.tasks
            .iter()
            .map(|t| {
                let mark = match t.status {
                    PlanTaskStatus::Pending => "[ ]",
                    PlanTaskStatus::InProgress => "[~]",
                    PlanTaskStatus::Completed => "[x]",
                    PlanTaskStatus::Blocked => "[!]",
                };
                format!("{mark} {}", t.title)
            })
            .collect()
    }
}

/// Enforced turn budgets (`REQ-006-04`, `AC-006-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentBudget {
    pub max_steps: u32,
    pub max_tokens: u32,
    pub max_cost_usd: f64,
    pub max_duration_ms: u64,
    /// When `false`, triggers `REQ-006-04` §8 conservative fallback step limit with warning.
    pub budget_accounting_available: bool,
}

impl Default for AgentBudget {
    fn default() -> Self {
        Self {
            max_steps: 12,
            max_tokens: 128_000,
            max_cost_usd: 2.00,
            max_duration_ms: 120_000,
            budget_accounting_available: true,
        }
    }
}

/// Which budget limit halted the agent turn (`AC-006-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetLimitKind {
    Steps,
    Tokens,
    Cost,
    Time,
    ConservativeFallbackSteps,
}

/// Structured report emitted when a turn halts due to exceeding a budget (`AC-006-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetLimitHit {
    pub kind: BudgetLimitKind,
    pub observed: String,
    pub limit: String,
    pub report: String,
}

/// Turn outcome returned by [`AgentRuntime::run_turn_with_mock`] and [`AgentRuntime::resume_after_approval`].
#[derive(Debug, Clone)]
pub enum AgentTurnOutcome {
    Completed {
        final_text: String,
        steps_executed: u32,
        tokens_used: u32,
        estimated_cost_usd: f64,
        checkpoints_created: Vec<String>,
        unified_diffs: Vec<String>,
        plan: AgentPlan,
        warnings: Vec<String>,
    },
    AwaitingApproval {
        prompt: Box<ApprovalPrompt>,
        pending_call: Box<PendingToolCall>,
        step_index: u32,
        partial_text: String,
        plan: AgentPlan,
    },
    Cancelled {
        elapsed_ms: u64,
        partial_text: String,
        forced_process_escalation: bool,
        session_usable: bool,
    },
    BudgetExceeded {
        limit_hit: BudgetLimitHit,
        partial_text: String,
        plan: AgentPlan,
    },
}

/// Restored state returned by [`AgentRuntime::resume_session`] (`AC-006-03`).
#[derive(Debug, Clone)]
pub struct ResumedSessionState {
    pub session: SessionRecord,
    pub events: Vec<EpisodicEventRecord>,
    pub plan: Option<AgentPlan>,
    pub checkpoints: Vec<WorkspaceCheckpointRecord>,
    pub pinned_context: Vec<PinnedContextItem>,
}

/// Canonical deterministic event trace item used by session recording & replay (`AC-006-05`, `NFR-006-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalReplayEvent {
    pub kind_tag: String,
    pub payload: String,
}

/// Recorded session fixture for deterministic replay tests (`REQ-006-05`, `AC-006-05`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedSessionFixture {
    pub source_session_hex: String,
    pub user_prompt: String,
    pub canonical_events: Vec<CanonicalReplayEvent>,
}

/// Verification report emitted by [`AgentRuntime::verify_deterministic_replay`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayVerificationReport {
    pub deterministic: bool,
    pub expected_event_count: usize,
    pub replayed_event_count: usize,
    pub divergence_index: Option<usize>,
    pub divergence_detail: Option<String>,
    pub quarantine_artifact_hash: Option<[u8; 32]>,
}

/// Streaming, cancelable, budget-enforced agent execution loop (`Feature 006`).
#[derive(Debug, Clone)]
pub struct AgentRuntime {
    tools: NativeToolRegistry,
    virtualizer: ContextVirtualizer,
}

impl Default for AgentRuntime {
    fn default() -> Self {
        Self::new(NativeToolRegistry::default())
    }
}

impl AgentRuntime {
    /// Creates an `AgentRuntime` backed by `tools`.
    #[must_use]
    pub fn new(tools: NativeToolRegistry) -> Self {
        Self {
            tools,
            virtualizer: ContextVirtualizer::default(),
        }
    }

    /// Returns the registered native tools.
    #[must_use]
    pub fn tools(&self) -> &NativeToolRegistry {
        &self.tools
    }

    /// Persists the visible [`AgentPlan`] for `session_id` (`REQ-006-04`).
    pub fn save_plan(
        store: &AxionStore,
        session_id: IdBytes,
        plan: &AgentPlan,
    ) -> Result<(), ServiceError> {
        store.put_meta(&plan_meta_key(session_id), plan)?;
        Ok(())
    }

    /// Loads the persisted visible [`AgentPlan`] for `session_id`.
    pub fn load_plan(
        store: &AxionStore,
        session_id: IdBytes,
    ) -> Result<Option<AgentPlan>, ServiceError> {
        Ok(store.get_meta(&plan_meta_key(session_id))?)
    }

    /// Resumes an existing session with its full transcript, plan, checkpoints, and pinned context (`AC-006-03`).
    pub fn resume_session(
        store: &AxionStore,
        session_id: IdBytes,
    ) -> Result<ResumedSessionState, ServiceError> {
        let session = store
            .get_session(session_id)?
            .ok_or_else(|| ServiceError::CompactionFailed("session not found".into()))?;
        let events = store.list_events(session_id, 0, usize::MAX)?;
        let plan = Self::load_plan(store, session_id)?;
        let checkpoints = WorkspaceCheckpointManager::list_session_checkpoints(store, session_id)?;
        let pinned_context = ContextVirtualizer::list_pinned_context(store, session_id)?;
        Ok(ResumedSessionState {
            session,
            events,
            plan,
            checkpoints,
            pinned_context,
        })
    }

    /// Forks `source_session_id` up to `up_to_seq` (or latest event) into a brand-new independent
    /// session, preserving transcript history, plan, pinned context, and workspace checkpoint refs (`AC-006-03`).
    pub fn fork_session(
        store: &AxionStore,
        source_session_id: IdBytes,
        up_to_seq: Option<u64>,
        new_title: impl Into<String>,
    ) -> Result<IdBytes, ServiceError> {
        let source = store
            .get_session(source_session_id)?
            .ok_or_else(|| ServiceError::CompactionFailed("source session not found".into()))?;
        let fork_id = next_ulid_bytes();
        let now = now_ms();

        let source_events = store.list_events(source_session_id, 0, usize::MAX)?;
        let mut last_seq = 0u64;
        for ev in source_events {
            if up_to_seq.is_some_and(|cap| ev.seq > cap) {
                break;
            }
            let mut cloned = ev;
            cloned.session_id = fork_id;
            cloned.seq = 0;
            last_seq = store.append_event(cloned)?;
        }

        let forked = SessionRecord {
            session_id: fork_id,
            workspace_id: source.workspace_id,
            title: new_title.into(),
            execution_mode: source.execution_mode,
            permission_tier: source.permission_tier,
            active_provider_id: source.active_provider_id,
            active_model_id: source.active_model_id,
            reasoning_effort: source.reasoning_effort,
            compaction_generation: 0,
            l1_tokens_used: source.l1_tokens_used,
            l1_tokens_budget: source.l1_tokens_budget,
            last_event_seq: last_seq,
            created_at_ms: now,
            updated_at_ms: now,
            unread: false,
            archived: false,
        };
        store.upsert_session(&forked)?;

        if let Some(plan) = Self::load_plan(store, source_session_id)? {
            Self::save_plan(store, fork_id, &plan)?;
        }
        let _ =
            ContextVirtualizer::clone_pinned_context_for_fork(store, source_session_id, fork_id)?;
        let _ = WorkspaceCheckpointManager::clone_checkpoint_refs_for_fork(
            store,
            source_session_id,
            fork_id,
        )?;

        Ok(fork_id)
    }

    /// Executes a streaming agent turn against [`DeterministicMockProvider`] with full tool loop,
    /// visible plan updates, budget enforcement, permission gating, and `<= 1 s` cancellation.
    #[allow(clippy::too_many_arguments)]
    pub async fn run_turn_with_mock(
        &self,
        store: &AxionStore,
        session_id: IdBytes,
        provider: &DeterministicMockProvider,
        endpoint: &ProviderEndpoint,
        model_id: &str,
        user_prompt: &str,
        policy: &PermissionPolicy,
        sandbox: &SandboxedExecutor,
        kill_switch: &KillSwitchCoordinator,
        budget: &AgentBudget,
        initial_plan: Option<AgentPlan>,
        external_cancel: Option<CancellationSignal>,
        per_event_delay: Option<Duration>,
    ) -> Result<AgentTurnOutcome, ServiceError> {
        // Resolve any `@` mentions before running the turn (`REQ-006-02`).
        let _ = ContextVirtualizer::resolve_and_pin_mentions(
            store,
            session_id,
            sandbox.workspace_root(),
            user_prompt,
            Some(sandbox),
        )?;

        // Persist user prompt event.
        let _ = store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::UserMessage {
                text: user_prompt.to_string(),
                attachments: Vec::new(),
            },
            token_estimate: crate::context::estimate_tokens(user_prompt).max(1),
            git_ref: None,
            artifact_path: None,
        })?;

        let plan = initial_plan.unwrap_or_else(|| AgentPlan {
            goal: user_prompt.to_string(),
            tasks: vec![
                PlanTask {
                    id: "step-1".into(),
                    title: "Inspect context & plan edits".into(),
                    status: PlanTaskStatus::InProgress,
                },
                PlanTask {
                    id: "step-2".into(),
                    title: "Apply verified workspace changes".into(),
                    status: PlanTaskStatus::Pending,
                },
            ],
        });
        Self::save_plan(store, session_id, &plan)?;

        self.run_loop_internal(
            store,
            session_id,
            provider,
            endpoint,
            model_id,
            policy,
            sandbox,
            kill_switch,
            budget,
            plan,
            0,
            0,
            0.0,
            Vec::new(),
            Vec::new(),
            external_cancel,
            per_event_delay,
        )
        .await
    }

    /// Resumes an agent turn paused in [`AgentTurnOutcome::AwaitingApproval`] after the operator
    /// approves or rejects the pending tool call (`AC-008-02`, M2 exit demo).
    #[allow(clippy::too_many_arguments)]
    pub async fn resume_after_approval(
        &self,
        store: &AxionStore,
        session_id: IdBytes,
        provider: &DeterministicMockProvider,
        endpoint: &ProviderEndpoint,
        model_id: &str,
        pending_call: &PendingToolCall,
        approved: bool,
        always_allow: bool,
        policy: &mut PermissionPolicy,
        sandbox: &SandboxedExecutor,
        kill_switch: &KillSwitchCoordinator,
        budget: &AgentBudget,
        step_index: u32,
        mut plan: AgentPlan,
    ) -> Result<AgentTurnOutcome, ServiceError> {
        let approval_id = next_ulid_bytes();
        let status = if !approved {
            ApprovalStatus::Rejected
        } else if always_allow {
            ApprovalStatus::ApprovedForSession
        } else {
            ApprovalStatus::ApprovedOnce
        };

        let _ = store.append_event(EpisodicEventRecord {
            session_id,
            seq: 0,
            timestamp_ms: now_ms(),
            kind: EpisodicEventKind::ApprovalEvent {
                approval_id,
                decision: format!("{:?} ({})", status, pending_call.tool_name),
            },
            token_estimate: 12,
            git_ref: None,
            artifact_path: None,
        })?;

        let mut checkpoints_created = Vec::new();
        let mut unified_diffs = Vec::new();

        if !approved {
            let denial_json = serde_json::json!({
                "untrusted_data": true,
                "approved": false,
                "reason": "operator rejected tool execution"
            })
            .to_string();
            let _ = store.append_event(EpisodicEventRecord {
                session_id,
                seq: 0,
                timestamp_ms: now_ms(),
                kind: EpisodicEventKind::ToolResult {
                    call_id: pending_call.tool_call_id.clone(),
                    tool_name: pending_call.tool_name.clone(),
                    ok: false,
                    output_json: denial_json,
                },
                token_estimate: 16,
                git_ref: None,
                artifact_path: None,
            })?;
            for task in &mut plan.tasks {
                if task.status == PlanTaskStatus::InProgress {
                    task.status = PlanTaskStatus::Blocked;
                }
            }
            Self::save_plan(store, session_id, &plan)?;
        } else {
            if always_allow {
                let eval_placeholder = policy.evaluate(&pending_call.request);
                let prompt = ApprovalPrompt::from_request(
                    format!("apr-{}", pending_call.tool_call_id),
                    &pending_call.request,
                    &eval_placeholder,
                );
                let _ = policy.grant_always_allow(
                    pending_call.tool_name.clone(),
                    prompt.suggested_always_allow_scope,
                    "Operator granted scoped Always Allow from approval dialog",
                );
            }

            let dispatch = self.tools.dispatch(
                store,
                session_id,
                policy,
                sandbox,
                Some(kill_switch),
                &pending_call.tool_call_id,
                &pending_call.tool_name,
                &pending_call.arguments_json,
                true,
            )?;
            match dispatch {
                ToolDispatchOutcome::Executed {
                    output_json,
                    unified_diff,
                    checkpoint_id,
                    ..
                } => {
                    if let Some(cp) = checkpoint_id {
                        checkpoints_created.push(cp);
                    }
                    if let Some(diff) = unified_diff {
                        unified_diffs.push(diff);
                    }
                    let _ = store.append_event(EpisodicEventRecord {
                        session_id,
                        seq: 0,
                        timestamp_ms: now_ms(),
                        kind: EpisodicEventKind::ToolResult {
                            call_id: pending_call.tool_call_id.clone(),
                            tool_name: pending_call.tool_name.clone(),
                            ok: true,
                            output_json: output_json.clone(),
                        },
                        token_estimate: crate::context::estimate_tokens(&output_json).max(1),
                        git_ref: None,
                        artifact_path: None,
                    })?;
                }
                ToolDispatchOutcome::Denied { reason } => {
                    let _ = store.append_event(EpisodicEventRecord {
                        session_id,
                        seq: 0,
                        timestamp_ms: now_ms(),
                        kind: EpisodicEventKind::ToolResult {
                            call_id: pending_call.tool_call_id.clone(),
                            tool_name: pending_call.tool_name.clone(),
                            ok: false,
                            output_json: serde_json::json!({ "error": reason }).to_string(),
                        },
                        token_estimate: 16,
                        git_ref: None,
                        artifact_path: None,
                    })?;
                }
                ToolDispatchOutcome::AwaitingApproval { .. } => {}
            }
        }

        self.run_loop_internal(
            store,
            session_id,
            provider,
            endpoint,
            model_id,
            policy,
            sandbox,
            kill_switch,
            budget,
            plan,
            step_index.saturating_add(1),
            0,
            0.0,
            checkpoints_created,
            unified_diffs,
            None,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_loop_internal(
        &self,
        store: &AxionStore,
        session_id: IdBytes,
        provider: &DeterministicMockProvider,
        endpoint: &ProviderEndpoint,
        model_id: &str,
        policy: &PermissionPolicy,
        sandbox: &SandboxedExecutor,
        kill_switch: &KillSwitchCoordinator,
        budget: &AgentBudget,
        mut plan: AgentPlan,
        start_step: u32,
        mut tokens_used: u32,
        mut estimated_cost_usd: f64,
        mut checkpoints_created: Vec<String>,
        mut unified_diffs: Vec<String>,
        external_cancel: Option<CancellationSignal>,
        per_event_delay: Option<Duration>,
    ) -> Result<AgentTurnOutcome, ServiceError> {
        let turn_started = Instant::now();
        let turn_id = format!("agent-turn-{}", now_ms());
        let ks_signal = kill_switch.register_subsystem(
            SubsystemKind::Agent,
            turn_id.clone(),
            format!("Agent loop ({model_id})"),
            None,
        );

        let mut warnings = Vec::new();
        let effective_max_steps = if budget.budget_accounting_available {
            budget.max_steps
        } else {
            warnings.push(format!(
                "Budget accounting unavailable; enforcing conservative step limit ({CONSERVATIVE_FALLBACK_MAX_STEPS} steps)."
            ));
            budget.max_steps.min(CONSERVATIVE_FALLBACK_MAX_STEPS)
        };

        let mut step = start_step;
        let mut last_partial_text = String::new();

        loop {
            // 1. Pre-step budget enforcement (`REQ-006-04`, `AC-006-04`).
            if step >= effective_max_steps {
                kill_switch.unregister_subsystem(&turn_id);
                let kind = if budget.budget_accounting_available {
                    BudgetLimitKind::Steps
                } else {
                    BudgetLimitKind::ConservativeFallbackSteps
                };
                let hit = BudgetLimitHit {
                    kind,
                    observed: format!("{step} steps"),
                    limit: format!("{effective_max_steps} steps"),
                    report: format!(
                        "Turn stopped: step budget limit hit ({step}/{effective_max_steps} steps)."
                    ),
                };
                record_budget_notice(store, session_id, &hit)?;
                return Ok(AgentTurnOutcome::BudgetExceeded {
                    limit_hit: hit,
                    partial_text: last_partial_text,
                    plan,
                });
            }

            let elapsed_ms = u64::try_from(turn_started.elapsed().as_millis()).unwrap_or(0);
            if elapsed_ms >= budget.max_duration_ms {
                kill_switch.unregister_subsystem(&turn_id);
                let hit = BudgetLimitHit {
                    kind: BudgetLimitKind::Time,
                    observed: format!("{elapsed_ms} ms"),
                    limit: format!("{} ms", budget.max_duration_ms),
                    report: format!(
                        "Turn stopped: time budget exceeded ({elapsed_ms} ms >= {} ms).",
                        budget.max_duration_ms
                    ),
                };
                record_budget_notice(store, session_id, &hit)?;
                return Ok(AgentTurnOutcome::BudgetExceeded {
                    limit_hit: hit,
                    partial_text: last_partial_text,
                    plan,
                });
            }

            if budget.budget_accounting_available && tokens_used >= budget.max_tokens {
                kill_switch.unregister_subsystem(&turn_id);
                let hit = BudgetLimitHit {
                    kind: BudgetLimitKind::Tokens,
                    observed: format!("{tokens_used} tokens"),
                    limit: format!("{} tokens", budget.max_tokens),
                    report: format!(
                        "Turn stopped: token budget exceeded ({tokens_used} >= {} tokens).",
                        budget.max_tokens
                    ),
                };
                record_budget_notice(store, session_id, &hit)?;
                return Ok(AgentTurnOutcome::BudgetExceeded {
                    limit_hit: hit,
                    partial_text: last_partial_text,
                    plan,
                });
            }

            if budget.budget_accounting_available && estimated_cost_usd >= budget.max_cost_usd {
                kill_switch.unregister_subsystem(&turn_id);
                let hit = BudgetLimitHit {
                    kind: BudgetLimitKind::Cost,
                    observed: format!("${estimated_cost_usd:.4}"),
                    limit: format!("${:.4}", budget.max_cost_usd),
                    report: format!(
                        "Turn stopped: cost budget exceeded (${estimated_cost_usd:.4} >= ${:.4}).",
                        budget.max_cost_usd
                    ),
                };
                record_budget_notice(store, session_id, &hit)?;
                return Ok(AgentTurnOutcome::BudgetExceeded {
                    limit_hit: hit,
                    partial_text: last_partial_text,
                    plan,
                });
            }

            // 2. Assemble L1 context from `AxionStore`.
            let assembled = self.virtualizer.assemble_l1(
                store,
                session_id,
                "You are AXION's safe coding agent.",
                &[],
                &[],
            )?;
            let req = CanonicalRequest {
                provider_id: endpoint.provider_id.clone(),
                model_id: model_id.to_string(),
                system_prompt: Some(assembled.system_prompt),
                system_cache_control: false,
                previous_response_id: None,
                messages: assembled.messages,
                tools: self.tools.provider_tool_specs(),
                reasoning_effort: ReasoningEffort::Low,
                reasoning_budget_tokens: None,
                max_output_tokens: Some(1024),
                temperature: Some(0.0),
                stream: true,
                background: false,
            };

            // 3. Stream model turn off-thread with instant cancellation check (`AC-006-01`).
            let (tx, mut rx) = mpsc::channel(64);
            let provider_clone = provider.clone();
            let endpoint_clone = endpoint.clone();
            let stream_task = tokio::spawn(async move {
                provider_clone
                    .stream_request(&endpoint_clone, &req, tx)
                    .await
            });

            let mut step_text = String::new();
            let mut step_reasoning = String::new();
            let mut step_usage = UsageMetrics::default();
            let mut pending_calls: BTreeMap<usize, (String, String, String)> = BTreeMap::new();
            let mut was_cancelled = false;
            let mut cancel_started: Option<Instant> = None;

            loop {
                if ks_signal.is_cancelled()
                    || external_cancel
                        .as_ref()
                        .is_some_and(CancellationSignal::is_cancelled)
                {
                    was_cancelled = true;
                    cancel_started = Some(Instant::now());
                    stream_task.abort();
                    break;
                }

                let next_ev = tokio::select! {
                    biased;
                    () = ks_signal.cancelled() => {
                        was_cancelled = true;
                        cancel_started = Some(Instant::now());
                        stream_task.abort();
                        break;
                    }
                    () = async {
                        if let Some(ref ext) = external_cancel {
                            ext.cancelled().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        was_cancelled = true;
                        cancel_started = Some(Instant::now());
                        stream_task.abort();
                        break;
                    }
                    ev = rx.recv() => ev,
                };

                let Some(ev_res) = next_ev else {
                    break;
                };
                let ev = ev_res?;
                match ev {
                    CanonicalStreamEvent::TextDelta(delta) => {
                        step_text.push_str(&delta);
                        last_partial_text.push_str(&delta);
                    }
                    CanonicalStreamEvent::ReasoningDelta(r) => step_reasoning.push_str(&r),
                    CanonicalStreamEvent::ToolCallStart {
                        index,
                        tool_call_id,
                        tool_name,
                    } => {
                        pending_calls.insert(index, (tool_call_id, tool_name, String::new()));
                    }
                    CanonicalStreamEvent::ToolCallArgsDelta {
                        index,
                        arguments_delta,
                    } => {
                        if let Some(entry) = pending_calls.get_mut(&index) {
                            entry.2.push_str(&arguments_delta);
                        }
                    }
                    CanonicalStreamEvent::Usage(u) => {
                        step_usage.input_tokens =
                            step_usage.input_tokens.saturating_add(u.input_tokens);
                        step_usage.output_tokens =
                            step_usage.output_tokens.saturating_add(u.output_tokens);
                    }
                    CanonicalStreamEvent::Completed { .. }
                    | CanonicalStreamEvent::ResponseId(_)
                    | CanonicalStreamEvent::ThinkingSignature(_) => {}
                }

                if let Some(delay) = per_event_delay {
                    tokio::select! {
                        biased;
                        () = ks_signal.cancelled() => {
                            was_cancelled = true;
                            cancel_started = Some(Instant::now());
                            stream_task.abort();
                            break;
                        }
                        () = async {
                            if let Some(ref ext) = external_cancel {
                                ext.cancelled().await;
                            } else {
                                std::future::pending::<()>().await;
                            }
                        } => {
                            was_cancelled = true;
                            cancel_started = Some(Instant::now());
                            stream_task.abort();
                            break;
                        }
                        () = tokio::time::sleep(delay) => {}
                    }
                }
            }

            if was_cancelled {
                // Preserve partial transcript cleanly in `redb` (`AC-006-01`).
                if !step_text.is_empty() {
                    let _ = store.append_event(EpisodicEventRecord {
                        session_id,
                        seq: 0,
                        timestamp_ms: now_ms(),
                        kind: EpisodicEventKind::AssistantMessage {
                            text: format!("{step_text} [cancelled]"),
                            reasoning_summary: (!step_reasoning.is_empty())
                                .then_some(step_reasoning),
                            model_id: model_id.to_string(),
                        },
                        token_estimate: crate::context::estimate_tokens(&step_text).max(1),
                        git_ref: None,
                        artifact_path: None,
                    })?;
                }
                let _ = store.append_event(EpisodicEventRecord {
                    session_id,
                    seq: 0,
                    timestamp_ms: now_ms(),
                    kind: EpisodicEventKind::SystemNotice {
                        code: "AXION_ERR_CANCELLED".into(),
                        message: "Agent turn cancelled cleanly; partial transcript preserved."
                            .into(),
                    },
                    token_estimate: 8,
                    git_ref: None,
                    artifact_path: None,
                })?;
                kill_switch.unregister_subsystem(&turn_id);
                let elapsed = cancel_started
                    .map_or(0, |t| u64::try_from(t.elapsed().as_millis()).unwrap_or(0));
                return Ok(AgentTurnOutcome::Cancelled {
                    elapsed_ms: elapsed,
                    partial_text: last_partial_text,
                    forced_process_escalation: false,
                    session_usable: true,
                });
            }

            let _ = stream_task.await;

            // Update token & cost usage.
            let step_total_tokens = step_usage
                .input_tokens
                .saturating_add(step_usage.output_tokens);
            tokens_used = tokens_used.saturating_add(step_total_tokens);
            let caps = resolve_model_capabilities(model_id, None);
            if let CostEstimate::Known { usd, .. } =
                estimate_usage_cost(&step_usage, caps.pricing.as_ref())
            {
                estimated_cost_usd += usd;
            }

            // Persist assistant text if non-empty.
            if !step_text.is_empty() || pending_calls.is_empty() {
                let _ = store.append_event(EpisodicEventRecord {
                    session_id,
                    seq: 0,
                    timestamp_ms: now_ms(),
                    kind: EpisodicEventKind::AssistantMessage {
                        text: step_text.clone(),
                        reasoning_summary: (!step_reasoning.is_empty()).then_some(step_reasoning),
                        model_id: model_id.to_string(),
                    },
                    token_estimate: crate::context::estimate_tokens(&step_text).max(1),
                    git_ref: None,
                    artifact_path: None,
                })?;
            }

            // If model emitted no tool calls, mark plan completed and finish turn!
            if pending_calls.is_empty() {
                for task in &mut plan.tasks {
                    if task.status != PlanTaskStatus::Blocked {
                        task.status = PlanTaskStatus::Completed;
                    }
                }
                Self::save_plan(store, session_id, &plan)?;
                kill_switch.unregister_subsystem(&turn_id);
                return Ok(AgentTurnOutcome::Completed {
                    final_text: step_text,
                    steps_executed: step.saturating_add(1),
                    tokens_used,
                    estimated_cost_usd,
                    checkpoints_created,
                    unified_diffs,
                    plan,
                    warnings,
                });
            }

            // 4. Execute tool calls (checking permissions, sandbox, checkpoints, and cancellation).
            for (_, (call_id, tool_name, args_json)) in pending_calls {
                let _ = store.append_event(EpisodicEventRecord {
                    session_id,
                    seq: 0,
                    timestamp_ms: now_ms(),
                    kind: EpisodicEventKind::ToolInvocation {
                        call_id: call_id.clone(),
                        tool_name: tool_name.clone(),
                        args_json: redact_secrets(&args_json),
                    },
                    token_estimate: crate::context::estimate_tokens(&args_json).max(1),
                    git_ref: None,
                    artifact_path: None,
                })?;

                let dispatch = self.tools.dispatch(
                    store,
                    session_id,
                    policy,
                    sandbox,
                    Some(kill_switch),
                    &call_id,
                    &tool_name,
                    &args_json,
                    false,
                )?;

                match dispatch {
                    ToolDispatchOutcome::AwaitingApproval {
                        prompt,
                        pending_call,
                    } => {
                        kill_switch.unregister_subsystem(&turn_id);
                        Self::save_plan(store, session_id, &plan)?;
                        return Ok(AgentTurnOutcome::AwaitingApproval {
                            prompt,
                            pending_call,
                            step_index: step,
                            partial_text: last_partial_text,
                            plan,
                        });
                    }
                    ToolDispatchOutcome::Denied { reason } => {
                        let _ = store.append_event(EpisodicEventRecord {
                            session_id,
                            seq: 0,
                            timestamp_ms: now_ms(),
                            kind: EpisodicEventKind::ToolResult {
                                call_id,
                                tool_name,
                                ok: false,
                                output_json: serde_json::json!({ "denied": reason }).to_string(),
                            },
                            token_estimate: 16,
                            git_ref: None,
                            artifact_path: None,
                        })?;
                    }
                    ToolDispatchOutcome::Executed {
                        output_json,
                        unified_diff,
                        checkpoint_id,
                        ..
                    } => {
                        if let Some(cp) = checkpoint_id {
                            checkpoints_created.push(cp);
                        }
                        if let Some(diff) = unified_diff {
                            unified_diffs.push(diff);
                        }
                        let _ = store.append_event(EpisodicEventRecord {
                            session_id,
                            seq: 0,
                            timestamp_ms: now_ms(),
                            kind: EpisodicEventKind::ToolResult {
                                call_id,
                                tool_name,
                                ok: true,
                                output_json: output_json.clone(),
                            },
                            token_estimate: crate::context::estimate_tokens(&output_json).max(1),
                            git_ref: None,
                            artifact_path: None,
                        })?;
                    }
                }
            }

            // Advance visible plan progress after each completed tool step.
            if let Some(first_active) = plan
                .tasks
                .iter()
                .position(|t| t.status == PlanTaskStatus::InProgress)
            {
                plan.tasks[first_active].status = PlanTaskStatus::Completed;
                if let Some(next_task) = plan.tasks.get_mut(first_active + 1) {
                    next_task.status = PlanTaskStatus::InProgress;
                }
                Self::save_plan(store, session_id, &plan)?;
            }

            step = step.saturating_add(1);
        }
    }

    /// Captures a deterministic canonical event fixture from `session_id` (`REQ-006-05`, `AC-006-05`).
    pub fn record_session_fixture(
        store: &AxionStore,
        session_id: IdBytes,
        user_prompt: &str,
    ) -> Result<RecordedSessionFixture, ServiceError> {
        let events = store.list_events(session_id, 0, usize::MAX)?;
        let canonical_events = canonicalize_events_for_replay(&events);
        Ok(RecordedSessionFixture {
            source_session_hex: encode_hex(&session_id),
            user_prompt: user_prompt.to_string(),
            canonical_events,
        })
    }

    /// Replays a recorded fixture against [`DeterministicMockProvider`] into a fresh session and
    /// verifies byte-identical canonical event sequence (`AC-006-05`, `NFR-006-04`).
    ///
    /// On divergence (`REQ-006-05` §8 fallback), quarantines a divergence report artifact in `store`
    /// and reports the exact diverging event index.
    #[allow(clippy::too_many_arguments)]
    pub async fn replay_and_verify(
        &self,
        store: &AxionStore,
        replay_session_id: IdBytes,
        fixture: &RecordedSessionFixture,
        scripted_turns: Vec<ScriptedTurn>,
        endpoint: &ProviderEndpoint,
        model_id: &str,
        policy: &PermissionPolicy,
        sandbox: &SandboxedExecutor,
        kill_switch: &KillSwitchCoordinator,
        budget: &AgentBudget,
    ) -> Result<ReplayVerificationReport, ServiceError> {
        let mock = DeterministicMockProvider::with_turns(scripted_turns);
        let _ = self
            .run_turn_with_mock(
                store,
                replay_session_id,
                &mock,
                endpoint,
                model_id,
                &fixture.user_prompt,
                policy,
                sandbox,
                kill_switch,
                budget,
                None,
                None,
                None,
            )
            .await?;

        let replayed =
            canonicalize_events_for_replay(&store.list_events(replay_session_id, 0, usize::MAX)?);

        if replayed == fixture.canonical_events {
            return Ok(ReplayVerificationReport {
                deterministic: true,
                expected_event_count: fixture.canonical_events.len(),
                replayed_event_count: replayed.len(),
                divergence_index: None,
                divergence_detail: None,
                quarantine_artifact_hash: None,
            });
        }

        // REQ-006-05 §8 fallback: quarantine divergence artifact and report exact delta.
        let mut divergence_index = fixture.canonical_events.len().min(replayed.len());
        for (i, (exp, got)) in fixture
            .canonical_events
            .iter()
            .zip(replayed.iter())
            .enumerate()
        {
            if exp != got {
                divergence_index = i;
                break;
            }
        }
        let detail = format!(
            "Non-deterministic replay divergence at event index {divergence_index}: expected={:?}, got={:?}",
            fixture.canonical_events.get(divergence_index),
            replayed.get(divergence_index)
        );
        let quarantine_payload = serde_json::json!({
            "source_session": fixture.source_session_hex,
            "divergence_index": divergence_index,
            "detail": detail,
            "expected": fixture.canonical_events,
            "replayed": replayed,
        })
        .to_string();
        let hash = *blake3::hash(quarantine_payload.as_bytes()).as_bytes();
        store.put_meta(
            &format!("replay_quarantine:{}", encode_hex(&hash)),
            &quarantine_payload,
        )?;
        store.append_audit_log(
            Some(replay_session_id),
            "agent-replay",
            "replay_nondeterminism_quarantined",
            PermissionTier::WorkspaceWrite,
            "quarantined",
            &redact_secrets(&detail),
        )?;

        Ok(ReplayVerificationReport {
            deterministic: false,
            expected_event_count: fixture.canonical_events.len(),
            replayed_event_count: replayed.len(),
            divergence_index: Some(divergence_index),
            divergence_detail: Some(detail),
            quarantine_artifact_hash: Some(hash),
        })
    }
}

/// Normalizes persisted [`EpisodicEventRecord`]s into deterministic replay tokens (ignoring
/// wall-clock timestamps and random ULIDs/checkpoint IDs so replay comparison is exact).
#[must_use]
pub fn canonicalize_events_for_replay(events: &[EpisodicEventRecord]) -> Vec<CanonicalReplayEvent> {
    events
        .iter()
        .map(|ev| match &ev.kind {
            EpisodicEventKind::UserMessage { text, .. } => CanonicalReplayEvent {
                kind_tag: "user_message".into(),
                payload: text.clone(),
            },
            EpisodicEventKind::AssistantMessage {
                text,
                reasoning_summary,
                model_id,
            } => CanonicalReplayEvent {
                kind_tag: "assistant_message".into(),
                payload: format!(
                    "{model_id}|{}|{text}",
                    reasoning_summary.as_deref().unwrap_or("")
                ),
            },
            EpisodicEventKind::ToolInvocation {
                call_id,
                tool_name,
                args_json,
            } => CanonicalReplayEvent {
                kind_tag: "tool_invocation".into(),
                payload: format!("{call_id}|{tool_name}|{args_json}"),
            },
            EpisodicEventKind::ToolResult {
                call_id,
                tool_name,
                ok,
                output_json,
            } => CanonicalReplayEvent {
                kind_tag: "tool_result".into(),
                payload: format!(
                    "{call_id}|{tool_name}|{ok}|{}",
                    normalize_dynamic_ids(output_json)
                ),
            },
            EpisodicEventKind::SavepointCreated { reason, .. } => CanonicalReplayEvent {
                kind_tag: "savepoint_created".into(),
                payload: reason.clone(),
            },
            EpisodicEventKind::SavepointRestored { .. } => CanonicalReplayEvent {
                kind_tag: "savepoint_restored".into(),
                payload: "restored".into(),
            },
            EpisodicEventKind::ApprovalEvent { decision, .. } => CanonicalReplayEvent {
                kind_tag: "approval_event".into(),
                payload: decision.clone(),
            },
            EpisodicEventKind::CompactionMarker { generation, .. } => CanonicalReplayEvent {
                kind_tag: "compaction_marker".into(),
                payload: format!("gen-{generation}"),
            },
            EpisodicEventKind::SystemNotice { code, message } => CanonicalReplayEvent {
                kind_tag: "system_notice".into(),
                payload: format!("{code}|{message}"),
            },
        })
        .collect()
}

fn normalize_dynamic_ids(json_text: &str) -> String {
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return json_text.to_string();
    };
    if let Some(obj) = val.as_object_mut() {
        if obj.contains_key("checkpoint_id") {
            obj.insert(
                "checkpoint_id".into(),
                serde_json::Value::String("<checkpoint_id>".into()),
            );
        }
        if obj.contains_key("elapsed_ms") {
            obj.insert(
                "elapsed_ms".into(),
                serde_json::Value::String("<elapsed_ms>".into()),
            );
        }
    }
    val.to_string()
}

fn record_budget_notice(
    store: &AxionStore,
    session_id: IdBytes,
    hit: &BudgetLimitHit,
) -> Result<(), ServiceError> {
    let _ = store.append_event(EpisodicEventRecord {
        session_id,
        seq: 0,
        timestamp_ms: now_ms(),
        kind: EpisodicEventKind::SystemNotice {
            code: "AXION_ERR_BUDGET_EXCEEDED".into(),
            message: hit.report.clone(),
        },
        token_estimate: 16,
        git_ref: None,
        artifact_path: None,
    })?;
    Ok(())
}

fn plan_meta_key(session_id: IdBytes) -> String {
    format!("agent_plan:{}", encode_hex(&session_id))
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Helper building a quick canonical text-only assistant turn for replay & unit tests.
#[must_use]
pub fn scripted_text_turn(text: &str, input_tokens: u32, output_tokens: u32) -> ScriptedTurn {
    ScriptedTurn::Events(vec![
        CanonicalStreamEvent::ResponseId("mock_resp_final".into()),
        CanonicalStreamEvent::TextDelta(text.to_string()),
        CanonicalStreamEvent::Usage(UsageMetrics {
            input_tokens,
            output_tokens,
            cache_read_tokens: 0,
            cache_creation_tokens: 0,
            reasoning_tokens: 0,
        }),
        CanonicalStreamEvent::Completed {
            stop_reason: "stop".into(),
        },
    ])
}

/// Ensures `CanonicalMessage` import remains actively exposed for downstream callers.
#[must_use]
pub fn user_canonical_message(text: &str) -> CanonicalMessage {
    CanonicalMessage {
        role: MessageRole::User,
        parts: vec![ContentPart::Text {
            text: text.to_string(),
        }],
        cache_breakpoint: false,
    }
}
