# Plan - Feature 018 - Code intelligence

Status: **Authoritative (M10 Implementation)** · Last updated: 2026-12-02
Milestone: M10 · Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0016](../../decisions/ADR-0016-code-intelligence-cpg.md) · Closes: GitHub Issue `#2` (`[R00/R12]`)

## 1. Summary and approach

`crates/axion-codegraph` is upgraded from its baseline bare-name indexer into a **bounded, versioned 3-layer Code Property Graph (CPG)** backed by Tree-sitter (`Rust`, `TypeScript`/`TSX`/`JS`, `Python`, `Go`), a consent-gated stdio **LSP 3.18 JSON-RPC 2.0** manager (`LspManager`), stat-based incremental change detection, monotonic `revision` tracking, and automatic corruption recovery — resolving all three baseline defects recorded in `R00 §8` / `R12` / GitHub Issue `#2`:

1. **Defect 1 fixed (bare-name call broadcasting):** Calls are resolved lexically first (1. same file -> 2. explicit import/module match -> 3. unique symbol in the same crate/directory), falling back to LSP `textDocument/definition` when an LSP server is active. Ambiguous or external callees are recorded explicitly as `CpgEdgeKind::CallsUnresolved` and **never** broadcast across unrelated symbols.
2. **Defect 2 fixed (stale edges never deleted):** On file reparse or file deletion, `CodeGraphEngine` atomically deletes stale nodes, secondary index entries (`IDX_CODEGRAPH_BY_FILE`, `IDX_CODEGRAPH_BY_SYMBOL`), all stale outgoing AND incoming edges in `TABLE_CODEGRAPH_EDGES`, and all stale CPG layer records (`TABLE_CODEGRAPH_CPG_EDGES`, `TABLE_CODEGRAPH_DEF_USE`), and removes deleted files from `TABLE_CODEGRAPH_FILE_HASHES` / `TABLE_CODEGRAPH_FILE_STAT`.
3. **Defect 3 fixed (full O(repo bytes) re-read/hash each run):** `TABLE_CODEGRAPH_FILE_STAT` persists `(file_size, mtime_nanos, hash)` per path so unchanged files skip disk reads and BLAKE3 hashing, AND `index_changed_files` provides true **O(changed files)** incremental updates (`< 1s` per file change, `NFR-018-01`).

### Explicit CPG scope (`ADR-0016`, G2 A-035)

- **Layer 1 (Structural):** `Contains` / `Declares` (file -> struct/class/trait/enum/interface -> function/method).
- **Layer 2 (Calls & Imports):** `Calls` (lexically/LSP resolved), `Imports` (resolved module/file imports), and `CallsUnresolved` (explicit unresolved call site with callee expression).
- **Layer 3 (Intraprocedural Def-Use):** `DataflowLocal` edges per function body (`def_var@line -> use_var@line`).
- **Explicitly excluded from v1:** Interprocedural data flow, points-to/alias analysis, and taint propagation.

### Performance & scale budgets (`REQ-018-02`, `NFR-018-01..02`, `AC-018-02..03`)

- **Single-file incremental reindex:** `< 1,000 ms` on reference hardware (`8-core / 16 GB RAM`, A-037).
- **1,000,000-line repository initial index target:** `<= 60 s` streaming batch index target on reference hardware; when a budget is exceeded or indexing runs asynchronously, `BackgroundIndexTracker` reports progress while queries serve cleanly from `last_complete_revision` (`REQ-018-02` §8).
- **1,000,000-line repository symbol/call-graph query latency:** `< 250 ms` per query (`get_symbol_slice`, `query_cpg`, `compute_blast_radius`).

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Accurate symbol definitions, references, call edges, blast radius, and explicit reduced-depth labeling when LSP is absent. |
| II Architecture | PASS | Trait ports (`CodeParser`, `LspClient`, `SymbolIndexPort`, `CodeGraphQueryPort`) with preferred + boring fallback (`StdioJsonRpcLspClient` + `TreeSitterFallbackResolver`). Zero changes to `axion-core` or `axion-ui` boundaries. |
| III Security | PASS | LSP server downloads strictly require explicit user consent (`NFR-018-03`); all extracted code/LSP results carry `untrusted_data: true`; generated/hidden/path-escaping files skipped safely. |
| IV Connectivity | PASS | 100% offline-capable via Tree-sitter; LSP download never occurs automatically without consent. |
| V Quality | PASS | `TST-018-01..03` test bounded 3-layer CPG, stale-edge pruning, LSP stdio + crash fallback, corruption recovery, `< 1s` incremental update, and a real **1,000,000-line** repository scale fixture across 3-OS CI. |
| VI Supply chain | PASS | Zero new crates in `Cargo.lock`; reuses workspace `tree-sitter` 0.25 + grammars, `redb`, `blake3`, `ignore`, `serde_json`. |
| VII UX | PASS | Reduced-depth tree-sitter notices and background index progress surface clearly without dead ends. |
| VIII Governance | PASS | Closes baseline R00 GitHub Issue `#2` with verifiable evidence ledger rows. |

## 3. Architecture and components

Implemented in `crates/axion-codegraph/src/`:

- **`parser.rs` (`CodeParser`):** Multi-language Tree-sitter extractor producing file-level structural declarations (`Contains`/`Declares`), structured `CallSite { raw_expr, qualifier, callee_name, line }`, normalized `ImportSpec`, and intraprocedural `DefUseEdge { symbol_name, var_name, def_line, use_line }` per function body. Detects and skips generated files (`// @generated`, `// Code generated`, `*.pb.rs`, `*.generated.*`).
- **`indexer.rs` (`CodeGraphEngine`, `SymbolIndexPort`, `CodeGraphQueryPort`):**
  - Additive `redb` tables in `AxionStore`: `TABLE_CODEGRAPH_REVISION`, `TABLE_CODEGRAPH_FILE_STAT`, `TABLE_CODEGRAPH_CPG_EDGES`, `TABLE_CODEGRAPH_DEF_USE`.
  - Full compatibility with existing `TABLE_CODEGRAPH_NODES`, `TABLE_CODEGRAPH_EDGES`, `IDX_CODEGRAPH_BY_FILE`, `IDX_CODEGRAPH_BY_SYMBOL`, `TABLE_CODEGRAPH_FILE_HASHES`.
  - Fixes bare-name broadcast, stale-edge pruning on reparse/delete, stat-based fast-skip, `index_changed_files`, `query_cpg` (definitions, references, incoming/outgoing calls, unresolved calls, local def-use, query depth badge), `verify_and_recover_index` (`NFR-018-04`), and `BackgroundIndexState` (`REQ-018-02` §8).
- **`lsp.rs` (`LspManager`, `LspClient` trait):**
  - `LspConsentPolicy` (`NFR-018-03`): blocks server download until explicit `user_consented == true`.
  - `StdioJsonRpcLspClient`: real Content-Length framed LSP 3.18 JSON-RPC 2.0 codec (`initialize`, `textDocument/definition`, `textDocument/references`, `shutdown`) with crash isolation (§7).
  - `TreeSitterFallbackResolver` (`REQ-018-01` §8): boring fallback labeling `QueryDepth::TreeSitterReduced`.

## 4. Data model and storage

- `WorkspaceIndexRevision { current_revision: u64, last_complete_revision: u64, indexing_in_progress: bool, indexed_files: usize, total_lines: u64 }`
- `FileStatEntry { file_len: u64, mtime_nanos: u128, file_hash: Hash32, revision: u64, line_count: u32 }`
- `CpgEdgeKind`: `Contains`, `Declares`, `Calls`, `Imports`, `CallsUnresolved`, `DataflowLocal`
- `CpgEdgeRecord { source_node_id, target_node_id: Option<u64>, target_name, edge_kind, revision, resolved_by }`
- `DefUseEdge { symbol_node_id, var_name, def_line, use_line, revision }`

## 5. Contracts

- `LspClient::definition(&mut self, uri: &str, line: u32, character: u32) -> Result<Vec<LspLocation>, CodeGraphError>`
- `LspClient::references(&mut self, uri: &str, line: u32, character: u32) -> Result<Vec<LspLocation>, CodeGraphError>`
- `CodeGraphEngine::index_workspace` / `index_changed_files` / `query_cpg` / `verify_and_recover_index` / `compute_blast_radius` / `get_symbol_slice`

## 6. Key decisions (ADR links)

- [ADR-0001 License](../../decisions/ADR-0001-license.md)
- [ADR-0002 Crate layout](../../decisions/ADR-0002-crate-layout.md)
- [ADR-0016 Code intelligence stack & bounded 3-layer CPG](../../decisions/ADR-0016-code-intelligence-cpg.md)

## 7. Test strategy

- `TST-018-01` (`AC-018-01`): `crates/axion-codegraph/tests/codegraph_m10_acceptance.rs::tst_018_01_bounded_three_layer_cpg_lsp_consent_and_stale_edge_pruning`
- `TST-018-02` (`AC-018-02`): `crates/axion-codegraph/tests/codegraph_m10_acceptance.rs::tst_018_02_incremental_update_under_1s_corruption_recovery_and_background_fallback`
- `TST-018-03` (`AC-018-03`): `crates/axion-codegraph/tests/codegraph_m10_acceptance.rs::tst_018_03_one_million_line_scale_fixture_queries_within_budget`

## 8. Fallback implementations and degradation behavior

- **LSP unavailable or crashed (`REQ-018-01` §8):** Automatically serves Tree-sitter lexical CPG results with `QueryDepth::TreeSitterReduced { reason }`.
- **Budget missed on large initial index (`REQ-018-02` §8):** Transitions to background indexing with progress telemetry while queries continue serving cleanly from `last_complete_revision`.
- **Index corruption (`NFR-018-04`):** `verify_and_recover_index` detects corrupt envelopes or dangling edges, cleanses only the corrupted workspace tables, and rebuilds cleanly.

## 9. Security and threat notes

- LSP binary downloads are strictly blocked unless `LspDownloadConsent::Granted` is recorded (`NFR-018-03`).
- All source excerpts, symbol names, and LSP locations returned to the agent carry `untrusted_data: true`.

## 10. Rollout, migration, rollback

Additive `redb` tables inside `axion-codegraph` require zero breaking migrations on existing `axion-storage` tables.

## 11. Risks and mitigations

- **Tree-sitter grammar ABI coupling (R12):** Keeps pinned workspace `tree-sitter 0.25` + `rust`/`typescript`/`python`/`go` grammars tested in CI.
- **Ambiguous dynamic calls (Python/JS):** Explicitly labeled `CallsUnresolved` instead of false-positive bare-name edges.

## 12. Research references

- [R12 Code Intelligence](../../research/findings/R12-code-intelligence.md)
- [ADR-0016](../../decisions/ADR-0016-code-intelligence-cpg.md)
- GitHub Issue `#2` (`[R00/R12] Codegraph`)
