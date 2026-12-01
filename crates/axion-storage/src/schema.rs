//! AXION Canonical Storage Contract (`03-contracts/schema.rs`)
//!
//! Single Source of Truth (SSOT) for `crates/axion-storage` backed by `redb` (2.x).
//! Every persistent table, composite key layout, secondary index, versioned value
//! envelope (`postcard` + `blake3`), migration boundary, and `redb::Savepoint`
//! rollback contract is declared here.
//!
//! # Invariants
//! - All entity IDs are 128-bit ULIDs encoded in big-endian `[u8; 16]` so range scans
//!   yield strict chronological order with zero string allocation.
//! - Every value stored as `&[u8]` MUST be wrapped in [`Envelope<T>`] encoded with
//!   `postcard` and integrity-checked with `blake3`.
//! - Plaintext API keys, OAuth tokens, and SSH secrets are FORBIDDEN in every table;
//!   store only opaque OS Keychain `secret_ref` identifiers (`INV-012`).
//! - Every durable DAG node with external side effects MUST record a `redb` persistent
//!   savepoint in [`TABLE_SAVEPOINTS`] before mutation (`INV-004`).

pub use axion_core::{
    ApprovalStatus, ExecutionMode, Hash32, IdBytes, PermissionTier, ReasoningEffort, ThemeMode,
    TimestampMs,
};
use redb::{MultimapTableDefinition, TableDefinition};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 4-byte magic prefix identifying AXION versioned `postcard` value envelopes.
pub const ENVELOPE_MAGIC: [u8; 4] = *b"AXN1";

/// Current monotonic schema version persisted under `TABLE_META["schema_version"]`.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Versioned binary value envelope stored inside every `redb` byte-slice value column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope<T> {
    /// Must equal [`ENVELOPE_MAGIC`].
    pub magic: [u8; 4],
    /// Record-level schema version for lossless forward migrations.
    pub schema_version: u32,
    /// `blake3` digest of `postcard::to_allocvec(&payload)` for corruption detection.
    pub checksum: Hash32,
    /// Strongly typed domain record.
    pub payload: T,
}

// ============================================================================
// 1. TABLE & MULTIMAP INDEX DEFINITIONS (SSOT)
// ============================================================================

/// Global singleton metadata (`"schema_version"`, `"installation_id"`, `"user_profile"`,
/// `"onboarding_state"`, `"app_settings"`).
pub const TABLE_META: TableDefinition<'static, &str, &[u8]> = TableDefinition::new("meta");

/// Registered local workspaces / repositories.
/// Key: `workspace_id` (`IdBytes`). Value: `Envelope<WorkspaceRecord>`.
pub const TABLE_WORKSPACES: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("workspaces");

/// Continuous zero-reset user sessions.
/// Key: `session_id` (`IdBytes`). Value: `Envelope<SessionRecord>`.
pub const TABLE_SESSIONS: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("sessions");

/// Secondary index: `workspace_id` -> `session_id`s.
pub const IDX_SESSIONS_BY_WORKSPACE: MultimapTableDefinition<'static, IdBytes, IdBytes> =
    MultimapTableDefinition::new("idx_sessions_by_workspace");

/// L2 Episodic Event Log (append-only, immutable during session).
/// Composite key: `(session_id, monotonic_seq)`. Value: `Envelope<EpisodicEventRecord>`.
pub const TABLE_EVENTS: TableDefinition<'static, (IdBytes, u64), &[u8]> =
    TableDefinition::new("episodic_events");

/// Context Virtualization lossless State Checkpoints produced by the Parallel Compactor.
/// Composite key: `(session_id, compaction_generation)`. Value: `Envelope<StateCheckpointRecord>`.
pub const TABLE_STATE_CHECKPOINTS: TableDefinition<'static, (IdBytes, u32), &[u8]> =
    TableDefinition::new("state_checkpoints");

/// L3 Semantic & Structural Memory (ADRs, user preferences, architectural facts, embeddings).
/// Key: `memory_id` (`IdBytes`). Value: `Envelope<SemanticMemoryRecord>`.
pub const TABLE_SEMANTIC_MEMORY: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("semantic_memory");

/// Secondary index: `workspace_id` -> `memory_id`s.
pub const IDX_MEMORY_BY_WORKSPACE: MultimapTableDefinition<'static, IdBytes, IdBytes> =
    MultimapTableDefinition::new("idx_memory_by_workspace");

/// Secondary index: normalized lowercase tag -> `memory_id`s.
pub const IDX_MEMORY_BY_TAG: MultimapTableDefinition<'static, &str, IdBytes> =
    MultimapTableDefinition::new("idx_memory_by_tag");

/// L4 Procedural Skill Bank (`SKILL.md`, Plugins, Slash Commands, Lifecycle Hooks, MCP servers).
/// Composite key: `(kind_discriminant, canonical_id)`. Value: `Envelope<ExtensionRecord>`.
pub const TABLE_SKILLS_AND_PROCEDURES: TableDefinition<'static, (u8, &str), &[u8]> =
    TableDefinition::new("skills_and_procedures");

/// Durable Execution DAG runs.
/// Key: `run_id` (`IdBytes`). Value: `Envelope<DagRunRecord>`.
pub const TABLE_DAG_RUNS: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("dag_runs");

/// Durable Execution DAG nodes.
/// Composite key: `(run_id, node_id)`. Value: `Envelope<DagNodeRecord>`.
pub const TABLE_DAG_NODES: TableDefinition<'static, (IdBytes, &str), &[u8]> =
    TableDefinition::new("dag_nodes");

/// Durable Execution DAG directed dependency edges: `(run_id, parent_node_id)` -> `child_node_id`.
pub const TABLE_DAG_EDGES: MultimapTableDefinition<'static, (IdBytes, &str), &str> =
    MultimapTableDefinition::new("dag_edges");

/// Persistent `redb::Savepoint` rollback registry paired with optional Git worktree commit hashes.
/// Key: `savepoint_record_id` (`IdBytes`). Value: `Envelope<SavepointRecord>`.
pub const TABLE_SAVEPOINTS: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("savepoints");

/// Secondary index: `run_id` -> `savepoint_record_id`s.
pub const IDX_SAVEPOINTS_BY_RUN: MultimapTableDefinition<'static, IdBytes, IdBytes> =
    MultimapTableDefinition::new("idx_savepoints_by_run");

/// Peer-to-Peer Agent Team executions.
/// Key: `team_run_id` (`IdBytes`). Value: `Envelope<TeamRunRecord>`.
pub const TABLE_TEAM_RUNS: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("team_runs");

/// Shared Blackboard versioned artifacts for Agent Teams.
/// Composite key: `(team_run_id, artifact_key, monotonic_version)`.
/// Value: `Envelope<BlackboardArtifactRecord>`.
pub const TABLE_BLACKBOARD: TableDefinition<'static, (IdBytes, &str, u64), &[u8]> =
    TableDefinition::new("team_blackboard");

/// Peer-to-Peer Agent Mailbox messages.
/// Composite key: `(team_run_id, recipient_role, monotonic_msg_seq)`.
/// Value: `Envelope<MailboxMessageRecord>`.
pub const TABLE_AGENT_MAILBOX: TableDefinition<'static, (IdBytes, &str, u64), &[u8]> =
    TableDefinition::new("team_mailbox");

/// Configured AI providers (stores opaque OS Keychain `secret_ref` only; NEVER raw keys).
/// Key: `provider_id` (`&str`, e.g. `"openai"`, `"anthropic"`, `"omniroute"`).
/// Value: `Envelope<ProviderRecord>`.
pub const TABLE_PROVIDERS: TableDefinition<'static, &str, &[u8]> =
    TableDefinition::new("ai_providers");

/// Configured AI models with capabilities and context window limits.
/// Composite key: `(provider_id, model_id)`. Value: `Envelope<ModelRecord>`.
pub const TABLE_MODELS: TableDefinition<'static, (&str, &str), &[u8]> =
    TableDefinition::new("ai_models");

/// Per-role model routing overrides (`"default"`, `"compactor"`, `"architect"`, `"implementer"`,
/// `"spec_auditor"`, `"qa_verifier"`, `"office_specialist"`, `"researcher"`).
/// Value: `Envelope<RoleRouteRecord>`.
pub const TABLE_ROLE_ROUTING: TableDefinition<'static, &str, &[u8]> =
    TableDefinition::new("ai_role_routing");

/// Structural Code Intelligence Graph (Tree-sitter AST + Code Property Graph) nodes.
/// Composite key: `(workspace_id, symbol_node_id)`. Value: `Envelope<CodeGraphNodeRecord>`.
pub const TABLE_CODEGRAPH_NODES: TableDefinition<'static, (IdBytes, u64), &[u8]> =
    TableDefinition::new("codegraph_nodes");

/// Code Property Graph / Call / Import / Data-Flow edges.
/// Composite key: `(workspace_id, source_node_id)`. Value: `Envelope<CodeGraphEdgeRecord>`.
pub const TABLE_CODEGRAPH_EDGES: MultimapTableDefinition<'static, (IdBytes, u64), &[u8]> =
    MultimapTableDefinition::new("codegraph_edges");

/// Secondary index: `(workspace_id, relative_file_path)` -> `symbol_node_id`s.
pub const IDX_CODEGRAPH_BY_FILE: MultimapTableDefinition<'static, (IdBytes, &str), u64> =
    MultimapTableDefinition::new("idx_codegraph_by_file");

/// Secondary index: `(workspace_id, symbol_name)` -> `symbol_node_id`s.
pub const IDX_CODEGRAPH_BY_SYMBOL: MultimapTableDefinition<'static, (IdBytes, &str), u64> =
    MultimapTableDefinition::new("idx_codegraph_by_symbol");

/// File content hash cache for incremental Tree-sitter re-indexing.
/// Composite key: `(workspace_id, relative_file_path)`. Value: `Hash32`.
pub const TABLE_CODEGRAPH_FILE_HASHES: TableDefinition<'static, (IdBytes, &str), Hash32> =
    TableDefinition::new("codegraph_file_hashes");

/// Structural Document Intelligence Graph (`.xlsx` formula DAG, `.docx`, `.pptx`, `.pdf`, `.tex`, Parquet).
/// Composite key: `(workspace_id, doc_node_id)`. Value: `Envelope<DocGraphNodeRecord>`.
pub const TABLE_DOCGRAPH_NODES: TableDefinition<'static, (IdBytes, u64), &[u8]> =
    TableDefinition::new("docgraph_nodes");

/// Secondary index: `(workspace_id, relative_doc_path)` -> `doc_node_id`s.
pub const IDX_DOCGRAPH_BY_PATH: MultimapTableDefinition<'static, (IdBytes, &str), u64> =
    MultimapTableDefinition::new("idx_docgraph_by_path");

/// Scheduled and event-driven automation definitions.
/// Key: `automation_id` (`IdBytes`). Value: `Envelope<AutomationRecord>`.
pub const TABLE_AUTOMATIONS: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("automations");

/// Execution history for Mission Control (`Recently Delivered`, `Unread`, `All Tasks`).
/// Composite key: `(automation_id, run_id)`. Value: `Envelope<AutomationRunRecord>`.
pub const TABLE_AUTOMATION_RUNS: TableDefinition<'static, (IdBytes, IdBytes), &[u8]> =
    TableDefinition::new("automation_runs");

/// Human-in-the-Loop (HITL) approval queue surfaced in Mission Control (`Needs Your Action`).
/// Key: `approval_id` (`IdBytes`). Value: `Envelope<ApprovalRecord>`.
pub const TABLE_APPROVAL_QUEUE: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("approval_queue");

/// Provisioned mobile virtual devices (Android AVDs, macOS Simulators, Remote iOS Bridges, Cloud).
/// Key: `device_id` (`&str`). Value: `Envelope<RuntimeDeviceRecord>`.
pub const TABLE_RUNTIME_DEVICES: TableDefinition<'static, &str, &[u8]> =
    TableDefinition::new("runtime_devices");

/// Immutable append-only security, permission, tool execution, and kill-switch audit trail.
/// Key: monotonic `u64` audit sequence. Value: `Envelope<AuditLogRecord>`.
pub const TABLE_AUDIT_LOG: TableDefinition<'static, u64, &[u8]> = TableDefinition::new("audit_log");

/// Materialized message projections rebuilt from `TABLE_EVENTS` (Feature 003 / REQ-003-02).
/// Composite key: `(session_id, monotonic_seq)`. Value: `Envelope<MaterializedMessageView>`.
pub const TABLE_MESSAGE_VIEWS: TableDefinition<'static, (IdBytes, u64), &[u8]> =
    TableDefinition::new("message_views");

/// Content-addressed artifact metadata index (Feature 003 / REQ-003-03).
/// Key: `blake3` 32-byte digest. Value: `Envelope<ArtifactIndexRecord>`.
pub const TABLE_ARTIFACT_INDEX: TableDefinition<'static, Hash32, &[u8]> =
    TableDefinition::new("artifact_index");

/// Inverted token search index for cross-session message search (Feature 003 / REQ-003-04).
/// Key: normalized lowercase token (`&str`). Values: `(session_id, event_seq)` postings.
pub const IDX_EVENT_SEARCH: MultimapTableDefinition<'static, &str, (IdBytes, u64)> =
    MultimapTableDefinition::new("idx_event_search");

/// Materialized message projection derived from `TABLE_EVENTS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterializedMessageView {
    pub session_id: IdBytes,
    pub seq: u64,
    pub role: String,
    pub text: String,
    pub timestamp_ms: TimestampMs,
}

/// Content-addressed artifact index entry pointing to a deduplicated blob file on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactIndexRecord {
    pub hash: Hash32,
    pub hash_hex: String,
    pub relative_path: String,
    pub byte_len: u64,
    pub mime_type: String,
    pub created_at_ms: TimestampMs,
}

// ============================================================================
// 2. CANONICAL PERSISTED RECORD TYPES
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingStateRecord {
    pub completed: bool,
    pub skipped: bool,
    pub current_step: u8, // 1..=5
    pub display_name: String,
    pub ui_language: String,
    pub theme_mode: ThemeMode,
    pub default_workspace_id: Option<IdBytes>,
    pub domain_focus_packs: Vec<DomainPack>,
    pub default_permission_tier: PermissionTier,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainPack {
    Coding,
    Mobile,
    Web,
    DesktopQa,
    OfficeReports,
    AcademicPapers,
    Automations,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceRecord {
    pub workspace_id: IdBytes,
    pub name: String,
    pub root_path: String,
    pub git_initialized: bool,
    pub default_branch: Option<String>,
    pub focus_packs: Vec<DomainPack>,
    pub project_scripts: Vec<ProjectScript>,
    pub created_at_ms: TimestampMs,
    pub last_opened_at_ms: TimestampMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectScript {
    pub name: String,
    pub command: String,
    pub cwd_relative: Option<String>,
}

/// Per-session UI dock & transcript scroll state persisted across restarts
/// (`REQ-009-03`, `AC-009-03`, `AC-009-05`, `NFR-009-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUiStateRecord {
    pub session_id: IdBytes,
    /// Canonical dock tab id: `"files" | "changes" | "terminal" | "browser" | "emulator" | "tasks" | "artifacts"`.
    pub active_dock_tab: String,
    /// Right dock width in logical pixels (clamped `280..=720`).
    pub dock_width_px: u32,
    pub dock_open: bool,
    /// Whether live streaming auto-scrolls to the bottom (`NFR-009-04`).
    pub scroll_at_bottom: bool,
    pub scroll_offset_px: i32,
    pub updated_at_ms: TimestampMs,
}

impl SessionUiStateRecord {
    /// Canonical list of the 7 right-dock tab IDs required by `REQ-009-03` / `AC-009-03`.
    pub const DOCK_TABS: [&'static str; 7] = [
        "files",
        "changes",
        "terminal",
        "browser",
        "emulator",
        "tasks",
        "artifacts",
    ];

    /// Minimum persisted dock width in logical pixels.
    pub const MIN_DOCK_WIDTH_PX: u32 = 280;

    /// Maximum persisted dock width in logical pixels.
    pub const MAX_DOCK_WIDTH_PX: u32 = 720;

    /// Constructs default UI state for `session_id`.
    #[must_use]
    pub fn default_for(session_id: IdBytes, updated_at_ms: TimestampMs) -> Self {
        Self {
            session_id,
            active_dock_tab: "files".to_string(),
            dock_width_px: 440,
            dock_open: true,
            scroll_at_bottom: true,
            scroll_offset_px: 0,
            updated_at_ms,
        }
    }

    /// Clamps `dock_width_px` and normalizes `active_dock_tab` onto the 7 supported dock tabs.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.dock_width_px = self
            .dock_width_px
            .clamp(Self::MIN_DOCK_WIDTH_PX, Self::MAX_DOCK_WIDTH_PX);
        if !Self::DOCK_TABS.contains(&self.active_dock_tab.as_str()) {
            self.active_dock_tab = "files".to_string();
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub session_id: IdBytes,
    pub workspace_id: Option<IdBytes>,
    pub title: String,
    pub execution_mode: ExecutionMode,
    pub permission_tier: PermissionTier,
    pub active_provider_id: String,
    pub active_model_id: String,
    pub reasoning_effort: ReasoningEffort,
    /// Current L1 context window usage metrics for the Context Virtualization Health Pill.
    pub l1_tokens_used: u32,
    pub l1_tokens_budget: u32,
    pub compaction_generation: u32,
    pub last_event_seq: u64,
    pub unread: bool,
    pub archived: bool,
    pub created_at_ms: TimestampMs,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodicEventRecord {
    pub session_id: IdBytes,
    pub seq: u64,
    pub timestamp_ms: TimestampMs,
    pub kind: EpisodicEventKind,
    pub token_estimate: u32,
    /// Optional Git commit or worktree diff reference for lossless replay.
    pub git_ref: Option<String>,
    /// Optional binary artifact path under `~/.axion/artifacts/<session_id>/`.
    pub artifact_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EpisodicEventKind {
    UserMessage {
        text: String,
        attachments: Vec<String>,
    },
    AssistantMessage {
        text: String,
        reasoning_summary: Option<String>,
        model_id: String,
    },
    ToolInvocation {
        call_id: String,
        tool_name: String,
        args_json: String,
    },
    ToolResult {
        call_id: String,
        tool_name: String,
        ok: bool,
        output_json: String,
    },
    CompactionMarker {
        generation: u32,
        compacted_up_to_seq: u64,
        checkpoint_checksum: Hash32,
    },
    SavepointCreated {
        savepoint_id: IdBytes,
        reason: String,
    },
    SavepointRestored {
        savepoint_id: IdBytes,
        reason: String,
    },
    ApprovalEvent {
        approval_id: IdBytes,
        decision: String,
    },
    SystemNotice {
        code: String,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateCheckpointRecord {
    pub session_id: IdBytes,
    pub generation: u32,
    pub compacted_up_to_seq: u64,
    pub created_at_ms: TimestampMs,
    /// Executive structured summary injected into L1 after rotation.
    pub executive_summary: String,
    /// Verified file hashes of all files mutated or inspected in this session.
    pub verified_file_hashes: BTreeMap<String, Hash32>,
    /// Key code/document symbol summaries preserved verbatim across compaction.
    pub symbol_digests: Vec<String>,
    /// Active architectural/user invariants that MUST never be forgotten.
    pub active_invariants: Vec<String>,
    /// Unfinished DAG run/node references carried into the next context generation.
    pub pending_dag_refs: Vec<String>,
    /// Estimated L1 tokens occupied by this checkpoint.
    pub checkpoint_tokens: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticMemoryRecord {
    pub memory_id: IdBytes,
    pub workspace_id: Option<IdBytes>,
    pub kind: SemanticMemoryKind,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    /// Quantized f32->i16 or compact embedding vector for local cosine retrieval.
    pub embedding_q16: Vec<i16>,
    pub source_session_id: Option<IdBytes>,
    pub created_at_ms: TimestampMs,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SemanticMemoryKind {
    Adr,
    ArchitecturalInvariant,
    UserPreference,
    DomainFact,
    PitfallFix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionRecord {
    pub canonical_id: String,
    pub kind: ExtensionKind,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub source_path: String,
    pub config_json: String,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ExtensionKind {
    Skill = 1,
    Plugin = 2,
    McpServer = 3,
    SlashCommand = 4,
    LifecycleHook = 5,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DagRunRecord {
    pub run_id: IdBytes,
    pub session_id: IdBytes,
    pub workspace_id: Option<IdBytes>,
    pub goal: String,
    pub status: DagNodeStatus,
    pub created_at_ms: TimestampMs,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DagNodeRecord {
    pub run_id: IdBytes,
    pub node_id: String,
    pub title: String,
    pub assigned_role: AgentRole,
    pub status: DagNodeStatus,
    pub pre_savepoint_id: Option<IdBytes>,
    pub git_worktree_path: Option<String>,
    pub git_lane_branch: Option<String>,
    pub verify_cmd: Option<String>,
    pub attempts: u32,
    pub max_attempts: u32,
    pub last_error_code: Option<String>,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DagNodeStatus {
    Pending,
    Ready,
    Running,
    Verifying,
    AwaitingApproval,
    Completed,
    Failed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentRole {
    Architect,
    Implementer,
    SpecAuditor,
    VisualQaVerifier,
    OfficeDataSpecialist,
    Researcher,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavepointRecord {
    pub savepoint_record_id: IdBytes,
    pub run_id: IdBytes,
    pub node_id: String,
    /// Handle returned by `redb::WriteTransaction::persistent_savepoint()`.
    pub redb_persistent_savepoint_id: u64,
    /// Optional Git HEAD commit SHA before the lane/node mutated files.
    pub git_head_sha: Option<String>,
    pub label: String,
    pub created_at_ms: TimestampMs,
    pub restored_at_ms: Option<TimestampMs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamRunRecord {
    pub team_run_id: IdBytes,
    pub session_id: IdBytes,
    pub dag_run_id: IdBytes,
    pub active_roles: Vec<AgentRole>,
    pub critique_round: u32,
    pub max_critique_rounds: u32,
    pub status: DagNodeStatus,
    pub created_at_ms: TimestampMs,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackboardArtifactRecord {
    pub team_run_id: IdBytes,
    pub artifact_key: String,
    pub version: u64,
    pub author_role: AgentRole,
    pub mime_type: String,
    pub content_utf8: String,
    pub content_hash: Hash32,
    pub created_at_ms: TimestampMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxMessageRecord {
    pub team_run_id: IdBytes,
    pub msg_seq: u64,
    pub sender_role: AgentRole,
    pub recipient_role: AgentRole,
    pub kind: MailboxMessageKind,
    pub subject: String,
    pub body_json: String,
    pub blackboard_refs: Vec<(String, u64)>,
    pub acknowledged: bool,
    pub created_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MailboxMessageKind {
    Proposal,
    Critique,
    VerificationPass,
    VerificationReject,
    Handoff,
    Escalation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderRecord {
    pub provider_id: String,
    pub display_name: String,
    pub is_builtin: bool,
    pub enabled: bool,
    pub base_url: String,
    pub api_protocol: ApiProtocol,
    /// Opaque OS Keychain handle (e.g. `"axion.provider.anthropic"`). NEVER raw API key.
    pub secret_ref: Option<String>,
    pub custom_headers: BTreeMap<String, String>,
    pub last_health_ok: Option<bool>,
    pub last_health_checked_ms: Option<TimestampMs>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApiProtocol {
    OpenAiChatCompletions,
    AnthropicMessages,
    OpenAiResponses,
    GoogleGeminiNative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRecord {
    pub provider_id: String,
    pub model_id: String,
    pub display_name: String,
    pub enabled: bool,
    pub context_window_tokens: u32,
    pub max_output_tokens: u32,
    pub supports_vision: bool,
    pub supports_tools: bool,
    pub supports_reasoning: bool,
    pub supports_prompt_caching: bool,
    pub supports_stateful_responses: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleRouteRecord {
    pub role_key: String,
    pub provider_id: String,
    pub model_id: String,
    pub reasoning_effort: ReasoningEffort,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeGraphNodeRecord {
    pub node_id: u64,
    pub workspace_id: IdBytes,
    pub relative_path: String,
    pub language: String,
    pub symbol_name: String,
    pub symbol_kind: CodeSymbolKind,
    pub start_line: u32,
    pub end_line: u32,
    pub signature: String,
    pub file_hash: Hash32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeSymbolKind {
    Module,
    Struct,
    Enum,
    Trait,
    Interface,
    Class,
    Function,
    Method,
    Constant,
    Component,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeGraphEdgeRecord {
    pub source_node_id: u64,
    pub target_node_id: u64,
    pub edge_kind: CodeEdgeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeEdgeKind {
    Calls,
    Imports,
    Implements,
    Inherits,
    ReadsType,
    MutatesState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocGraphNodeRecord {
    pub node_id: u64,
    pub workspace_id: IdBytes,
    pub relative_path: String,
    pub format: DocFormat,
    /// e.g., `"Sheet1!C14"`, `"Slide 3"`, `"Section 2.1"`, `"Table:revenue"`.
    pub locator: String,
    pub summary: String,
    /// Formula or dependency refs (for `.xlsx` DAG and BibTeX citation refs).
    pub dependencies: Vec<String>,
    pub file_hash: Hash32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocFormat {
    Xlsx,
    Docx,
    Pptx,
    Pdf,
    Latex,
    Typst,
    CsvParquet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationRecord {
    pub automation_id: IdBytes,
    pub workspace_id: Option<IdBytes>,
    pub name: String,
    pub prompt_template: String,
    pub trigger: AutomationTrigger,
    pub execution_mode: ExecutionMode,
    pub permission_tier: PermissionTier,
    pub enabled: bool,
    pub last_run_at_ms: Option<TimestampMs>,
    pub next_run_at_ms: Option<TimestampMs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutomationTrigger {
    Cron {
        expression: String,
        timezone: String,
    },
    FileWatch {
        glob_patterns: Vec<String>,
    },
    GitEvent {
        event_name: String,
    },
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationRunRecord {
    pub run_id: IdBytes,
    pub automation_id: IdBytes,
    pub session_id: IdBytes,
    pub title: String,
    pub attribution: String,
    pub trigger_label: String,
    pub status: DagNodeStatus,
    pub unread: bool,
    pub started_at_ms: TimestampMs,
    pub finished_at_ms: Option<TimestampMs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRecord {
    pub approval_id: IdBytes,
    pub session_id: IdBytes,
    pub dag_run_id: Option<IdBytes>,
    pub dag_node_id: Option<String>,
    pub title: String,
    pub risk_summary: String,
    pub requested_action_json: String,
    pub required_tier: PermissionTier,
    pub status: ApprovalStatus,
    pub created_at_ms: TimestampMs,
    pub resolved_at_ms: Option<TimestampMs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeDeviceRecord {
    pub device_id: String,
    pub kind: RuntimeDeviceKind,
    pub display_name: String,
    pub target_spec_json: String,
    pub last_status: String,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeDeviceKind {
    AndroidAvd,
    AndroidPhysicalScrcpy,
    IosLocalSimctl,
    IosRemoteMacBridge,
    IosCloudAdapter,
    DesktopVirtualDisplay,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogRecord {
    pub seq: u64,
    pub timestamp_ms: TimestampMs,
    pub session_id: Option<IdBytes>,
    pub actor: String,
    pub event_type: String,
    pub permission_tier: PermissionTier,
    pub outcome: String,
    pub detail_json: String,
}

// ============================================================================
// 3. SAVEPOINT ROLLBACK & ACID MIGRATION CONTRACTS
// ============================================================================

/// Declares when `axion-storage` MUST emit a `redb::WriteTransaction::persistent_savepoint()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavepointBoundary {
    /// Before a DAG node executes filesystem, Git, browser, mobile, desktop, or office mutations.
    PreDagNodeMutation,
    /// Before merging an isolated Git worktree back into the primary workspace branch.
    PreWorktreeMerge,
    /// Before running an automated schema migration step.
    PreSchemaMigration,
}

/// Transactional contract implemented by `crates/axion-storage`.
pub trait SavepointContract {
    type Error;

    /// Creates a `redb` persistent savepoint and indexes it in [`TABLE_SAVEPOINTS`].
    fn create_savepoint(
        &self,
        boundary: SavepointBoundary,
        run_id: IdBytes,
        node_id: &str,
        git_head_sha: Option<String>,
        label: &str,
    ) -> Result<SavepointRecord, Self::Error>;

    /// Restores the `redb` database state to the recorded persistent savepoint via
    /// `WriteTransaction::get_persistent_savepoint` + `WriteTransaction::restore_savepoint`,
    /// preserving audit evidence in [`TABLE_AUDIT_LOG`] in a follow-up commit.
    fn restore_savepoint(&self, savepoint_record_id: IdBytes) -> Result<(), Self::Error>;

    /// Prunes superseded persistent savepoints older than retention policy once runs complete.
    fn prune_completed_savepoints(&self, run_id: IdBytes) -> Result<usize, Self::Error>;
}

/// Forward-only ACID migration contract executed inside `axion-storage::open_and_migrate`.
pub trait MigrationStep: Send + Sync {
    fn source_version(&self) -> u32;
    fn target_version(&self) -> u32;
    fn description(&self) -> &'static str;
    fn apply(&self, txn: &redb::WriteTransaction) -> Result<(), String>;
}
