# Evidence Ledger

Every completed task appends one JSON object to [`evidence-ledger.jsonl`](evidence-ledger.jsonl).
This is the machine-checkable proof behind `DONE`; a task without a ledger row is not done.

## Format

```json
{"task_id":"TASK-003-02","commit":"<sha>","command":"cargo test -p axion-storage","exit_code":0,"tests_passed":12,"tests_failed":0,"evidence":"target/test-reports/storage.xml","timestamp":"2026-12-01T12:00:00Z"}
```

Required fields: `task_id`, `commit`, `command`, `exit_code`, `tests_passed`, `tests_failed`,
`evidence`, `timestamp`. `evidence` is a path to test output, a screenshot, or a recording.
Secrets never appear in the ledger; if a command would print one, redact it before appending.

## Rules

- One row per task completion; a failed run may be recorded and later replaced by a passing row.
- `exit_code` must be 0 and `tests_failed` must be 0 for a `DONE` claim.
- The commit must contain the task's code/tests/docs; the CI checks the commit exists.
- The ledger is append-only; never edit or delete a historical row.
- `scripts/validate_specs.py` validates the JSON shape of every row.

## Example (not a real run)

The schema row in the JSONL is a comment:

```json
{"_schema":"axion-evidence/1","note":"append one object per completed task"}
```
