//! Incremental `redb`-persisted Bounded 3-Layer Code Property Graph (CPG), revisioned symbol
//! index, corruption recovery, and Blast-Radius engine (`Feature 018`, `ADR-0016`, closes `#2`).
//!
//! Resolves all three R00/R12 baseline defects:
//! 1. Eliminates bare-name call-edge broadcasting (lexical scope -> explicit import -> unique
//!    same-directory -> optional LSP `textDocument/definition` -> explicit `CallsUnresolved`).
//! 2. Prunes ALL stale nodes, secondary indexes, outgoing edges, incoming edges, and deleted
//!    files atomically on every incremental reindex.
//! 3. Avoids O(repo bytes) full re-reads via racy-safe `(file_len, mtime_nanos)` stat caching
//!    and O(changed files) `index_changed_files`.

use crate::CodeGraphError;
use crate::lsp::LspClient;
use crate::parser::{
    ExtractedCallSite, ImportedBinding, LocalDefUse, ParsedFile, language_for_path,
    parse_source_file,
};
use axion_storage::schema::{
    CodeEdgeKind, CodeGraphEdgeRecord, CodeGraphNodeRecord, CodeSymbolKind, Hash32,
    IDX_CODEGRAPH_BY_FILE, IDX_CODEGRAPH_BY_SYMBOL, IdBytes, TABLE_CODEGRAPH_EDGES,
    TABLE_CODEGRAPH_FILE_HASHES, TABLE_CODEGRAPH_NODES,
};
use axion_storage::{AxionStore, decode_envelope, encode_envelope};
use ignore::WalkBuilder;
use redb::{MultimapTableDefinition, ReadableMultimapTable, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Workspace monotonic revision & background index status (`ADR-0016`, `REQ-018-02` §8).
pub const TABLE_CODEGRAPH_REVISION: TableDefinition<'static, IdBytes, &[u8]> =
    TableDefinition::new("codegraph_revision_v1");

/// Per-file stat + revision + line count cache avoiding full re-reads on unchanged files.
pub const TABLE_CODEGRAPH_FILE_STAT: TableDefinition<'static, (IdBytes, &str), &[u8]> =
    TableDefinition::new("codegraph_file_stat_v1");

/// Bounded 3-layer CPG edges (`Contains`, `Declares`, `Calls`, `Imports`, `CallsUnresolved`,
/// `DataflowLocal`) stamped with `revision` (`ADR-0016`).
pub const TABLE_CODEGRAPH_CPG_EDGES: MultimapTableDefinition<'static, (IdBytes, u64), &[u8]> =
    MultimapTableDefinition::new("codegraph_cpg_edges_v1");

/// Bounded 3-layer CPG edge taxonomy (`ADR-0016`, G2 A-035).
/// Explicitly excludes interprocedural dataflow, points-to, alias, and taint analysis in v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpgEdgeKind {
    /// Layer 1 structural containment (type/module/impl -> nested symbol).
    Contains,
    /// Layer 1 declaration relationship (file/container -> declared symbol).
    Declares,
    /// Layer 2 resolved call edge (lexical or LSP verified).
    Calls,
    /// Layer 2 resolved import dependency edge.
    Imports,
    /// Layer 2 unresolved/ambiguous call site (never broadcast by bare name).
    CallsUnresolved,
    /// Layer 3 intraprocedural def-use within one function body (`dataflow_local`).
    DataflowLocal,
}

/// How a CPG edge was resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeResolutionSource {
    TreeSitterAst,
    LexicalSameFile,
    LexicalImport,
    LexicalUniqueModule,
    LspDefinition,
    UnresolvedMarker,
}

/// Versioned CPG edge persisted in `TABLE_CODEGRAPH_CPG_EDGES`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpgEdgeRecord {
    pub source_node_id: u64,
    pub target_node_id: Option<u64>,
    pub target_name: String,
    pub edge_kind: CpgEdgeKind,
    pub resolved_by: EdgeResolutionSource,
    pub line: u32,
    pub revision: u64,
    pub detail: Option<String>,
}

/// Persisted stat cache record per workspace file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FileStatRecord {
    file_len: u64,
    mtime_nanos: u128,
    file_hash: Hash32,
    revision: u64,
    line_count: u32,
}

/// Workspace index revision & background progress state (`ADR-0016`, `REQ-018-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WorkspaceRevisionState {
    pub current_revision: u64,
    pub last_complete_revision: u64,
    pub indexing_in_progress: bool,
    pub files_indexed: usize,
    pub files_total: usize,
    pub total_lines: u64,
}

/// Background indexing fallback progress summary (`REQ-018-02` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundIndexProgress {
    pub budget_exceeded: bool,
    pub serving_last_complete_revision: u64,
    pub files_processed: usize,
    pub files_total: usize,
    pub stats: IndexStats,
}

/// Query depth indicator surfacing degraded precision when LSP is absent (`REQ-018-01` §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueryDepth {
    LspAndTreeSitter { lsp_server: String },
    TreeSitterReduced { reason: String },
}

/// Summary metrics returned by [`CodeGraphEngine::index_workspace`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStats {
    pub files_scanned: usize,
    pub files_reparsed: usize,
    pub files_skipped_stat: usize,
    pub files_deleted: usize,
    pub files_generated_skipped: usize,
    pub symbol_count: usize,
    pub edge_count: usize,
    pub unresolved_call_count: usize,
    pub revision: u64,
    pub total_lines: u64,
    pub elapsed_ms: u64,
}

/// Surgical code slice returned by [`CodeGraphEngine::get_symbol_slice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeSymbolSlice {
    pub node_id: u64,
    pub relative_path: String,
    pub symbol_name: String,
    pub symbol_kind: String,
    pub start_line: u32,
    pub end_line: u32,
    pub source_excerpt: String,
}

/// Transitive impact analysis returned by [`CodeGraphEngine::compute_blast_radius`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlastRadiusReport {
    pub root_symbol: String,
    pub affected_files: Vec<String>,
    pub affected_symbols: Vec<String>,
    pub edge_count: usize,
}

/// Structured 3-layer CPG query response (`AC-018-01`, `untrusted_data: true`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpgQueryResult {
    pub query_symbol: String,
    pub revision: u64,
    pub query_depth: QueryDepth,
    pub definitions: Vec<SymbolDefinitionInfo>,
    pub incoming_callers: Vec<SymbolReferenceInfo>,
    pub outgoing_calls: Vec<CpgEdgeRecord>,
    pub unresolved_calls: Vec<CpgEdgeRecord>,
    pub structural_edges: Vec<CpgEdgeRecord>,
    pub import_edges: Vec<CpgEdgeRecord>,
    pub local_def_use: Vec<CpgEdgeRecord>,
    pub elapsed_ms: u64,
    pub untrusted_data: bool,
}

/// Single symbol definition metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolDefinitionInfo {
    pub node_id: u64,
    pub relative_path: String,
    pub language: String,
    pub symbol_name: String,
    pub symbol_kind: String,
    pub start_line: u32,
    pub end_line: u32,
    pub signature: String,
}

/// Caller / reference site pointing to a queried symbol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolReferenceInfo {
    pub caller_node_id: u64,
    pub caller_symbol: String,
    pub caller_path: String,
    pub line: u32,
    pub resolved_by: EdgeResolutionSource,
}

/// Index corruption health check & automatic recovery report (`NFR-018-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndexHealthReport {
    Healthy {
        revision: u64,
        nodes_verified: usize,
        edges_verified: usize,
    },
    Recovered {
        corrupt_records_found: usize,
        dangling_edges_found: usize,
        rebuilt_revision: u64,
        rebuilt_symbols: usize,
    },
}

/// Incremental Tree-sitter + Bounded 3-Layer CPG engine backed by `AxionStore` (`redb`).
pub struct CodeGraphEngine;

struct PendingSymbolWork {
    node_id: u64,
    relative_path: String,
    symbol_name: String,
    parent_symbol: Option<String>,
    call_sites: Vec<ExtractedCallSite>,
    def_use_edges: Vec<LocalDefUse>,
    import_bindings: Vec<ImportedBinding>,
}

impl CodeGraphEngine {
    /// Scans `root_path` respecting `.gitignore`, uses racy-safe `(len, mtime)` stat caching +
    /// BLAKE3 hashes when `incremental == true`, prunes deleted/stale nodes & edges, and persists
    /// the bounded 3-layer CPG into `redb`.
    pub fn index_workspace(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
        incremental: bool,
    ) -> Result<IndexStats, CodeGraphError> {
        Self::index_workspace_with_lsp(store, workspace_id, root_path, incremental, None)
    }

    /// Same as [`Self::index_workspace`] with an optional active [`LspClient`] for resolving
    /// ambiguous cross-module calls via `textDocument/definition`.
    pub fn index_workspace_with_lsp(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
        incremental: bool,
        lsp_client: Option<&mut dyn LspClient>,
    ) -> Result<IndexStats, CodeGraphError> {
        let started = Instant::now();
        let _write_guard = store.lock_writer();

        let (existing_hashes, existing_stats, mut next_node_id, prev_rev) =
            read_workspace_snapshot(store, workspace_id)?;
        let now_nanos = current_unix_nanos();

        let mut files_scanned = 0usize;
        let mut files_reparsed = 0usize;
        let mut files_skipped_stat = 0usize;
        let mut files_generated_skipped = 0usize;
        let mut seen_on_disk: HashSet<String> = HashSet::new();
        let mut newly_parsed: Vec<(String, FileStatRecord, ParsedFile)> = Vec::new();
        let mut total_lines_acc: u64 = 0;

        for entry in WalkBuilder::new(root_path).hidden(false).build().flatten() {
            let path = entry.path();
            if !path.is_file() || language_for_path(path).is_none() {
                continue;
            }
            let rel = normalize_rel_path(root_path, path);
            if should_ignore_rel_path(&rel) {
                continue;
            }
            files_scanned += 1;
            seen_on_disk.insert(rel.clone());

            let meta = fs::metadata(path)
                .map_err(|err| CodeGraphError::Parse(format!("stat {}: {err}", path.display())))?;
            let file_len = meta.len();
            let mtime_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());

            // Racy-safe stat fast-skip (avoids O(repo bytes) disk read & hash when unchanged).
            if incremental
                && let Some(prev) = existing_stats.get(&rel)
                && prev.file_len == file_len
                && prev.mtime_nanos == mtime_nanos
                && now_nanos.saturating_sub(mtime_nanos) > 2_000_000_000
            {
                files_skipped_stat += 1;
                total_lines_acc = total_lines_acc.saturating_add(u64::from(prev.line_count));
                continue;
            }

            let source = fs::read_to_string(path)
                .map_err(|err| CodeGraphError::Parse(format!("{}: {err}", path.display())))?;
            let file_hash = *blake3::hash(source.as_bytes()).as_bytes();

            if incremental && existing_hashes.get(&rel) == Some(&file_hash) {
                let lc = existing_stats.get(&rel).map_or_else(
                    || u32::try_from(source.lines().count()).unwrap_or(0),
                    |s| s.line_count,
                );
                total_lines_acc = total_lines_acc.saturating_add(u64::from(lc));
                continue;
            }

            if let Some(parsed) = parse_source_file(path, &source)? {
                if parsed.is_generated {
                    files_generated_skipped += 1;
                    continue;
                }
                files_reparsed += 1;
                total_lines_acc = total_lines_acc.saturating_add(u64::from(parsed.line_count));
                let stat_rec = FileStatRecord {
                    file_len,
                    mtime_nanos,
                    file_hash,
                    revision: prev_rev.current_revision.saturating_add(1),
                    line_count: parsed.line_count,
                };
                newly_parsed.push((rel, stat_rec, parsed));
            }
        }

        // Detect deleted files that were previously indexed (`Issue #2` stale-edge fix).
        let deleted_files: Vec<String> = existing_hashes
            .keys()
            .filter(|rel| !seen_on_disk.contains(*rel))
            .cloned()
            .collect();
        let files_deleted = deleted_files.len();

        let new_revision =
            if newly_parsed.is_empty() && deleted_files.is_empty() && prev_rev.current_revision > 0
            {
                prev_rev.current_revision
            } else {
                prev_rev.current_revision.saturating_add(1)
            };

        apply_incremental_mutations(
            store,
            workspace_id,
            &mut next_node_id,
            new_revision,
            newly_parsed,
            deleted_files,
            files_scanned,
            total_lines_acc,
            false,
            lsp_client,
        )?;

        let (symbol_count, edge_count, unresolved_call_count) =
            read_workspace_counts(store, workspace_id)?;

        Ok(IndexStats {
            files_scanned,
            files_reparsed,
            files_skipped_stat,
            files_deleted,
            files_generated_skipped,
            symbol_count,
            edge_count,
            unresolved_call_count,
            revision: new_revision,
            total_lines: total_lines_acc,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
        })
    }

    /// True O(changed files) incremental updater (`REQ-018-02`, `NFR-018-01`, `< 1s` per file):
    /// reparses or deletes ONLY the specified relative paths without walking unchanged repo files!
    pub fn index_changed_files(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
        changed_relative_paths: &[&str],
        lsp_client: Option<&mut dyn LspClient>,
    ) -> Result<IndexStats, CodeGraphError> {
        let started = Instant::now();
        let _write_guard = store.lock_writer();
        let (_, existing_stats, mut next_node_id, prev_rev) =
            read_workspace_snapshot(store, workspace_id)?;

        let mut files_reparsed = 0usize;
        let mut files_generated_skipped = 0usize;
        let mut newly_parsed = Vec::new();
        let mut deleted_files = Vec::new();
        let new_revision = prev_rev.current_revision.saturating_add(1);
        let mut total_lines = prev_rev.total_lines;

        for raw_rel in changed_relative_paths {
            let rel = raw_rel.replace('\\', "/");
            let full = root_path.join(&rel);
            if let Some(prev) = existing_stats.get(&rel) {
                total_lines = total_lines.saturating_sub(u64::from(prev.line_count));
            }
            if !full.is_file() {
                deleted_files.push(rel);
                continue;
            }
            if language_for_path(&full).is_none() {
                continue;
            }
            let meta = fs::metadata(&full)
                .map_err(|err| CodeGraphError::Parse(format!("stat {}: {err}", full.display())))?;
            let mtime_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            let source = fs::read_to_string(&full)
                .map_err(|err| CodeGraphError::Parse(format!("{}: {err}", full.display())))?;
            let file_hash = *blake3::hash(source.as_bytes()).as_bytes();
            if let Some(parsed) = parse_source_file(&full, &source)? {
                if parsed.is_generated {
                    files_generated_skipped += 1;
                    deleted_files.push(rel);
                    continue;
                }
                files_reparsed += 1;
                total_lines = total_lines.saturating_add(u64::from(parsed.line_count));
                newly_parsed.push((
                    rel,
                    FileStatRecord {
                        file_len: meta.len(),
                        mtime_nanos,
                        file_hash,
                        revision: new_revision,
                        line_count: parsed.line_count,
                    },
                    parsed,
                ));
            }
        }

        let files_deleted = deleted_files.len();
        apply_incremental_mutations(
            store,
            workspace_id,
            &mut next_node_id,
            new_revision,
            newly_parsed,
            deleted_files,
            prev_rev.files_total.max(changed_relative_paths.len()),
            total_lines,
            false,
            lsp_client,
        )?;

        let (symbol_count, edge_count, unresolved_call_count) =
            read_workspace_counts(store, workspace_id)?;

        Ok(IndexStats {
            files_scanned: changed_relative_paths.len(),
            files_reparsed,
            files_skipped_stat: 0,
            files_deleted,
            files_generated_skipped,
            symbol_count,
            edge_count,
            unresolved_call_count,
            revision: new_revision,
            total_lines,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
        })
    }

    /// Budget-bounded indexer (`REQ-018-02` §8): if scanning exceeds `max_budget_ms`, marks
    /// `indexing_in_progress = true` with progress telemetry while keeping `last_complete_revision`
    /// intact so queries continue serving from the last complete index without blocking.
    pub fn index_workspace_with_budget(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
        max_budget_ms: u64,
    ) -> Result<BackgroundIndexProgress, CodeGraphError> {
        let started = Instant::now();
        let _write_guard = store.lock_writer();
        let (_, _, mut next_node_id, prev_rev) = read_workspace_snapshot(store, workspace_id)?;

        let all_files: Vec<PathBuf> = WalkBuilder::new(root_path)
            .hidden(false)
            .build()
            .flatten()
            .map(|e| e.into_path())
            .filter(|p| {
                p.is_file()
                    && language_for_path(p).is_some()
                    && !should_ignore_rel_path(&normalize_rel_path(root_path, p))
            })
            .collect();

        let files_total = all_files.len();
        let mut newly_parsed = Vec::new();
        let mut budget_exceeded = false;
        let mut total_lines = prev_rev.total_lines;
        let next_rev = prev_rev.current_revision.saturating_add(1);

        for (idx, path) in all_files.iter().enumerate() {
            if idx > 0 && u64::try_from(started.elapsed().as_millis()).unwrap_or(0) >= max_budget_ms
            {
                budget_exceeded = true;
                break;
            }
            let rel = normalize_rel_path(root_path, path);
            let source = fs::read_to_string(path)
                .map_err(|e| CodeGraphError::Parse(format!("{}: {e}", path.display())))?;
            let file_hash = *blake3::hash(source.as_bytes()).as_bytes();
            if let Some(parsed) = parse_source_file(path, &source)?
                && !parsed.is_generated
            {
                total_lines = total_lines.saturating_add(u64::from(parsed.line_count));
                newly_parsed.push((
                    rel,
                    FileStatRecord {
                        file_len: u64::try_from(source.len()).unwrap_or(0),
                        mtime_nanos: current_unix_nanos(),
                        file_hash,
                        revision: next_rev,
                        line_count: parsed.line_count,
                    },
                    parsed,
                ));
            }
        }

        let files_processed = newly_parsed.len();
        apply_incremental_mutations(
            store,
            workspace_id,
            &mut next_node_id,
            if budget_exceeded {
                prev_rev.current_revision
            } else {
                next_rev
            },
            if budget_exceeded {
                Vec::new()
            } else {
                newly_parsed
            },
            Vec::new(),
            files_total,
            total_lines,
            budget_exceeded,
            None,
        )?;

        let (symbol_count, edge_count, unresolved_call_count) =
            read_workspace_counts(store, workspace_id)?;
        let rev_state = Self::revision_state(store, workspace_id)?;

        Ok(BackgroundIndexProgress {
            budget_exceeded,
            serving_last_complete_revision: rev_state.last_complete_revision,
            files_processed,
            files_total,
            stats: IndexStats {
                files_scanned: files_processed,
                files_reparsed: if budget_exceeded { 0 } else { files_processed },
                files_skipped_stat: 0,
                files_deleted: 0,
                files_generated_skipped: 0,
                symbol_count,
                edge_count,
                unresolved_call_count,
                revision: rev_state.last_complete_revision,
                total_lines,
                elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            },
        })
    }

    /// Reads the current workspace revision & background-indexing state (`ADR-0016`).
    pub fn revision_state(
        store: &AxionStore,
        workspace_id: IdBytes,
    ) -> Result<WorkspaceRevisionState, CodeGraphError> {
        let rtxn = store
            .database()
            .begin_read()
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let Ok(tbl) = rtxn.open_table(TABLE_CODEGRAPH_REVISION) else {
            return Ok(WorkspaceRevisionState::default());
        };
        let Some(guard) = tbl
            .get(workspace_id)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
        else {
            return Ok(WorkspaceRevisionState::default());
        };
        Ok(decode_envelope::<WorkspaceRevisionState>(guard.value())?.payload)
    }

    /// Queries the bounded 3-layer CPG for a symbol (`AC-018-01`): returns definitions, incoming
    /// callers/references, outgoing resolved calls, unresolved call markers, structural edges,
    /// imports, and intraprocedural `dataflow_local` edges, tagged with `QueryDepth` & `untrusted_data: true`.
    pub fn query_cpg(
        store: &AxionStore,
        workspace_id: IdBytes,
        symbol_name: &str,
        lsp_client: Option<&mut dyn LspClient>,
    ) -> Result<CpgQueryResult, CodeGraphError> {
        let started = Instant::now();
        let rev_state = Self::revision_state(store, workspace_id)?;
        let query_depth = match lsp_client {
            Some(client) if client.is_healthy() => QueryDepth::LspAndTreeSitter {
                lsp_server: client.server_name().to_string(),
            },
            Some(client) => QueryDepth::TreeSitterReduced {
                reason: format!(
                    "LSP '{}' unhealthy/crashed; serving Tree-sitter lexical CPG",
                    client.server_name()
                ),
            },
            None => QueryDepth::TreeSitterReduced {
                reason: "No LSP server active; serving Tree-sitter lexical CPG (reduced cross-type depth)".into(),
            },
        };

        let rtxn = store
            .database()
            .begin_read()
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let by_sym = rtxn
            .open_multimap_table(IDX_CODEGRAPH_BY_SYMBOL)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let nodes_tbl = rtxn
            .open_table(TABLE_CODEGRAPH_NODES)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let cpg_tbl = rtxn.open_multimap_table(TABLE_CODEGRAPH_CPG_EDGES).ok();

        let mut def_ids = HashSet::new();
        let mut definitions = Vec::new();
        for entry in by_sym
            .get((workspace_id, symbol_name))
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
        {
            let nid = entry
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
                .value();
            if let Some(guard) = nodes_tbl
                .get((workspace_id, nid))
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            {
                let rec = decode_envelope::<CodeGraphNodeRecord>(guard.value())?.payload;
                def_ids.insert(nid);
                definitions.push(SymbolDefinitionInfo {
                    node_id: rec.node_id,
                    relative_path: rec.relative_path,
                    language: rec.language,
                    symbol_name: rec.symbol_name,
                    symbol_kind: format!("{:?}", rec.symbol_kind),
                    start_line: rec.start_line,
                    end_line: rec.end_line,
                    signature: rec.signature,
                });
            }
        }

        let mut outgoing_calls = Vec::new();
        let mut unresolved_calls = Vec::new();
        let mut structural_edges = Vec::new();
        let mut import_edges = Vec::new();
        let mut local_def_use = Vec::new();
        let mut incoming_callers = Vec::new();

        if let Some(cpg) = cpg_tbl {
            // Outgoing edges for matched definitions (O(1) key lookup per definition).
            for &nid in &def_ids {
                for v in cpg
                    .get((workspace_id, nid))
                    .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
                {
                    let guard = v.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    let edge = decode_envelope::<CpgEdgeRecord>(guard.value())?.payload;
                    match edge.edge_kind {
                        CpgEdgeKind::Calls => outgoing_calls.push(edge),
                        CpgEdgeKind::CallsUnresolved => unresolved_calls.push(edge),
                        CpgEdgeKind::Contains | CpgEdgeKind::Declares => {
                            structural_edges.push(edge)
                        }
                        CpgEdgeKind::Imports => import_edges.push(edge),
                        CpgEdgeKind::DataflowLocal => local_def_use.push(edge),
                    }
                }
            }

            // Incoming callers targeting any of the matched definitions.
            if !def_ids.is_empty() {
                for entry in cpg
                    .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
                    .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
                {
                    let (_, vals) =
                        entry.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    for v in vals {
                        let guard =
                            v.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                        let edge = decode_envelope::<CpgEdgeRecord>(guard.value())?.payload;
                        if edge.edge_kind == CpgEdgeKind::Calls
                            && edge
                                .target_node_id
                                .is_some_and(|tid| def_ids.contains(&tid))
                            && let Some(caller_guard) = nodes_tbl
                                .get((workspace_id, edge.source_node_id))
                                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
                        {
                            let caller =
                                decode_envelope::<CodeGraphNodeRecord>(caller_guard.value())?
                                    .payload;
                            incoming_callers.push(SymbolReferenceInfo {
                                caller_node_id: caller.node_id,
                                caller_symbol: caller.symbol_name,
                                caller_path: caller.relative_path,
                                line: edge.line,
                                resolved_by: edge.resolved_by,
                            });
                        }
                    }
                }
            }
        }

        Ok(CpgQueryResult {
            query_symbol: symbol_name.to_string(),
            revision: rev_state
                .last_complete_revision
                .max(rev_state.current_revision),
            query_depth,
            definitions,
            incoming_callers,
            outgoing_calls,
            unresolved_calls,
            structural_edges,
            import_edges,
            local_def_use,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            untrusted_data: true,
        })
    }

    /// Detects corrupted `postcard` envelopes or dangling edges in `redb` (`NFR-018-04`) and
    /// automatically wipes & rebuilds the workspace index cleanly from `root_path`.
    pub fn verify_and_recover_index(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
    ) -> Result<IndexHealthReport, CodeGraphError> {
        let mut corrupt_records_found = 0usize;
        let mut dangling_edges_found = 0usize;
        let mut valid_nodes: HashSet<u64> = HashSet::new();
        let mut edges_verified = 0usize;

        {
            let rtxn = store
                .database()
                .begin_read()
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let nodes_tbl = rtxn
                .open_table(TABLE_CODEGRAPH_NODES)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            for entry in nodes_tbl
                .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            {
                let (k, v) = entry.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                if decode_envelope::<CodeGraphNodeRecord>(v.value()).is_ok() {
                    valid_nodes.insert(k.value().1);
                } else {
                    corrupt_records_found += 1;
                }
            }

            let edges_tbl = rtxn
                .open_multimap_table(TABLE_CODEGRAPH_EDGES)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            for entry in edges_tbl
                .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            {
                let (k, vals) =
                    entry.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                let src_id = k.value().1;
                for v in vals {
                    let guard = v.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    match decode_envelope::<CodeGraphEdgeRecord>(guard.value()) {
                        Ok(env) => {
                            edges_verified += 1;
                            if !valid_nodes.contains(&src_id)
                                || !valid_nodes.contains(&env.payload.target_node_id)
                            {
                                dangling_edges_found += 1;
                            }
                        }
                        Err(_) => corrupt_records_found += 1,
                    }
                }
            }
        }

        if corrupt_records_found == 0 && dangling_edges_found == 0 {
            let rev = Self::revision_state(store, workspace_id)?.current_revision;
            return Ok(IndexHealthReport::Healthy {
                revision: rev,
                nodes_verified: valid_nodes.len(),
                edges_verified,
            });
        }

        // Wipe corrupted workspace entries atomically, then rebuild cleanly from disk.
        wipe_workspace_index(store, workspace_id)?;
        let rebuilt = Self::index_workspace(store, workspace_id, root_path, false)?;
        Ok(IndexHealthReport::Recovered {
            corrupt_records_found,
            dangling_edges_found,
            rebuilt_revision: rebuilt.revision,
            rebuilt_symbols: rebuilt.symbol_count,
        })
    }

    /// Populates a deterministic **1,000,000-line** repository scale fixture (`file_count` files ×
    /// `lines_per_file` lines) directly into `redb` to benchmark `AC-018-03` query budgets cleanly
    /// on CI runners without burning minutes writing 1,000 tiny files to NTFS/APFS.
    pub fn index_synthetic_scale_fixture(
        store: &AxionStore,
        workspace_id: IdBytes,
        file_count: usize,
        symbols_per_file: usize,
        lines_per_file: u32,
    ) -> Result<IndexStats, CodeGraphError> {
        let started = Instant::now();
        let _write_guard = store.lock_writer();
        let write_txn = store
            .database()
            .begin_write()
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;

        let mut next_node_id = 1u64;
        let mut total_symbols = 0usize;
        let mut total_edges = 0usize;
        let total_lines = (file_count as u64).saturating_mul(u64::from(lines_per_file));
        let rev = 1u64;

        {
            let mut nodes_tbl = write_txn
                .open_table(TABLE_CODEGRAPH_NODES)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut by_file = write_txn
                .open_multimap_table(IDX_CODEGRAPH_BY_FILE)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut by_sym = write_txn
                .open_multimap_table(IDX_CODEGRAPH_BY_SYMBOL)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut hashes_tbl = write_txn
                .open_table(TABLE_CODEGRAPH_FILE_HASHES)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut edges_tbl = write_txn
                .open_multimap_table(TABLE_CODEGRAPH_EDGES)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut cpg_tbl = write_txn
                .open_multimap_table(TABLE_CODEGRAPH_CPG_EDGES)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut stat_tbl = write_txn
                .open_table(TABLE_CODEGRAPH_FILE_STAT)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            let mut rev_tbl = write_txn
                .open_table(TABLE_CODEGRAPH_REVISION)
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;

            let mut prev_file_entry_node: Option<u64> = None;

            for f_idx in 0..file_count {
                let rel = format!("crates/mod_{:04}/src/file_{:04}.rs", f_idx / 25, f_idx);
                let file_hash = *blake3::hash(rel.as_bytes()).as_bytes();
                let mut first_sym_id = None;

                for s_idx in 0..symbols_per_file {
                    let node_id = next_node_id;
                    next_node_id += 1;
                    if first_sym_id.is_none() {
                        first_sym_id = Some(node_id);
                    }
                    let sym_name = format!("fn_m{:04}_s{:02}", f_idx, s_idx);
                    let start_line = u32::try_from(s_idx * 10 + 1).unwrap_or(1);
                    let rec = CodeGraphNodeRecord {
                        node_id,
                        workspace_id,
                        relative_path: rel.clone(),
                        language: "rust".into(),
                        symbol_name: sym_name.clone(),
                        symbol_kind: CodeSymbolKind::Function,
                        start_line,
                        end_line: start_line + 8,
                        signature: format!("pub fn {sym_name}(x: i64) -> i64"),
                        file_hash,
                    };
                    let encoded = encode_envelope(&rec)?;
                    nodes_tbl
                        .insert((workspace_id, node_id), encoded.as_slice())
                        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    by_file
                        .insert((workspace_id, rel.as_str()), node_id)
                        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    by_sym
                        .insert((workspace_id, sym_name.as_str()), node_id)
                        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    total_symbols += 1;

                    // Wire a clean chain edge within every 10th file for realistic call graph hops.
                    if s_idx == 0
                        && let Some(prev_id) = prev_file_entry_node
                        && f_idx % 10 != 0
                    {
                        let edge = CodeGraphEdgeRecord {
                            source_node_id: node_id,
                            target_node_id: prev_id,
                            edge_kind: CodeEdgeKind::Calls,
                        };
                        let eb = encode_envelope(&edge)?;
                        edges_tbl
                            .insert((workspace_id, node_id), eb.as_slice())
                            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                        let cpg_edge = CpgEdgeRecord {
                            source_node_id: node_id,
                            target_node_id: Some(prev_id),
                            target_name: format!("fn_m{:04}_s00", f_idx - 1),
                            edge_kind: CpgEdgeKind::Calls,
                            resolved_by: EdgeResolutionSource::LexicalImport,
                            line: start_line + 2,
                            revision: rev,
                            detail: None,
                        };
                        let cb = encode_envelope(&cpg_edge)?;
                        cpg_tbl
                            .insert((workspace_id, node_id), cb.as_slice())
                            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                        total_edges += 1;
                    }
                }

                prev_file_entry_node = first_sym_id;
                hashes_tbl
                    .insert((workspace_id, rel.as_str()), file_hash)
                    .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                let st_bytes = encode_envelope(&FileStatRecord {
                    file_len: u64::from(lines_per_file) * 24,
                    mtime_nanos: 1,
                    file_hash,
                    revision: rev,
                    line_count: lines_per_file,
                })?;
                stat_tbl
                    .insert((workspace_id, rel.as_str()), st_bytes.as_slice())
                    .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
            }

            let rev_bytes = encode_envelope(&WorkspaceRevisionState {
                current_revision: rev,
                last_complete_revision: rev,
                indexing_in_progress: false,
                files_indexed: file_count,
                files_total: file_count,
                total_lines,
            })?;
            rev_tbl
                .insert(workspace_id, rev_bytes.as_slice())
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        }

        write_txn
            .commit()
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;

        Ok(IndexStats {
            files_scanned: file_count,
            files_reparsed: file_count,
            files_skipped_stat: 0,
            files_deleted: 0,
            files_generated_skipped: 0,
            symbol_count: total_symbols,
            edge_count: total_edges,
            unresolved_call_count: 0,
            revision: rev,
            total_lines,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
        })
    }

    /// Fetches exact symbol line slices matching `symbol_query` bounded by `max_tokens`.
    pub fn get_symbol_slice(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
        symbol_query: &str,
        max_tokens: usize,
    ) -> Result<Vec<CodeSymbolSlice>, CodeGraphError> {
        let rtxn = store
            .database()
            .begin_read()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let by_sym = rtxn
            .open_multimap_table(IDX_CODEGRAPH_BY_SYMBOL)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let nodes_tbl = rtxn
            .open_table(TABLE_CODEGRAPH_NODES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

        let mut slices = Vec::new();
        let mut tokens_used = 0usize;

        for entry in by_sym
            .get((workspace_id, symbol_query))
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        {
            let node_id = entry
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                .value();
            let Some(guard) = nodes_tbl
                .get((workspace_id, node_id))
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
            else {
                continue;
            };
            let rec = decode_envelope::<CodeGraphNodeRecord>(guard.value())?.payload;
            let full_path = root_path.join(&rec.relative_path);
            let content = fs::read_to_string(&full_path)
                .map_err(|err| CodeGraphError::Parse(format!("{}: {err}", full_path.display())))?;
            let lines: Vec<&str> = content.lines().collect();
            let start_idx = usize::try_from(rec.start_line.saturating_sub(1)).unwrap_or(0);
            let end_idx = usize::try_from(rec.end_line)
                .unwrap_or(lines.len())
                .min(lines.len());
            if start_idx >= end_idx {
                continue;
            }
            let excerpt = lines[start_idx..end_idx].join("\n");
            let tok = excerpt.len().div_ceil(4);
            if !slices.is_empty() && tokens_used.saturating_add(tok) > max_tokens {
                break;
            }
            tokens_used = tokens_used.saturating_add(tok);
            slices.push(CodeSymbolSlice {
                node_id: rec.node_id,
                relative_path: rec.relative_path,
                symbol_name: rec.symbol_name,
                symbol_kind: format!("{:?}", rec.symbol_kind),
                start_line: rec.start_line,
                end_line: rec.end_line,
                source_excerpt: excerpt,
            });
        }

        Ok(slices)
    }

    /// Computes transitive callers/impacted symbols up to `max_depth` hops from `symbol_node_id`.
    pub fn compute_blast_radius(
        store: &AxionStore,
        workspace_id: IdBytes,
        symbol_node_id: u64,
        max_depth: usize,
    ) -> Result<BlastRadiusReport, CodeGraphError> {
        let rtxn = store
            .database()
            .begin_read()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let nodes_tbl = rtxn
            .open_table(TABLE_CODEGRAPH_NODES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let edges_tbl = rtxn
            .open_multimap_table(TABLE_CODEGRAPH_EDGES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

        // Build reverse adjacency map scoped strictly to `workspace_id`.
        let mut callers_of: HashMap<u64, Vec<u64>> = HashMap::new();
        for entry in edges_tbl
            .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        {
            let (_, vals) =
                entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            for v in vals {
                let guard = v.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                let edge = decode_envelope::<CodeGraphEdgeRecord>(guard.value())?.payload;
                callers_of
                    .entry(edge.target_node_id)
                    .or_default()
                    .push(edge.source_node_id);
            }
        }

        let root_name = nodes_tbl
            .get((workspace_id, symbol_node_id))
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
            .and_then(|g| decode_envelope::<CodeGraphNodeRecord>(g.value()).ok())
            .map(|e| e.payload.symbol_name)
            .unwrap_or_default();

        let mut visited: HashSet<u64> = HashSet::from([symbol_node_id]);
        let mut queue: VecDeque<(u64, usize)> = VecDeque::from([(symbol_node_id, 0)]);
        let mut affected_files: BTreeSet<String> = BTreeSet::new();
        let mut affected_symbols: Vec<String> = Vec::new();
        let mut traversed_edges = 0usize;

        while let Some((curr, depth)) = queue.pop_front() {
            if depth >= max_depth {
                continue;
            }
            if let Some(callers) = callers_of.get(&curr) {
                for &caller_id in callers {
                    traversed_edges += 1;
                    if visited.insert(caller_id) {
                        if let Some(guard) = nodes_tbl
                            .get((workspace_id, caller_id))
                            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                        {
                            let rec =
                                decode_envelope::<CodeGraphNodeRecord>(guard.value())?.payload;
                            affected_files.insert(rec.relative_path);
                            affected_symbols.push(rec.symbol_name);
                        }
                        queue.push_back((caller_id, depth + 1));
                    }
                }
            }
        }

        affected_symbols.sort();
        Ok(BlastRadiusReport {
            root_symbol: root_name,
            affected_files: affected_files.into_iter().collect(),
            affected_symbols,
            edge_count: traversed_edges,
        })
    }
}

// ============================================================================
// Atomic incremental mutation + lexical/LSP call resolution + stale edge pruning
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn apply_incremental_mutations(
    store: &AxionStore,
    workspace_id: IdBytes,
    next_node_id: &mut u64,
    new_revision: u64,
    newly_parsed: Vec<(String, FileStatRecord, ParsedFile)>,
    deleted_files: Vec<String>,
    files_total: usize,
    total_lines: u64,
    indexing_in_progress: bool,
    mut lsp_client: Option<&mut dyn LspClient>,
) -> Result<(), CodeGraphError> {
    let write_txn = store
        .database()
        .begin_write()
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

    {
        let mut nodes_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_NODES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut by_file = write_txn
            .open_multimap_table(IDX_CODEGRAPH_BY_FILE)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut by_sym = write_txn
            .open_multimap_table(IDX_CODEGRAPH_BY_SYMBOL)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut hashes_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_FILE_HASHES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut edges_tbl = write_txn
            .open_multimap_table(TABLE_CODEGRAPH_EDGES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut cpg_tbl = write_txn
            .open_multimap_table(TABLE_CODEGRAPH_CPG_EDGES)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut stat_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_FILE_STAT)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        let mut rev_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_REVISION)
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

        // Track ALL removed node_ids so we prune both outgoing AND incoming stale edges (`Issue #2`).
        let mut removed_node_ids: HashSet<u64> = HashSet::new();
        let mut files_to_clear: Vec<String> = deleted_files.clone();
        for (rel, _, _) in &newly_parsed {
            files_to_clear.push(rel.clone());
        }

        for rel in &files_to_clear {
            let old_ids: Vec<u64> = by_file
                .get((workspace_id, rel.as_str()))
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                .filter_map(|res| res.ok().map(|v| v.value()))
                .collect();

            for old_id in old_ids {
                removed_node_ids.insert(old_id);
                if let Some(old_val) = nodes_tbl
                    .remove((workspace_id, old_id))
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                    && let Ok(env) = decode_envelope::<CodeGraphNodeRecord>(old_val.value())
                {
                    let _ = by_sym.remove((workspace_id, env.payload.symbol_name.as_str()), old_id);
                }
                let _ = by_file.remove((workspace_id, rel.as_str()), old_id);
                let _ = edges_tbl.remove_all((workspace_id, old_id));
                let _ = cpg_tbl.remove_all((workspace_id, old_id));
            }
        }

        for del_rel in &deleted_files {
            let _ = hashes_tbl.remove((workspace_id, del_rel.as_str()));
            let _ = stat_tbl.remove((workspace_id, del_rel.as_str()));
        }

        // Sweep and delete any incoming edges pointing to removed node_ids (`Issue #2`).
        if !removed_node_ids.is_empty() {
            let mut stale_legacy: Vec<(u64, Vec<u8>)> = Vec::new();
            for entry in edges_tbl
                .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            {
                let (k, vals) =
                    entry.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                let src_id = k.value().1;
                for v in vals {
                    let g = v.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    if let Ok(env) = decode_envelope::<CodeGraphEdgeRecord>(g.value())
                        && removed_node_ids.contains(&env.payload.target_node_id)
                    {
                        stale_legacy.push((src_id, g.value().to_vec()));
                    }
                }
            }
            for (src_id, raw) in stale_legacy {
                let _ = edges_tbl.remove((workspace_id, src_id), raw.as_slice());
            }

            let mut stale_cpg: Vec<(u64, Vec<u8>)> = Vec::new();
            for entry in cpg_tbl
                .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            {
                let (k, vals) =
                    entry.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                let src_id = k.value().1;
                for v in vals {
                    let g = v.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                    if let Ok(env) = decode_envelope::<CpgEdgeRecord>(g.value())
                        && env
                            .payload
                            .target_node_id
                            .is_some_and(|tid| removed_node_ids.contains(&tid))
                    {
                        stale_cpg.push((src_id, g.value().to_vec()));
                    }
                }
            }
            for (src_id, raw) in stale_cpg {
                let _ = cpg_tbl.remove((workspace_id, src_id), raw.as_slice());
            }
        }

        // Insert fresh symbol nodes for every reparsed file.
        let mut pending_work: Vec<PendingSymbolWork> = Vec::new();
        for (rel, stat_rec, parsed) in newly_parsed {
            for sym in parsed.symbols {
                let node_id = *next_node_id;
                *next_node_id = next_node_id.saturating_add(1);
                let rec = CodeGraphNodeRecord {
                    node_id,
                    workspace_id,
                    relative_path: rel.clone(),
                    language: parsed.language.clone(),
                    symbol_name: sym.name.clone(),
                    symbol_kind: sym.kind,
                    start_line: sym.start_line,
                    end_line: sym.end_line,
                    signature: sym.signature,
                    file_hash: stat_rec.file_hash,
                };
                let encoded = encode_envelope(&rec)?;
                nodes_tbl
                    .insert((workspace_id, node_id), encoded.as_slice())
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                by_file
                    .insert((workspace_id, rel.as_str()), node_id)
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                by_sym
                    .insert((workspace_id, sym.name.as_str()), node_id)
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

                pending_work.push(PendingSymbolWork {
                    node_id,
                    relative_path: rel.clone(),
                    symbol_name: sym.name,
                    parent_symbol: sym.parent_symbol,
                    call_sites: sym.call_sites,
                    def_use_edges: sym.def_use_edges,
                    import_bindings: parsed.import_bindings.clone(),
                });
            }

            hashes_tbl
                .insert((workspace_id, rel.as_str()), stat_rec.file_hash)
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            let stat_bytes = encode_envelope(&stat_rec)?;
            stat_tbl
                .insert((workspace_id, rel.as_str()), stat_bytes.as_slice())
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        }

        // Build lookup cache of candidate targets ONLY when we have pending edges to resolve.
        if !pending_work.is_empty() {
            // Map (relative_path, symbol_name) -> node_id for lexical resolution.
            let mut file_sym_map: HashMap<(String, String), u64> = HashMap::new();
            let mut name_to_records: HashMap<String, Vec<(u64, String)>> = HashMap::new();
            for item in &pending_work {
                file_sym_map.insert(
                    (item.relative_path.clone(), item.symbol_name.clone()),
                    item.node_id,
                );
            }

            // Collect all distinct names referenced by pending call sites, parents, or imports.
            let mut needed_names: HashSet<String> = HashSet::new();
            for item in &pending_work {
                if let Some(p) = &item.parent_symbol {
                    needed_names.insert(p.clone());
                }
                for cs in &item.call_sites {
                    needed_names.insert(cs.callee_name.clone());
                }
                for imp in &item.import_bindings {
                    for sym in &imp.imported_symbols {
                        needed_names.insert(sym.clone());
                    }
                }
            }

            for name in &needed_names {
                let ids: Vec<u64> = by_sym
                    .get((workspace_id, name.as_str()))
                    .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
                    .filter_map(|r| r.ok().map(|v| v.value()))
                    .collect();
                for tid in ids {
                    if let Some(g) = nodes_tbl
                        .get((workspace_id, tid))
                        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
                        && let Ok(env) = decode_envelope::<CodeGraphNodeRecord>(g.value())
                    {
                        let p = env.payload.relative_path;
                        file_sym_map.insert((p.clone(), name.clone()), tid);
                        name_to_records
                            .entry(name.clone())
                            .or_default()
                            .push((tid, p));
                    }
                }
            }

            for item in pending_work {
                // Layer 1: Structural `Contains` / `Declares` edge from parent container -> child symbol.
                if let Some(parent_name) = &item.parent_symbol
                    && let Some(&parent_id) =
                        file_sym_map.get(&(item.relative_path.clone(), parent_name.clone()))
                    && parent_id != item.node_id
                {
                    let contains_edge = CpgEdgeRecord {
                        source_node_id: parent_id,
                        target_node_id: Some(item.node_id),
                        target_name: item.symbol_name.clone(),
                        edge_kind: CpgEdgeKind::Contains,
                        resolved_by: EdgeResolutionSource::TreeSitterAst,
                        line: 1,
                        revision: new_revision,
                        detail: Some(format!("{parent_name} contains {}", item.symbol_name)),
                    };
                    let cb = encode_envelope(&contains_edge)?;
                    cpg_tbl
                        .insert((workspace_id, parent_id), cb.as_slice())
                        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                }

                // Layer 2: Explicit `Imports` edges for imported symbols that exist in workspace.
                for imp in &item.import_bindings {
                    for imp_sym in &imp.imported_symbols {
                        if let Some(cands) = name_to_records.get(imp_sym)
                            && let Some((tid, _)) = cands
                                .iter()
                                .find(|(_, p)| path_matches_module_hint(p, &imp.module_hint))
                        {
                            let imp_edge = CpgEdgeRecord {
                                source_node_id: item.node_id,
                                target_node_id: Some(*tid),
                                target_name: imp_sym.clone(),
                                edge_kind: CpgEdgeKind::Imports,
                                resolved_by: EdgeResolutionSource::LexicalImport,
                                line: 1,
                                revision: new_revision,
                                detail: Some(imp.raw_statement.clone()),
                            };
                            let ib = encode_envelope(&imp_edge)?;
                            cpg_tbl
                                .insert((workspace_id, item.node_id), ib.as_slice())
                                .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                        }
                    }
                }

                // Layer 2: Lexical-first -> LSP -> explicit `CallsUnresolved` (ZERO bare-name broadcast!).
                let mut seen_call_edges: HashSet<(Option<u64>, String, CpgEdgeKind)> =
                    HashSet::new();
                for cs in &item.call_sites {
                    let resolution = resolve_call_site(
                        &item.relative_path,
                        item.node_id,
                        cs,
                        &item.import_bindings,
                        name_to_records
                            .get(&cs.callee_name)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]),
                        &mut lsp_client,
                        &file_sym_map,
                    );

                    match resolution {
                        Some((target_id, resolved_by)) => {
                            if seen_call_edges.insert((
                                Some(target_id),
                                cs.callee_name.clone(),
                                CpgEdgeKind::Calls,
                            )) {
                                // Legacy blast-radius table receives ONLY verified non-broadcast edges.
                                let legacy = CodeGraphEdgeRecord {
                                    source_node_id: item.node_id,
                                    target_node_id: target_id,
                                    edge_kind: CodeEdgeKind::Calls,
                                };
                                let lb = encode_envelope(&legacy)?;
                                edges_tbl
                                    .insert((workspace_id, item.node_id), lb.as_slice())
                                    .map_err(|e| {
                                        axion_storage::StorageError::Redb(e.to_string())
                                    })?;

                                let cpg_edge = CpgEdgeRecord {
                                    source_node_id: item.node_id,
                                    target_node_id: Some(target_id),
                                    target_name: cs.callee_name.clone(),
                                    edge_kind: CpgEdgeKind::Calls,
                                    resolved_by,
                                    line: cs.line,
                                    revision: new_revision,
                                    detail: Some(cs.raw_expr.clone()),
                                };
                                let cb = encode_envelope(&cpg_edge)?;
                                cpg_tbl
                                    .insert((workspace_id, item.node_id), cb.as_slice())
                                    .map_err(|e| {
                                        axion_storage::StorageError::Redb(e.to_string())
                                    })?;
                            }
                        }
                        None => {
                            if seen_call_edges.insert((
                                None,
                                cs.raw_expr.clone(),
                                CpgEdgeKind::CallsUnresolved,
                            )) {
                                let unres = CpgEdgeRecord {
                                    source_node_id: item.node_id,
                                    target_node_id: None,
                                    target_name: cs.raw_expr.clone(),
                                    edge_kind: CpgEdgeKind::CallsUnresolved,
                                    resolved_by: EdgeResolutionSource::UnresolvedMarker,
                                    line: cs.line,
                                    revision: new_revision,
                                    detail: Some(format!(
                                        "Ambiguous or external callee '{}'; not broadcast by bare name",
                                        cs.raw_expr
                                    )),
                                };
                                let ub = encode_envelope(&unres)?;
                                cpg_tbl
                                    .insert((workspace_id, item.node_id), ub.as_slice())
                                    .map_err(|e| {
                                        axion_storage::StorageError::Redb(e.to_string())
                                    })?;
                            }
                        }
                    }
                }

                // Layer 3: Intraprocedural def-use (`DataflowLocal`, ADR-0016).
                for du in &item.def_use_edges {
                    let df = CpgEdgeRecord {
                        source_node_id: item.node_id,
                        target_node_id: Some(item.node_id),
                        target_name: du.var_name.clone(),
                        edge_kind: CpgEdgeKind::DataflowLocal,
                        resolved_by: EdgeResolutionSource::TreeSitterAst,
                        line: du.use_line,
                        revision: new_revision,
                        detail: Some(format!(
                            "var '{}' def@{} -> use@{}",
                            du.var_name, du.def_line, du.use_line
                        )),
                    };
                    let db = encode_envelope(&df)?;
                    cpg_tbl
                        .insert((workspace_id, item.node_id), db.as_slice())
                        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                }
            }
        }

        // Persist monotonic revision & background index status.
        let prev_state = rev_tbl
            .get(workspace_id)
            .ok()
            .flatten()
            .and_then(|g| decode_envelope::<WorkspaceRevisionState>(g.value()).ok())
            .map(|e| e.payload)
            .unwrap_or_default();
        let next_state = WorkspaceRevisionState {
            current_revision: new_revision,
            last_complete_revision: if indexing_in_progress {
                prev_state.last_complete_revision
            } else {
                new_revision
            },
            indexing_in_progress,
            files_indexed: files_total,
            files_total,
            total_lines,
        };
        let rev_bytes = encode_envelope(&next_state)?;
        rev_tbl
            .insert(workspace_id, rev_bytes.as_slice())
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
    }

    write_txn
        .commit()
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    Ok(())
}

/// Resolves a call site strictly without bare-name broadcasting (`ADR-0016`, closes `#2`):
/// 1. Same file symbol match
/// 2. Explicit import statement match
/// 3. Qualified module path match (`mod::fn`)
/// 4. Unique symbol in the exact same parent directory (only when `len == 1`)
/// 5. Active healthy LSP `textDocument/definition` fallback
/// 6. Otherwise returns `None` -> recorded as `CpgEdgeKind::CallsUnresolved`
#[allow(clippy::too_many_arguments)]
fn resolve_call_site(
    caller_path: &str,
    caller_id: u64,
    cs: &ExtractedCallSite,
    imports: &[ImportedBinding],
    candidates: &[(u64, String)],
    lsp_client: &mut Option<&mut dyn LspClient>,
    file_sym_map: &HashMap<(String, String), u64>,
) -> Option<(u64, EdgeResolutionSource)> {
    let non_self: Vec<(u64, &str)> = candidates
        .iter()
        .filter(|(id, _)| *id != caller_id)
        .map(|(id, p)| (*id, p.as_str()))
        .collect();

    // 1. Same-file lexical match (if no foreign qualifier).
    if cs.qualifier.is_none()
        && let Some((tid, _)) = non_self.iter().find(|(_, p)| *p == caller_path)
    {
        return Some((*tid, EdgeResolutionSource::LexicalSameFile));
    }

    // 2. Explicit import match (`use crate::foo::bar`, `import { bar } from "./foo"`, etc.).
    for imp in imports {
        let imports_callee = imp.imported_symbols.iter().any(|s| s == &cs.callee_name)
            || cs
                .qualifier
                .as_ref()
                .is_some_and(|q| imp.module_hint.ends_with(q));
        if imports_callee {
            let matched: Vec<u64> = non_self
                .iter()
                .filter(|(_, p)| path_matches_module_hint(p, &imp.module_hint))
                .map(|(id, _)| *id)
                .collect();
            if matched.len() == 1 {
                return Some((matched[0], EdgeResolutionSource::LexicalImport));
            }
        }
    }

    // 3. Explicit qualifier matching a unique module path (`billing::compute_tax` -> `src/billing.rs`).
    if let Some(qual) = &cs.qualifier {
        let qual_norm = qual.replace("::", "/");
        let matched: Vec<u64> = non_self
            .iter()
            .filter(|(_, p)| path_matches_module_hint(p, &qual_norm))
            .map(|(id, _)| *id)
            .collect();
        if matched.len() == 1 {
            return Some((matched[0], EdgeResolutionSource::LexicalUniqueModule));
        }
    }

    // 4. Unqualified call resolving ONLY if there is a SINGLE unambiguous match in the exact same directory.
    if cs.qualifier.is_none() {
        let caller_dir = parent_dir_str(caller_path);
        let same_dir: Vec<u64> = non_self
            .iter()
            .filter(|(_, p)| parent_dir_str(p) == caller_dir)
            .map(|(id, _)| *id)
            .collect();
        if same_dir.len() == 1 {
            return Some((same_dir[0], EdgeResolutionSource::LexicalUniqueModule));
        }
    }

    // 5. Optional LSP `textDocument/definition` disambiguation when lexical resolution is ambiguous.
    if let Some(lsp) = lsp_client.as_deref_mut()
        && lsp.is_healthy()
        && let Ok(locs) = lsp.definition(caller_path, cs.line, 0, &cs.callee_name)
    {
        for loc in locs {
            let lookup_name = loc.symbol_name.as_deref().unwrap_or(&cs.callee_name);
            if let Some(&tid) =
                file_sym_map.get(&(loc.relative_path.clone(), lookup_name.to_string()))
                && tid != caller_id
            {
                return Some((tid, EdgeResolutionSource::LspDefinition));
            }
            if let Some((tid, _)) = non_self
                .iter()
                .find(|(_, p)| *p == loc.relative_path || p.ends_with(&loc.relative_path))
            {
                return Some((*tid, EdgeResolutionSource::LspDefinition));
            }
        }
    }

    // 6. Ambiguous or external -> NEVER broadcast by bare name!
    None
}

type WorkspaceSnapshotTuple = (
    HashMap<String, Hash32>,
    HashMap<String, FileStatRecord>,
    u64,
    WorkspaceRevisionState,
);

fn read_workspace_snapshot(
    store: &AxionStore,
    workspace_id: IdBytes,
) -> Result<WorkspaceSnapshotTuple, CodeGraphError> {
    let rtxn = store
        .database()
        .begin_read()
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

    let hash_tbl = rtxn
        .open_table(TABLE_CODEGRAPH_FILE_HASHES)
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    let mut hashes = HashMap::new();
    for entry in hash_tbl
        .iter()
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
    {
        let (k, v) = entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        if k.value().0 == workspace_id {
            hashes.insert(k.value().1.to_string(), v.value());
        }
    }

    let mut stats = HashMap::new();
    if let Ok(stat_tbl) = rtxn.open_table(TABLE_CODEGRAPH_FILE_STAT) {
        for entry in stat_tbl
            .iter()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        {
            let (k, v) = entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            if k.value().0 == workspace_id
                && let Ok(env) = decode_envelope::<FileStatRecord>(v.value())
            {
                stats.insert(k.value().1.to_string(), env.payload);
            }
        }
    }

    let nodes_tbl = rtxn
        .open_table(TABLE_CODEGRAPH_NODES)
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    let max_id = nodes_tbl
        .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        .next_back()
        .transpose()
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        .map_or(0, |(k, _)| k.value().1);

    let rev = rtxn
        .open_table(TABLE_CODEGRAPH_REVISION)
        .ok()
        .and_then(|t| t.get(workspace_id).ok().flatten())
        .and_then(|g| decode_envelope::<WorkspaceRevisionState>(g.value()).ok())
        .map(|e| e.payload)
        .unwrap_or_default();

    Ok((hashes, stats, max_id.saturating_add(1), rev))
}

fn read_workspace_counts(
    store: &AxionStore,
    workspace_id: IdBytes,
) -> Result<(usize, usize, usize), CodeGraphError> {
    let rtxn = store
        .database()
        .begin_read()
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    let nodes_tbl = rtxn
        .open_table(TABLE_CODEGRAPH_NODES)
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    let sym_cnt = nodes_tbl
        .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        .count();
    let edges_tbl = rtxn
        .open_multimap_table(TABLE_CODEGRAPH_EDGES)
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
    let mut e_cnt = 0usize;
    for entry in edges_tbl
        .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
    {
        let (_, vals) = entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
        e_cnt += vals.count();
    }

    let mut unres_cnt = 0usize;
    if let Ok(cpg_tbl) = rtxn.open_multimap_table(TABLE_CODEGRAPH_CPG_EDGES) {
        for entry in cpg_tbl
            .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        {
            let (_, vals) =
                entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            for v in vals {
                let g = v.map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
                if let Ok(env) = decode_envelope::<CpgEdgeRecord>(g.value())
                    && env.payload.edge_kind == CpgEdgeKind::CallsUnresolved
                {
                    unres_cnt += 1;
                }
            }
        }
    }

    Ok((sym_cnt, e_cnt, unres_cnt))
}

fn wipe_workspace_index(store: &AxionStore, workspace_id: IdBytes) -> Result<(), CodeGraphError> {
    let _guard = store.lock_writer();
    let write_txn = store
        .database()
        .begin_write()
        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
    {
        let mut nodes_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_NODES)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let mut edges_tbl = write_txn
            .open_multimap_table(TABLE_CODEGRAPH_EDGES)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let mut cpg_tbl = write_txn
            .open_multimap_table(TABLE_CODEGRAPH_CPG_EDGES)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let mut by_file = write_txn
            .open_multimap_table(IDX_CODEGRAPH_BY_FILE)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let mut by_sym = write_txn
            .open_multimap_table(IDX_CODEGRAPH_BY_SYMBOL)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let mut hashes_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_FILE_HASHES)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
        let mut stat_tbl = write_txn
            .open_table(TABLE_CODEGRAPH_FILE_STAT)
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;

        let node_ids: Vec<u64> = nodes_tbl
            .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            .filter_map(|r| r.ok().map(|(k, _)| k.value().1))
            .collect();
        for nid in node_ids {
            let _ = nodes_tbl.remove((workspace_id, nid));
            let _ = edges_tbl.remove_all((workspace_id, nid));
            let _ = cpg_tbl.remove_all((workspace_id, nid));
        }

        let edge_srcs: Vec<u64> = edges_tbl
            .range((workspace_id, 0u64)..=(workspace_id, u64::MAX))
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            .filter_map(|r| r.ok().map(|(k, _)| k.value().1))
            .collect();
        for src in edge_srcs {
            let _ = edges_tbl.remove_all((workspace_id, src));
        }

        let file_keys: Vec<String> = hashes_tbl
            .iter()
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            .filter_map(|r| {
                let (k, _) = r.ok()?;
                if k.value().0 == workspace_id {
                    Some(k.value().1.to_string())
                } else {
                    None
                }
            })
            .collect();
        for fk in file_keys {
            let _ = hashes_tbl.remove((workspace_id, fk.as_str()));
            let _ = stat_tbl.remove((workspace_id, fk.as_str()));
            let _ = by_file.remove_all((workspace_id, fk.as_str()));
        }

        let sym_keys: Vec<String> = by_sym
            .iter()
            .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?
            .filter_map(|r| {
                let (k, _) = r.ok()?;
                if k.value().0 == workspace_id {
                    Some(k.value().1.to_string())
                } else {
                    None
                }
            })
            .collect();
        for sk in sym_keys {
            let _ = by_sym.remove_all((workspace_id, sk.as_str()));
        }
    }
    write_txn
        .commit()
        .map_err(|e| axion_storage::StorageError::Redb(e.to_string()))?;
    Ok(())
}

fn normalize_rel_path(root: &Path, full: &Path) -> String {
    full.strip_prefix(root)
        .unwrap_or(full)
        .to_string_lossy()
        .replace('\\', "/")
}

fn should_ignore_rel_path(rel: &str) -> bool {
    rel.starts_with(".git/")
        || rel.starts_with("target/")
        || rel.starts_with("node_modules/")
        || rel.starts_with("dist/")
        || rel.starts_with("build/")
        || rel.contains("/node_modules/")
        || rel.contains("/target/")
}

fn parent_dir_str(rel_path: &str) -> &str {
    match rel_path.rsplit_once('/') {
        Some((dir, _)) => dir,
        None => "",
    }
}

fn path_matches_module_hint(rel_path: &str, module_hint: &str) -> bool {
    let hint = module_hint.trim_matches('/').trim_end_matches(".rs");
    if hint.is_empty() {
        return false;
    }
    let stem = rel_path
        .trim_end_matches(".rs")
        .trim_end_matches(".ts")
        .trim_end_matches(".tsx")
        .trim_end_matches(".js")
        .trim_end_matches(".py")
        .trim_end_matches(".go")
        .trim_end_matches("/mod")
        .trim_end_matches("/index");
    stem == hint || stem.ends_with(&format!("/{hint}")) || stem.ends_with(hint)
}

fn current_unix_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}
