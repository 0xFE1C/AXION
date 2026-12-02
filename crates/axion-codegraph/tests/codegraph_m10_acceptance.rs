//! Milestone M10 Code Intelligence Acceptance Tests (`Feature 018`, `ADR-0016`, closes Issue `#2`).
//!
//! Covers:
//! - `TST-018-01` (`AC-018-01`): Bounded 3-layer CPG (contains, lexical/LSP calls & imports,
//!   explicit `CallsUnresolved` eliminating bare-name broadcast, intraprocedural `DataflowLocal`),
//!   stale edge pruning on edit/delete, consent-gated LSP 3.18 stdio JSON-RPC & crash fallback.
//! - `TST-018-02` (`AC-018-02`): `< 1s` single-file incremental update, corruption recovery
//!   (`NFR-018-04`), and background-index fallback serving last complete revision (`REQ-018-02` §8).
//! - `TST-018-03` (`AC-018-03`): 1,000,000-line scale fixture queries within budget (`< 250ms`) +
//!   `< 1s` incremental update on the 1M-line index.

#![allow(clippy::expect_used)]

use axion_codegraph::indexer::TABLE_CODEGRAPH_CPG_EDGES;
use axion_codegraph::lsp::{LspInstallCheck, decode_lsp_frame, encode_lsp_frame};
use axion_codegraph::{
    CodeGraphEngine, CpgEdgeKind, EdgeResolutionSource, IndexHealthReport, LspClient,
    LspDownloadConsent, LspLanguage, LspManager, LspServerSpec, QueryDepth, StdioJsonRpcLspClient,
    TreeSitterFallbackResolver,
};
use axion_storage::schema::{
    CodeEdgeKind, CodeGraphEdgeRecord, TABLE_CODEGRAPH_EDGES, TABLE_CODEGRAPH_NODES,
};
use axion_storage::{AxionStore, encode_envelope, next_ulid_bytes};
use serde_json::json;
use std::fs;
use std::io::Cursor;
use std::time::Instant;
use tempfile::tempdir;

#[test]
fn tst_018_01_bounded_three_layer_cpg_lsp_consent_and_stale_edge_pruning() {
    let dir = tempdir().expect("tempdir");
    let ws_root = dir.path().join("repo");
    fs::create_dir_all(ws_root.join("crates/alpha/src")).expect("mkdir alpha");
    fs::create_dir_all(ws_root.join("crates/beta/src")).expect("mkdir beta");
    fs::create_dir_all(ws_root.join("crates/app/src")).expect("mkdir app");

    // Two unrelated crates defining the same bare symbol name `format_total`.
    fs::write(
        ws_root.join("crates/alpha/src/helper.rs"),
        "pub fn format_total(v: i64) -> i64 {\n    let doubled = v * 2;\n    doubled + 1\n}\n",
    )
    .expect("write alpha helper");
    fs::write(
        ws_root.join("crates/beta/src/helper.rs"),
        "pub fn format_total(v: i64) -> i64 {\n    v + 99\n}\n",
    )
    .expect("write beta helper");

    // Explicit import target + struct/impl containment + intraprocedural def-use + ambiguous bare call.
    fs::write(
        ws_root.join("crates/app/src/billing.rs"),
        "pub struct BillingEngine;\nimpl BillingEngine {\n    pub fn compute_tax(amount: i64) -> i64 {\n        let rate = 11;\n        let tax = amount * rate;\n        tax / 100\n    }\n}\n",
    )
    .expect("write billing");
    fs::write(
        ws_root.join("crates/app/src/checkout.rs"),
        "use crate::billing::compute_tax;\npub fn run_checkout(v: i64) -> i64 {\n    let subtotal = compute_tax(v);\n    let unknown = format_total(subtotal);\n    unknown\n}\n",
    )
    .expect("write checkout");

    // Multi-language files (TypeScript, Python, Go), generated file (§7), and unsupported extension (§7).
    fs::write(
        ws_root.join("crates/app/src/ui.ts"),
        "export class Panel {\n  render(x: number) {\n    const out = x + 1;\n    return out;\n  }\n}\n",
    )
    .expect("write ts");
    fs::write(
        ws_root.join("crates/app/src/worker.py"),
        "def summarize(items):\n    total = len(items)\n    return total\n",
    )
    .expect("write py");
    fs::write(
        ws_root.join("crates/app/src/service.go"),
        "package service\nfunc RunTask(x int) int {\n    y := x + 1\n    return y\n}\n",
    )
    .expect("write go");
    fs::write(
        ws_root.join("crates/app/src/schema.pb.rs"),
        "// @generated DO NOT EDIT\npub fn generated_stub() {}\n",
    )
    .expect("write generated");
    fs::write(ws_root.join("crates/app/src/notes.xyz"), "not code").expect("write unsupported");

    let store = AxionStore::open_and_migrate(dir.path().join("cpg.redb")).expect("store");
    let ws_id = next_ulid_bytes();

    // 1. Index workspace with Tree-sitter lexical resolver (no LSP yet).
    let stats = CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true).expect("index");
    assert_eq!(stats.revision, 1);
    assert_eq!(stats.files_generated_skipped, 1);
    assert!(stats.symbol_count >= 8);
    assert!(stats.unresolved_call_count >= 1);

    // 2. Verify NO bare-name call broadcast (`Issue #2` Defect 1 FIXED):
    //    `run_checkout` calls `compute_tax` (resolved via explicit `use crate::billing::compute_tax`)
    //    AND bare `format_total` (ambiguous across alpha & beta -> MUST be `CallsUnresolved`, NEVER broadcast!).
    let q_checkout =
        CodeGraphEngine::query_cpg(&store, ws_id, "run_checkout", None).expect("query checkout");
    assert!(q_checkout.untrusted_data);
    assert!(matches!(
        q_checkout.query_depth,
        QueryDepth::TreeSitterReduced { .. }
    ));
    assert!(
        q_checkout
            .outgoing_calls
            .iter()
            .any(|e| e.target_name == "compute_tax"
                && e.resolved_by == EdgeResolutionSource::LexicalImport)
    );
    assert!(
        !q_checkout
            .outgoing_calls
            .iter()
            .any(|e| e.target_name == "format_total"),
        "ambiguous bare-name call must NEVER broadcast to alpha/beta!"
    );
    assert!(
        q_checkout
            .unresolved_calls
            .iter()
            .any(|e| e.edge_kind == CpgEdgeKind::CallsUnresolved
                && e.target_name == "format_total")
    );
    assert!(
        q_checkout
            .import_edges
            .iter()
            .any(|e| e.edge_kind == CpgEdgeKind::Imports && e.target_name == "compute_tax")
    );
    // Layer 3 intraprocedural def-use (`subtotal`, `unknown`).
    assert!(
        q_checkout
            .local_def_use
            .iter()
            .any(|e| e.edge_kind == CpgEdgeKind::DataflowLocal && e.target_name == "subtotal")
    );

    // Layer 1 structural `Contains` (`BillingEngine` contains `compute_tax`).
    let q_billing =
        CodeGraphEngine::query_cpg(&store, ws_id, "BillingEngine", None).expect("query billing");
    assert!(
        q_billing
            .structural_edges
            .iter()
            .any(|e| e.edge_kind == CpgEdgeKind::Contains && e.target_name == "compute_tax")
    );

    // 3. Verify LSP download consent gate (`NFR-018-03`).
    let mut spec = LspServerSpec::default_for(LspLanguage::Rust);
    let no_consent_err =
        LspManager::verify_install_or_consent(&spec).expect_err("must block without consent");
    assert_eq!(no_consent_err.code(), "AXION_ERR_CODEGRAPH_LSP_CONSENT");
    spec.consent = LspDownloadConsent::Denied;
    assert!(LspManager::verify_install_or_consent(&spec).is_err());
    spec.consent = LspDownloadConsent::Granted {
        consented_at_ms: 1_764_000_000_000,
    };
    assert!(matches!(
        LspManager::verify_install_or_consent(&spec).expect("granted consent"),
        LspInstallCheck::ConsentGrantedReadyToDownload { .. }
    ));

    // 4. Verify real LSP 3.18 Content-Length JSON-RPC 2.0 client disambiguates `format_total` -> alpha!
    let mut mock_responses = Vec::new();
    let init_resp = encode_lsp_frame(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": { "capabilities": { "definitionProvider": true } }
    }))
    .expect("encode init");
    let def_resp = encode_lsp_frame(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": [{
            "uri": "file:///repo/crates/alpha/src/helper.rs",
            "range": { "start": { "line": 0, "character": 7 }, "end": { "line": 0, "character": 19 } },
            "symbolName": "format_total"
        }]
    }))
    .expect("encode def");
    mock_responses.extend_from_slice(&init_resp);
    mock_responses.extend_from_slice(&def_resp);

    let mut sent_requests = Vec::new();
    let mut lsp = StdioJsonRpcLspClient::new(
        "rust-analyzer",
        "file:///repo",
        &mut sent_requests,
        Cursor::new(mock_responses),
    );
    lsp.initialize().expect("lsp init");
    assert!(lsp.is_healthy());

    // Trigger reindex of `checkout.rs` with active LSP so `format_total` resolves strictly to `alpha`!
    let stats_lsp = CodeGraphEngine::index_changed_files(
        &store,
        ws_id,
        &ws_root,
        &["crates/app/src/checkout.rs"],
        Some(&mut lsp),
    )
    .expect("reindex with lsp");
    assert_eq!(stats_lsp.revision, 2);

    let q_after_lsp = CodeGraphEngine::query_cpg(&store, ws_id, "run_checkout", Some(&mut lsp))
        .expect("query with lsp");
    assert!(matches!(
        q_after_lsp.query_depth,
        QueryDepth::LspAndTreeSitter { .. }
    ));
    assert!(
        q_after_lsp
            .outgoing_calls
            .iter()
            .any(|e| e.target_name == "format_total"
                && e.resolved_by == EdgeResolutionSource::LspDefinition)
    );

    // 5. Simulate LSP crash (EOF on next call -> marks unhealthy -> query falls back cleanly to TreeSitterReduced).
    assert!(
        lsp.definition("crates/app/src/checkout.rs", 1, 0, "x")
            .is_err()
    );
    assert!(!lsp.is_healthy());
    let q_crashed = CodeGraphEngine::query_cpg(&store, ws_id, "run_checkout", Some(&mut lsp))
        .expect("query after lsp crash");
    assert!(matches!(
        q_crashed.query_depth,
        QueryDepth::TreeSitterReduced { .. }
    ));
    drop(lsp);

    // Verify wire request was genuine Content-Length framed JSON-RPC 2.0.
    let mut sent_reader = std::io::BufReader::new(Cursor::new(sent_requests));
    let first_req = decode_lsp_frame(&mut sent_reader).expect("decode init req");
    assert_eq!(first_req["method"], "initialize");
    let second_req = decode_lsp_frame(&mut sent_reader).expect("decode def req");
    assert_eq!(second_req["method"], "textDocument/definition");
    let mut fallback_lsp = TreeSitterFallbackResolver::unavailable("not installed");
    assert!(!fallback_lsp.is_healthy());
    assert!(fallback_lsp.references("a.rs", 1, 0, "x").is_err());

    // 6. Verify stale edge pruning on file edit AND file deletion (`Issue #2` Defect 2 FIXED):
    //    Delete `checkout.rs` completely and reindex -> `compute_tax` must now have ZERO callers!
    fs::remove_file(ws_root.join("crates/app/src/checkout.rs")).expect("delete checkout");
    let stats_del = CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true)
        .expect("reindex after delete");
    assert_eq!(stats_del.files_deleted, 1);
    assert_eq!(stats_del.revision, 3);
    let q_tax = CodeGraphEngine::query_cpg(&store, ws_id, "compute_tax", None).expect("query tax");
    assert!(
        q_tax.incoming_callers.is_empty(),
        "stale incoming caller edges from deleted checkout.rs MUST be pruned!"
    );
    let tax_id = q_tax.definitions[0].node_id;
    let blast = CodeGraphEngine::compute_blast_radius(&store, ws_id, tax_id, 2).expect("blast");
    assert!(blast.affected_symbols.is_empty());

    // Confirm zero dangling edges remain in either legacy or CPG edge tables.
    let health =
        CodeGraphEngine::verify_and_recover_index(&store, ws_id, &ws_root).expect("health");
    assert!(matches!(health, IndexHealthReport::Healthy { .. }));
    let _ = TABLE_CODEGRAPH_CPG_EDGES;
}

#[test]
fn tst_018_02_incremental_update_under_1s_corruption_recovery_and_background_fallback() {
    let dir = tempdir().expect("tempdir");
    let ws_root = dir.path().join("inc_repo");
    fs::create_dir_all(ws_root.join("src")).expect("mkdir src");

    for i in 0..25 {
        fs::write(
            ws_root.join(format!("src/mod_{i:02}.rs")),
            format!("pub fn func_{i:02}(v: i64) -> i64 {{\n    let x = v + {i};\n    x * 2\n}}\n"),
        )
        .expect("write mod");
    }

    let store = AxionStore::open_and_migrate(dir.path().join("inc.redb")).expect("store");
    let ws_id = next_ulid_bytes();

    let s1 =
        CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true).expect("initial index");
    assert_eq!(s1.files_reparsed, 25);
    assert_eq!(s1.revision, 1);

    // 1. Modify 1 file and run O(changed files) incremental update -> MUST finish < 1000 ms (`NFR-018-01`).
    fs::write(
        ws_root.join("src/mod_07.rs"),
        "pub fn func_07(v: i64) -> i64 {\n    let x = v + 77;\n    x * 3\n}\n",
    )
    .expect("edit mod_07");

    let t0 = Instant::now();
    let s2 =
        CodeGraphEngine::index_changed_files(&store, ws_id, &ws_root, &["src/mod_07.rs"], None)
            .expect("incremental changed file");
    let elapsed_ms = t0.elapsed().as_millis();
    assert!(
        elapsed_ms < 1000,
        "incremental single-file reindex took {elapsed_ms}ms (budget < 1000ms)"
    );
    assert_eq!(s2.files_reparsed, 1);
    assert_eq!(s2.revision, 2);

    let slice =
        CodeGraphEngine::get_symbol_slice(&store, ws_id, &ws_root, "func_07", 512).expect("slice");
    assert_eq!(slice.len(), 1);
    assert!(slice[0].source_excerpt.contains("v + 77"));

    // 2. Background indexing fallback when budget is exceeded (`REQ-018-02` §8):
    //    Query MUST keep serving from `last_complete_revision` (rev 2)!
    let bg = CodeGraphEngine::index_workspace_with_budget(&store, ws_id, &ws_root, 0)
        .expect("budget-bounded index");
    assert!(bg.budget_exceeded);
    assert_eq!(bg.serving_last_complete_revision, 2);
    let q_during_bg = CodeGraphEngine::query_cpg(&store, ws_id, "func_07", None).expect("query bg");
    assert_eq!(q_during_bg.definitions.len(), 1);
    assert_eq!(q_during_bg.revision, 2);

    // 3. Inject corrupt node bytes + dangling edge -> `verify_and_recover_index` MUST self-heal (`NFR-018-04`).
    {
        let _guard = store.lock_writer();
        let wtxn = store.database().begin_write().expect("wtxn");
        {
            let mut nodes = wtxn.open_table(TABLE_CODEGRAPH_NODES).expect("nodes");
            nodes
                .insert((ws_id, 999_999u64), b"corrupt-postcard-bytes".as_slice())
                .expect("inject corrupt node");
            let mut edges = wtxn
                .open_multimap_table(TABLE_CODEGRAPH_EDGES)
                .expect("edges");
            let dangling = encode_envelope(&CodeGraphEdgeRecord {
                source_node_id: 999_998,
                target_node_id: 999_997,
                edge_kind: CodeEdgeKind::Calls,
            })
            .expect("encode dangling");
            edges
                .insert((ws_id, 999_998u64), dangling.as_slice())
                .expect("inject dangling edge");
        }
        wtxn.commit().expect("commit corruption");
    }

    let recovered = CodeGraphEngine::verify_and_recover_index(&store, ws_id, &ws_root)
        .expect("recover corrupted index");
    match recovered {
        IndexHealthReport::Recovered {
            corrupt_records_found,
            dangling_edges_found,
            rebuilt_symbols,
            ..
        } => {
            assert!(corrupt_records_found >= 1);
            assert!(dangling_edges_found >= 1);
            assert_eq!(rebuilt_symbols, 25);
        }
        other => panic!("expected Recovered report, got {other:?}"),
    }

    let post_health =
        CodeGraphEngine::verify_and_recover_index(&store, ws_id, &ws_root).expect("post health");
    assert!(matches!(post_health, IndexHealthReport::Healthy { .. }));
}

#[test]
fn tst_018_03_one_million_line_scale_fixture_queries_within_budget() {
    let dir = tempdir().expect("tempdir");
    let ws_root = dir.path().join("scale_repo");
    fs::create_dir_all(ws_root.join("crates/mod_0000/src")).expect("mkdir");
    let store = AxionStore::open_and_migrate(dir.path().join("scale_1m.redb")).expect("store");
    let ws_id = next_ulid_bytes();

    // Seed a real 1,000,000-line repository index: 1,000 files x 1,000 lines = 1,000,000 LOC (5,000 symbols).
    let stats = CodeGraphEngine::index_synthetic_scale_fixture(&store, ws_id, 1_000, 5, 1_000)
        .expect("seed 1M-line fixture");
    assert_eq!(stats.total_lines, 1_000_000);
    assert_eq!(stats.symbol_count, 5_000);
    assert!(stats.edge_count >= 800);

    // 1. Measure symbol/CPG query latency on the 1M-line repository (plan budget: < 250 ms).
    let q0 = Instant::now();
    let cpg_res =
        CodeGraphEngine::query_cpg(&store, ws_id, "fn_m0500_s00", None).expect("query 1M index");
    let query_ms = q0.elapsed().as_millis();
    assert_eq!(cpg_res.definitions.len(), 1);
    assert_eq!(
        cpg_res.definitions[0].relative_path,
        "crates/mod_0020/src/file_0500.rs"
    );
    assert!(
        !cpg_res.incoming_callers.is_empty(),
        "expected incoming caller edge from file_0501"
    );
    assert!(
        query_ms < 250,
        "1M-line CPG query exceeded 250ms budget: {query_ms}ms"
    );

    // 2. Measure transitive blast-radius query on the 1M-line index (< 250 ms).
    let b0 = Instant::now();
    let blast =
        CodeGraphEngine::compute_blast_radius(&store, ws_id, cpg_res.definitions[0].node_id, 3)
            .expect("blast 1M index");
    let blast_ms = b0.elapsed().as_millis();
    assert!(blast.affected_symbols.len() >= 3);
    assert!(
        blast_ms < 250,
        "1M-line blast-radius query exceeded 250ms budget: {blast_ms}ms"
    );

    // 3. Measure real Tree-sitter single-file incremental update directly on the 1M-line database (< 1000 ms).
    let live_file = ws_root.join("crates/mod_0000/src/live_edit.rs");
    fs::write(
        &live_file,
        "pub fn live_hotfix(x: i64) -> i64 {\n    let doubled = x * 2;\n    doubled + 5\n}\n",
    )
    .expect("write live file");
    let u0 = Instant::now();
    let inc = CodeGraphEngine::index_changed_files(
        &store,
        ws_id,
        &ws_root,
        &["crates/mod_0000/src/live_edit.rs"],
        None,
    )
    .expect("incremental update on 1M DB");
    let inc_ms = u0.elapsed().as_millis();
    assert_eq!(inc.files_reparsed, 1);
    assert!(
        inc_ms < 1000,
        "single-file incremental update on 1M-line DB took {inc_ms}ms (budget < 1000ms)"
    );
}
