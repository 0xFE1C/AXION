# Data Model (G3 Draft)

Status: **Draft for G3 approval** · Last updated: 2026-12-01
Related: [ADR-0004](../decisions/ADR-0004-event-sourced-sessions.md),
[ADR-0005](../decisions/ADR-0005-redb-schema-search.md), seed §5.4, [R10](../research/findings/R10-storage-redb.md).

## 1. Principles

- **Event-sourced sessions.** An append-only event log is the source of truth; UI state is a
  projection (`message_views`). Checkpoints cover workspace changes.
- **One writer, many readers.** A single writer actor serializes writes; readers use redb MVCC.
- **Versioned values.** Every serialized value carries a schema version; migrations are explicit.
- **Content-addressed blobs.** Bytes are hashed with BLAKE3 and stored on disk; redb indexes them.
- **No secrets.** Tokens and passwords live only in the OS keychain (ADR-0020); tables store labels
  and health, never secret material.
- **Backup before migration.** A restorable copy exists before any schema change (REQ-003-01).
- **Export/import.** Sessions and settings can leave as documented JSON without secrets.

## 2. Identifier and key encoding

- IDs are 16-byte ULIDs (`IdBytes`) stored and compared big-endian, giving time-ordered prefixes.
- Composite keys concatenate fixed-width fields; variable strings are length-prefixed; u64 fields
  are big-endian. Example: `events[(session_id, seq_be)]`.
- Keys never embed user text or secrets. Human labels live in values.
- Account labels are unique per provider only for display; the key is a random account id.

## 3. Tables

| Table | Key | Value | Notes |
| --- | --- | --- | --- |
| `meta` | `&str` | `MetaValue` | `schema_version`, `profile_id`, `created_at` |
| `profiles` | `profile_id` | `ProfileRecord` | name, created_at, theme/locale defaults |
| `workspaces` | `workspace_id` | `WorkspaceRecord` | path, name, git remote/branch (no secrets) |
| `sessions` | `session_id` | `SessionRecord` | workspace, title, status, model, created/updated |
| `events` | `(session_id, seq_be)` | `EventEnvelope` | append-only; kind, schema, payload, ts, actor |
| `message_views` | `(session_id, message_id)` | `MessageView` | projection: parts, usage, status |
| `artifact_index` | `(session_id, blake3)` | `ArtifactRecord` | relative path, size, mime, created |
| `providers` | `provider_id` | `ProviderConfig` | kind, base_url, default model (no secrets) |
| `accounts` | `account_id` | `AccountRecord` | provider_id, label, pinned level, status (no secrets) |
| `auth_level_health` | `(provider_id, account_id, level)` | `HealthRecord` | status, last_probe, reason |
| `probe_log` | `(timestamp_be, probe_id)` | `ProbeRecord` | bounded log of health probes |
| `adapter_defs` | `adapter_id` | `AdapterDef` | versioned JSON; no secrets |
| `shim_rules` | `rule_set_id` | `RuleSet` | version, signature ref, JSON rules |
| `turn_queue` | `queue_seq_be` | `QueuedTurn` | canonical messages, reason, attempts, next_retry |
| `model_cache` | `model_id` | `ModelCapabilities` | tools, vision, context, caching, streaming |
| `skills` | `skill_id` | `SkillRecord` | publisher, version, signature, permissions |
| `automations` | `automation_id` | `AutomationDef` | trigger, permission profile, budget |
| `runs` | `(automation_id, run_seq_be)` | `RunRecord` | status, result, retry, notification |
| `audit_log` | `(timestamp_be, audit_id)` | `AuditEvent` | append-only: approvals, tool calls, permissions |
| `search_index` | external | tantivy directory | indexed message ids; rebuildable |

`message_views`, `artifact_index`, and `search_index` are projections and may be rebuilt; `events`,
`audit_log`, and `turn_queue` are never silently discarded.

## 4. Event envelope

```
EventEnvelope {
  id: IdBytes,            // ULID
  session_id: IdBytes,
  seq: u64,               // monotonic per session, big-endian key part
  kind: EventKind,        // message, tool_call, tool_result, approval, checkpoint, permission, error, ...
  schema: u16,            // payload schema version
  ts: i64,                // unix millis, sortable with seq for display
  actor: Actor,           // user, agent, system, tool
  payload: Vec<u8>,       // postcard-encoded, schema-tagged
}
```

Rules: `seq` is unique per session and never reused; replay validates schema and sequence; an
unknown schema is an error, not a guess. Sensitive fields are absent by construction, not redacted
after the fact.

## 5. Canonical message and part storage

A `MessageView` stores role, parts, usage, model/provider/level, status, and timestamps. Parts are
`text`, `reasoning`, `tool_call`, `tool_result`, `image`, `usage`, `error`, or `opaque(provider, blob)`.
Tool calls/results preserve ids and provider metadata needed for replay. Lossy conversions are marked
on the part, never hidden.

## 6. Blobs

- Hash: BLAKE3 over bytes; path `blobs/<2>/<2>/<hash>`; redb indexes `(session_id, hash)`.
- Deduplicate by hash; reference counting or mark-and-sweep GC with a retention policy.
- Screenshots, recordings, documents, and extracted files are blobs; never store them inline.
- Verify hash on read; a mismatch quarantines the blob and reports it.

## 7. Search

- tantivy index behind `SearchPort`; fields: session id, message id, role, text, model, ts.
- Index updates are async from the writer; a missing index falls back to a linear scan.
- Target: p95 < 200 ms at 100k messages (REQ-003-04); the fixture is an M0/M1 deliverable.
- Rebuild from `message_views` at any time; index corruption is recoverable.

## 8. Migrations and redb upgrade

- redb 2.6.4 is pinned; upstream 5.0.0 changes key encodings and removes inherent read APIs.
- Upgrade plan: backup -> `Database::upgrade()` from 2.6 -> run key-encoding fixtures for every table
  -> keep the old file until the new one passes -> rollback on failure.
- Schema versions are monotonic; a downgrade is refused unless the user explicitly restores a backup.
- Migration tests cover empty, small, and 100k-message databases.

## 9. Retention and privacy

- Checkpoints: last 100 or 7 days, whichever first (G2 default).
- `probe_log` and `runs`: bounded by count/time, configurable.
- `audit_log`: append-only for the profile lifetime; exportable; no secrets.
- Artifacts: user-controlled deletion; GC only removes unreferenced blobs.
- Export excludes secrets; import never overwrites existing sessions without confirmation.
- Encryption at rest remains optional and off by default (G2 open item for ADR-0005 follow-up).

## 10. Open items

- Encryption default and key source (optional at launch).
- redb 5.x adoption date and multiprocess read requirement.
- Exact tantivy fields and tokenizer for code/mixed-language text.
- Retention defaults for recordings and screenshots.
