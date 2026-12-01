//! Integration tests for `T013`: multi-language incremental Tree-sitter indexing,
//! >= 70% token-saving symbol slicing, and transitive blast-radius analysis in `redb`.

use axion_codegraph::CodeGraphEngine;
use axion_storage::{AxionStore, next_ulid_bytes};
use std::fs;
use tempfile::tempdir;

#[test]
fn codegraph_indexes_incrementally_slices_tokens_and_computes_blast_radius()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let ws_root = dir.path().join("workspace");
    fs::create_dir_all(ws_root.join("src"))?;

    // Large Rust file with filler symbols to verify >= 70% token savings on surgical slicing.
    let mut core_rs =
        String::from("pub fn compute_tax(amount: i64) -> i64 {\n    amount * 11 / 100\n}\n\n");
    for i in 0..40 {
        core_rs.push_str(&format!(
            "pub fn filler_helper_{i}(x: i64) -> i64 {{\n    let a = x + {i};\n    let b = a * 2;\n    b - {i}\n}}\n\n"
        ));
    }
    fs::write(ws_root.join("src/core.rs"), &core_rs)?;

    // Direct caller & transitive 2-hop caller across files.
    fs::write(
        ws_root.join("src/invoice.rs"),
        "pub fn build_invoice(v: i64) -> i64 {\n    compute_tax(v) + v\n}\n",
    )?;
    fs::write(
        ws_root.join("src/checkout.rs"),
        "pub fn process_checkout(v: i64) -> i64 {\n    build_invoice(v)\n}\n",
    )?;

    // Multi-language files (TSX, Python, Go).
    fs::write(
        ws_root.join("src/PricingCard.tsx"),
        "export function PricingCard() { return <div>Price</div>; }\n",
    )?;
    fs::write(
        ws_root.join("src/analytics.py"),
        "def run_forecast(rows):\n    return len(rows)\n",
    )?;
    fs::write(
        ws_root.join("src/worker.go"),
        "package worker\nfunc DispatchJob() int { return 1 }\n",
    )?;

    let store = AxionStore::open_and_migrate(dir.path().join("cg.redb"))?;
    let ws_id = next_ulid_bytes();

    // 1. Full initial index.
    let stats1 = CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true)?;
    assert_eq!(stats1.files_scanned, 6);
    assert_eq!(stats1.files_reparsed, 6);
    assert!(stats1.symbol_count >= 46);
    assert!(stats1.edge_count >= 2);

    // 2. Incremental re-index skips ALL unchanged files (blake3 cache).
    let stats2 = CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true)?;
    assert_eq!(stats2.files_scanned, 6);
    assert_eq!(stats2.files_reparsed, 0);

    // 3. Editing 1 file reparses ONLY that 1 file.
    fs::write(
        ws_root.join("src/analytics.py"),
        "def run_forecast(rows):\n    return len(rows) + 1\n",
    )?;
    let stats3 = CodeGraphEngine::index_workspace(&store, ws_id, &ws_root, true)?;
    assert_eq!(stats3.files_reparsed, 1);

    // 4. Surgical symbol slice achieves >= 70% token reduction vs raw file dump.
    let slices = CodeGraphEngine::get_symbol_slice(&store, ws_id, &ws_root, "compute_tax", 2048)?;
    assert_eq!(slices.len(), 1);
    assert_eq!(slices[0].relative_path, "src/core.rs");
    assert!(slices[0].source_excerpt.contains("amount * 11 / 100"));
    assert!(
        slices[0].source_excerpt.len() * 100 / core_rs.len() <= 30,
        "expected >= 70% token savings vs raw file dump"
    );

    // 5. Transitive blast radius (depth = 2) traces compute_tax <- build_invoice <- process_checkout!
    let blast = CodeGraphEngine::compute_blast_radius(&store, ws_id, slices[0].node_id, 2)?;
    assert_eq!(blast.root_symbol, "compute_tax");
    assert_eq!(
        blast.affected_symbols,
        vec!["build_invoice".to_string(), "process_checkout".to_string()]
    );
    assert_eq!(
        blast.affected_files,
        vec!["src/checkout.rs".to_string(), "src/invoice.rs".to_string()]
    );
    Ok(())
}
