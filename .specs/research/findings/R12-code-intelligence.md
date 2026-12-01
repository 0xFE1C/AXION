# R12 - Code Intelligence

Status: **Decided** (CPG scope recommendation); two correctness defects found in the local indexer.
Access date for all sources: 2026-12-01.

## 1. Findings

- Tree-sitter is an incremental parser generator with a query language for structural matching; the
  local repo pins `tree-sitter` 0.25 with grammars at 0.23-0.25 while upstream is 0.27.2. Grammar ABI
  coupling makes this a coordinated bump.
- LSP **3.18 is current**, 3.19 upcoming. rust-analyzer internals are published as `ra_ap_*` 0.0.369
  (MIT/Apache) but remain 0.x with per-release breakage. Joern is Apache-2.0 but JVM/Scala - concept,
  not an embedded dependency.

### Local indexer defects (`crates/axion-codegraph/src/indexer.rs`)

| Defect | Consequence |
| --- | --- |
| Call edges resolve by bare symbol name (lines 211-234) | A callee name matching any workspace symbol creates edges to all of them; blast radius over-approximates |
| On reparse, stale nodes are removed but `TABLE_CODEGRAPH_EDGES` entries are never deleted (edges table opened only for insert) | Dangling edges accumulate across edits |
| Every run re-reads and hashes all files (lines 118-121) | Incremental cost is O(repo bytes), not O(changed files) |

## 2. Recommendation: CPG scope (open decision #13)

Define AXION's CPG as a **bounded, versioned** graph with three edge layers:

1. **Structural:** `contains`/`declares` from tree-sitter.
2. **Calls/imports:** resolved **lexically first** (same file, then same crate/path), falling back to
   LSP `textDocument/definition` when a rust-analyzer instance is available. Unresolved edges must be
   recorded as `calls_unresolved`, never broadcast by bare name.
3. **Intraprocedural def-use:** `dataflow_local` computed per function body.

Explicitly **exclude** interprocedural data flow, points-to/alias analysis, and taint propagation from
v1. Fix the two indexer defects and add a `revision` column before freezing the schema.

## 3. Adopt / reject

- **Adopt:** tree-sitter for parsing and queries; LSP over stdio for definitions/references; the
  three-layer bounded CPG above.
- **Adopt-with-work:** upgrade tree-sitter and grammars together; `ra_ap_*` only if a stable LSP client
  cannot be built.
- **Reject:** Joern as an embedded dependency; interprocedural/points-to/taint analysis in v1.

## 4. Risks and open questions

- No AXION benchmark exists for "<1 s/file" or 1M-line repositories; tree-sitter's keystroke claim is
  an upstream design goal, not our measurement.
- Grammar/ABI upgrades are coupled; pin and test together.
- CPG correctness depends on the fix for ambiguous call resolution; fixtures are required.

## 5. References

- Tree-sitter: https://tree-sitter.github.io/tree-sitter/ and
  https://tree-sitter.github.io/tree-sitter/using-parsers/queries/1-syntax.html
- LSP 3.18: https://microsoft.github.io/language-server-protocol/specifications/lsp/3.18/specification/
- Joern: https://github.com/joernio/joern
- Local: `crates/axion-codegraph/src/{parser,indexer}.rs`, `tests/codegraph_engine.rs`.

## 6. Acceptance bar

Requires indexer fixes, a `revision` column, and scale fixtures; M10 work. The scope recommendation
closes decision #13 pending owner approval.
