# R10 - Storage (redb)

Status: **Researched**; the pinned redb is two majors behind, FTS latency is unproven, and local
migration/recovery code has defects.
Access date for all sources: 2026-12-01.

## 1. Findings

- redb 2.6.4 provides ACID transactions, MVCC with concurrent readers and one writer without blocking,
  crash safety by default, savepoints/rollbacks, BTreeMap ordering, and durability levels
  `None`/`Eventual`/`Immediate`/`Paranoid` (Paranoid = two-phase commit).
- Upstream is **5.0.0 (2026-11-18)**:
  - 3.0 dropped file format v2 (use `Database::upgrade()` from 2.6) and changed variable-width tuple
    encoding.
  - 5.0 changed encoding of `Option<&str|String|bool|char>` (requires `Legacy<T>` to read old data) and
    removed inherent `ReadOnlyTable::get/range`.
  - AXION keys such as `(IdBytes, &str, u64)` and `(&str, &str)` are affected.
- Tantivy 0.27.0 (MIT) claims `<10 ms` startup and roughly 2x Lucene on its own benchmark; there is
  **no published 100k-document latency figure**. The `<200 ms for 100k messages` target remains
  unproven.
- Local storage gaps:
  - No backup file is created before migration.
  - `restore_migration_savepoint` swallows errors (`let _ =`).
  - `decode_envelope` re-encodes payloads to verify blake3, doubling postcard cost per read.
  - The 2.6 pin blocks `Key::separator`, `ReadOnlyDatabase`, multiprocess support (4.3+), and v3
    format savings.

## 2. Recommendation

- **Adopt** redb for the event log and views, but schedule a 2.6 -> 5.x upgrade with
  `Database::upgrade()` from 2.6, a backup first, and key-encoding tests for every affected table.
- **Adopt** tantivy behind a search port with a linear-scan (or SQLite FTS5) fallback; do not claim the
  200 ms budget until a fixture measures it.
- **Fix before M0/M1:** backup-before-migration, error propagation in restore, single-decode reads, and
  a recovery report.
- **Adopt-with-work:** encryption at rest (optional), export/import JSON, and crc/hash verification
  without double decode.

## 3. Risks and open questions

- The 5.x key-encoding changes can silently mismatch types (`TableTypeMismatch`); fixtures must cover
  every key shape.
- Search latency at 100k messages is unmeasured; the index design is still an ADR-0005 input.
- Backup retention and restore UX are undefined.
- Multi-process access is only available in newer redb; decide whether AXION needs it.

## 4. References

- redb 2.6 docs: https://docs.rs/redb/2.6.4/redb/
- redb changelog: https://github.com/cberner/redb/blob/master/CHANGELOG.md
- tantivy: https://github.com/quickwit-oss/tantivy
- Local: `crates/axion-storage/src/{store,schema,migrations,savepoint}.rs`,
  `tests/storage_contract.rs`.

## 5. Acceptance bar

Requires S-07 crash-recovery and a 100k-message search fixture plus a migration test from the current
schema to the chosen redb version. No durability or latency claim is made today.
