# Glossary

Status: Draft (seed §1.7, §2.5, §5.4) · Extended at G1

| Term | Meaning |
| --- | --- |
| **Canonical message model** | Provider-agnostic transcript representation rich enough to swap provider, account, or ladder level mid-session without rebuilding history. |
| **Ladder / level (L0–L5)** | The supported subscription-connectivity techniques: official OAuth, local credential reuse, manual capture, provider binary/CLI, own OAuth client, fingerprint matching. L6/L7 were removed by ADR-0026. |
| **Status label** | `official`, `tolerated`, `unofficial`, `fragile` — records compliance posture; never blocks a working level. |
| **Green provider** | A provider with at least one ladder level passing end-to-end in CI at release time. |
| **Capability file** | Signed, remotely updatable data that can flip a level off, reorder the ladder, or push client IDs/headers/shim rules without a release. |
| **Remote surface** | Shared abstraction for frames-in/input-out views (browser, emulator, devices). |
| **Checkpoint** | A reversible snapshot of workspace changes so an agent step can be undone. |
| **Permission tier** | Read-only, Workspace Write (default), Workspace + Network, Full Access (explicit, time-boxed). |
| **Port / adapter** | A trait describing an external effect (port) and a concrete implementation (adapter); every port has a preferred and a fallback implementation. |
| **Turn queue** | Preserved turns waiting to retry when connectivity returns; never silently dropped. |
| **Degradation** | Falling back to a lower level, another account, or a local model with a visible banner. |
| **Reference** | A public repository cloned for study, pinned by commit and SPDX license in `references.md`. |
| **Gate / Gate Report** | A phase checkpoint that stops work until the product owner approves a written report. |
