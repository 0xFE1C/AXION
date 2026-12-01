//! Incremental `redb`-persisted Code Property Graph indexer, symbol slicer & blast-radius engine.

use crate::CodeGraphError;
use crate::parser::{language_for_path, parse_source_file};
use axion_storage::schema::{
    CodeEdgeKind, CodeGraphEdgeRecord, CodeGraphNodeRecord, Hash32, IDX_CODEGRAPH_BY_FILE,
    IDX_CODEGRAPH_BY_SYMBOL, IdBytes, TABLE_CODEGRAPH_EDGES, TABLE_CODEGRAPH_FILE_HASHES,
    TABLE_CODEGRAPH_NODES,
};
use axion_storage::{AxionStore, decode_envelope, encode_envelope};
use ignore::WalkBuilder;
use redb::{ReadableMultimapTable, ReadableTable};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;
use std::time::Instant;

/// Summary metrics returned by [`CodeGraphEngine::index_workspace`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStats {
    pub files_scanned: usize,
    pub files_reparsed: usize,
    pub symbol_count: usize,
    pub edge_count: usize,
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

/// Incremental Tree-sitter + CPG engine backed by `AxionStore` (`redb`).
pub struct CodeGraphEngine;

impl CodeGraphEngine {
    /// Scans `root_path` respecting `.gitignore`, skips unchanged files via `blake3` hashes
    /// when `incremental == true`, and persists AST symbol nodes + call edges into `redb`.
    pub fn index_workspace(
        store: &AxionStore,
        workspace_id: IdBytes,
        root_path: &Path,
        incremental: bool,
    ) -> Result<IndexStats, CodeGraphError> {
        let started = Instant::now();
        let _write_guard = store.lock_writer();

        // Snapshot existing hashes and max node_id.
        let (existing_hashes, mut next_node_id): (HashMap<String, Hash32>, u64) = {
            let rtxn = store
                .database()
                .begin_read()
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            let hash_tbl = rtxn
                .open_table(TABLE_CODEGRAPH_FILE_HASHES)
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            let mut map = HashMap::new();
            for entry in hash_tbl
                .iter()
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
            {
                let (k, v) =
                    entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                if k.value().0 == workspace_id {
                    map.insert(k.value().1.to_string(), v.value());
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
            (map, max_id.saturating_add(1))
        };

        let mut files_scanned = 0usize;
        let mut files_reparsed = 0usize;
        let mut newly_parsed: Vec<(String, Hash32, crate::parser::ParsedFile)> = Vec::new();

        for entry in WalkBuilder::new(root_path).hidden(false).build().flatten() {
            let path = entry.path();
            if !path.is_file() || language_for_path(path).is_none() {
                continue;
            }
            let rel = path
                .strip_prefix(root_path)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            if rel.starts_with(".git/") || rel.starts_with("target/") {
                continue;
            }
            files_scanned += 1;

            let source = fs::read_to_string(path)
                .map_err(|err| CodeGraphError::Parse(format!("{}: {err}", path.display())))?;
            let file_hash = *blake3::hash(source.as_bytes()).as_bytes();

            if incremental && existing_hashes.get(&rel) == Some(&file_hash) {
                continue;
            }

            if let Some(parsed) = parse_source_file(path, &source)? {
                files_reparsed += 1;
                newly_parsed.push((rel, file_hash, parsed));
            }
        }

        // Write updated nodes, indices, and rebuild cross-file call edges atomically.
        let write_txn = store
            .database()
            .begin_write()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

        let mut pending_callees: Vec<(u64, Vec<String>)> = Vec::new();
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

            for (rel, file_hash, parsed) in newly_parsed {
                // Remove stale nodes for reparsed file.
                let old_ids: Vec<u64> = by_file
                    .get((workspace_id, rel.as_str()))
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                    .filter_map(|res| res.ok().map(|v| v.value()))
                    .collect();

                for old_id in old_ids {
                    if let Some(old_val) = nodes_tbl
                        .remove((workspace_id, old_id))
                        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                        && let Ok(env) = decode_envelope::<CodeGraphNodeRecord>(old_val.value())
                    {
                        let _ =
                            by_sym.remove((workspace_id, env.payload.symbol_name.as_str()), old_id);
                    }
                    let _ = by_file.remove((workspace_id, rel.as_str()), old_id);
                }

                // Insert fresh AST symbol nodes.
                for sym in parsed.symbols {
                    let node_id = next_node_id;
                    next_node_id = next_node_id.saturating_add(1);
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
                        file_hash,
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
                    pending_callees.push((node_id, sym.callees));
                }

                hashes_tbl
                    .insert((workspace_id, rel.as_str()), file_hash)
                    .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            }

            // Wire call edges across all known workspace symbols.
            let mut edges_tbl = write_txn
                .open_multimap_table(TABLE_CODEGRAPH_EDGES)
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            for (caller_id, callees) in pending_callees {
                for callee_name in callees {
                    let targets: Vec<u64> = by_sym
                        .get((workspace_id, callee_name.as_str()))
                        .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
                        .filter_map(|res| res.ok().map(|v| v.value()))
                        .collect();
                    for target_id in targets {
                        if target_id != caller_id {
                            let edge = CodeGraphEdgeRecord {
                                source_node_id: caller_id,
                                target_node_id: target_id,
                                edge_kind: CodeEdgeKind::Calls,
                            };
                            let edge_bytes = encode_envelope(&edge)?;
                            edges_tbl
                                .insert((workspace_id, caller_id), edge_bytes.as_slice())
                                .map_err(|err| {
                                    axion_storage::StorageError::Redb(err.to_string())
                                })?;
                        }
                    }
                }
            }
        }
        write_txn
            .commit()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;

        // Read final workspace totals cleanly.
        let (symbol_count, edge_count) = {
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
                .iter()
                .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
            {
                let (k, vals) =
                    entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                if k.value().0 == workspace_id {
                    e_cnt += vals.count();
                }
            }
            (sym_cnt, e_cnt)
        };

        Ok(IndexStats {
            files_scanned,
            files_reparsed,
            symbol_count,
            edge_count,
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

        // Build reverse adjacency map: callee_id -> caller_ids.
        let mut callers_of: HashMap<u64, Vec<u64>> = HashMap::new();
        for entry in edges_tbl
            .iter()
            .map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?
        {
            let (k, vals) =
                entry.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
            if k.value().0 == workspace_id {
                for v in vals {
                    let guard =
                        v.map_err(|err| axion_storage::StorageError::Redb(err.to_string()))?;
                    let edge = decode_envelope::<CodeGraphEdgeRecord>(guard.value())?.payload;
                    callers_of
                        .entry(edge.target_node_id)
                        .or_default()
                        .push(edge.source_node_id);
                }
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
        let mut affected_files: HashSet<String> = HashSet::new();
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

        let mut files_sorted: Vec<String> = affected_files.into_iter().collect();
        files_sorted.sort();
        affected_symbols.sort();

        Ok(BlastRadiusReport {
            root_symbol: root_name,
            affected_files: files_sorted,
            affected_symbols,
            edge_count: traversed_edges,
        })
    }
}
