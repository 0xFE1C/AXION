# Plan - Feature 013 - Skills and marketplace

Status: **Authoritative (M8 — approved at G5 M7, 2026-12-02)** · Milestone: M8
Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · ADR: [ADR-0019](../../decisions/ADR-0019-skills-trust.md)

## 1. Summary and approach

`axion-services::skills_marketplace` extends `ExtensionRegistry` (`extensions.rs`) with full Agent Skills folder validation, lazy on-demand resource loading, in-app skill authoring/editing, cryptographic Ed25519 marketplace verification (`ring::signature::ED25519`), offline signed registry caching, mandatory user permission review before install/update, and sandboxed script execution strictly capped by user-granted permissions.

## 2. Constitution check

| Article | Pass | Notes |
| --- | --- | --- |
| I Product | PASS | Open Agent Skills folder format, safe curated signed registry, no dead ends on invalid layout or unverified signature. |
| II Architecture | PASS | Skill loader, Ed25519 verifier, and sandboxed script runner sit behind clean traits/functions in `axion-services`; `axion-core` & `axion-ui` boundaries untouched. |
| III Security | PASS | Ed25519 signature verification before execution (`NFR-013-01`); scripts run inside `SandboxedExecutor` (`NFR-013-02`); `allowed-tools` is advisory only; escalation beyond granted permissions is hard-denied and logged to `TABLE_AUDIT_LOG`; path traversal blocked. |
| IV Connectivity | PASS | Offline signed cache avoids live network dependency (`ADR-0019`). |
| V Quality | PASS | `TST-013-01`..`03` cover layout validation/on-demand load, Ed25519 verification + review + sandbox, and permission escalation denial. |
| VI Supply chain | PASS | Reuses workspace `ring = "0.17"` (zero new third-party crates in `Cargo.lock`). |
| VII UX | PASS | Invalid schemas display exact violation + fix path; marketplace review displays publisher, signature state, version, and declared permissions; no silent install/update (`NFR-013-03`). |
| VIII Governance | PASS | Spec -> plan -> tasks -> code -> evidence ledger (`TASK-013-01`..`05`). |

## 3. Architecture and components

- `crates/axion-services/src/skills_marketplace.rs`:
  - `SkillFolderManifest`, `SkillLayoutViolation`, `validate_skill_folder`, `create_or_edit_skill`, `load_skill_on_demand` (async `tokio::fs`, non-blocking UI `NFR-013-04`, path-traversal guard).
  - `MarketplaceSkillEntry`, `SignatureStatus` (`Verified`, `UnverifiedReadOnly`, `Revoked`), `sign_marketplace_entry_ed25519`, `verify_marketplace_signature`, `OfflineMarketplaceCache`.
  - `SkillInstallReview`, `install_marketplace_skill` (explicit review required for install and update, project-level trust check, read-only inspection only when unverified `REQ-013-02` §8).
  - `SkillExecutionGrant`, `execute_skill_script` (strict permission ceiling check + `SandboxedExecutor` execution + immutable `TABLE_AUDIT_LOG` entry on denial `AC-013-03`).

## 4. Data model and storage

- Indexed skills and trust metadata persist in `AxionStore` (`TABLE_SKILLS_AND_PROCEDURES`, `ExtensionKind::Skill`) and `TABLE_AUDIT_LOG`. Offline signed registry cache persists as JSON under the workspace/app cache directory.

## 5. Contracts

- **Canonical Signing Message:** `axion-skill-v1|{skill_id}|{publisher_id}|{version}|{payload_sha256}|{sorted_perms}` signed with Ed25519 (`ring::signature::ED25519`).
- **Advisory Frontmatter:** `allowed-tools` in `SKILL.md` is informational; runtime execution enforces `granted_permissions ∩ PermissionPolicy`.

## 6. Key decisions (ADR links)

- [ADR-0001 license](../../decisions/ADR-0001-license.md)
- [ADR-0009 sandbox per OS](../../decisions/ADR-0009-sandbox-per-os.md)
- [ADR-0019 skills trust model](../../decisions/ADR-0019-skills-trust.md)

## 7. Test strategy

- `TST-013-01` (`AC-013-01`): `crates/axion-services/tests/workflows_m8_acceptance.rs` — valid skill creation/editing + lazy on-demand `SKILL.md`/resource loading + path-traversal rejection + invalid layout disabled with exact schema error & fix link.
- `TST-013-02` (`AC-013-02`): Ed25519-signed marketplace entry review, silent-install refusal, revoked-skill rejection, unverified read-only-only guard, offline cache fallback, and sandboxed script execution.
- `TST-013-03` (`AC-013-03`): Skill requesting an ungranted permission (`DestructiveShell` / `WriteWorkspace` beyond grant) is hard-denied and logged in `TABLE_AUDIT_LOG`.

## 8. Fallback implementations and degradation behavior

- `REQ-013-01` §8: Invalid skill folder stays disabled and returns structured schema violation + fix link.
- `REQ-013-02` §8: Unverified signature permits read-only inspection of `SKILL.md` only and refuses installation for execution / script invocation; offline registry serves cached signed entries.

## 9. Security and threat notes

- Every skill script executes inside `SandboxedExecutor` with isolated `HOME`, scrubbed secret environment variables, and permission-ceiling enforcement. Revoked skills are refused immediately.

## 10. Rollout, migration, rollback

- Uses existing `TABLE_SKILLS_AND_PROCEDURES` and `TABLE_AUDIT_LOG` (`schema v1`, zero migration needed).

## 11. Risks and mitigations

- **Project-level untrusted skills:** gated by explicit `project_trusted` confirmation before activation (`ADR-0019`).

## 12. Research references

- [R04 Tool protocols & Agent Skills](../../research/findings/R04-tool-protocols.md) · [ADR-0019](../../decisions/ADR-0019-skills-trust.md).
