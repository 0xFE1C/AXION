# Feature 003 - Storage (redb)

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M0 · Depends on: none · Personas: P1, P2, P5
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

Sessions are an append-only event log with materialized views. Storage must survive forced kills, migrate with a backup, and stay searchable at 100k messages.

## 2. Goals and non-goals

### Goals

- No committed turn is lost after a forced kill.
- Every migration is preceded by a restorable backup.
- Large artifacts are content-addressed and indexed.
- Cross-session search returns under 200 ms at 100k messages.

### Non-goals

- Cloud sync or multi-device replication.
- A general-purpose database for other apps.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: no committed turn is lost after a forced kill.
- As a knowledge worker (P2), I want the following outcome: every migration is preceded by a restorable backup.
- As a privacy-focused user (P5), I want the following outcome: large artifacts are content-addressed and indexed.
- As a solo full-stack or mobile developer (P1), I want the following outcome: cross-session search returns under 200 ms at 100k messages.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-003-01 | The system shall keep app data in a versioned redb database per profile, with automatic backup before any migration. | MUST | seed §4.4 |
| REQ-003-02 | Session history shall be an append-only event log with materialized views; after a forced process kill, no committed turn shall be lost. | MUST | seed §4.4 |
| REQ-003-03 | Large artifacts shall be stored as content-addressed files indexed in redb. | MUST | seed §4.4 |
| REQ-003-04 | Cross-session search shall return results under 200 ms for 100,000 messages. | MUST | seed §4.4 |
| REQ-003-05 | Sessions shall be exportable and importable as documented JSON, with optional encryption at rest. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-003-01 | Given an existing profile database, when a migration runs, then a backup exists first, the schema version is recorded, and a failed migration restores the backup. | REQ-003-01 | storage contract + crash recovery |
| AC-003-02 | Given a committed turn, when the process is force-killed, then reopening shows the turn and views rebuild from the log. | REQ-003-02 | storage contract + crash recovery |
| AC-003-03 | Given an artifact, when stored, then its bytes are hashed and indexed, and identical bytes reuse the same blob. | REQ-003-03 | storage contract + crash recovery |
| AC-003-04 | Given 100,000 messages, when a search runs, then results return in under 200 ms on reference hardware. | REQ-003-04 | storage contract + crash recovery |
| AC-003-05 | Given a session, when exported, then the JSON imports into an equivalent session; encryption is optional and documented. | REQ-003-05 | storage contract + crash recovery |
| AC-003-06 | Given a forced kill during a write, when the app restarts, then the committed turn is present and the views match the log. | REQ-003-02 | forced-kill recovery test |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-003-01 | Search p95 under 200 ms at 100k messages. | Measured per test strategy and the feature plan |
| NFR-003-02 | Migration always creates a backup. | Measured per test strategy and the feature plan |
| NFR-003-03 | One writer actor, concurrent readers. | Measured per test strategy and the feature plan |
| NFR-003-04 | Big-endian composite keys for ordered scans. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- Disk full during write.
- Two app instances on one profile.
- Clock skew in event ordering.
- Very large artifacts.
- Interrupted migration.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-003-01 | If the backup fails, abort the migration, keep the old database read-only, and offer JSON export. |
| REQ-003-02 | If a log segment is corrupt, quarantine it, rebuild the views, and surface a recovery report. |
| REQ-003-03 | If hashing or storage fails, keep a session-local temporary artifact and mark it non-durable. |
| REQ-003-04 | If the index is stale or corrupt, fall back to a linear scan with a warning and rebuild the index. |
| REQ-003-05 | If schema versions differ, show a migration preview and refuse a lossy import without explicit consent. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Cloud synchronization.
- Server-side sharing.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Encryption default.]
- [NEEDS CLARIFICATION: Search engine choice (ADR-0005).]

---
Traceability: REQ-003-01, REQ-003-02, REQ-003-03, REQ-003-04, REQ-003-05 -> AC-003-01, AC-003-02, AC-003-03, AC-003-04, AC-003-05, AC-003-06. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
