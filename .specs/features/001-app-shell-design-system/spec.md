# Feature 001 - App shell and design system

Status: **Draft** (seeded; approval at G1) · Owner: product · Last updated: 2026-12-01
Milestone: M0 · Depends on: none · Personas: P1, P2, P4, P6
Source: [seed §4.4](../../product/seed-package.md) · Research inputs: [research plan](../../research/research-plan.md)

## 1. Overview and context

The shell is the permanent work surface. One token source makes nine themes, keyboard-first navigation, and honest disabled states consistent across every screen.

## 2. Goals and non-goals

### Goals

- One design-token global drives color, typography, spacing, radius, elevation, and motion.
- Theme changes apply live without restart.
- Every user-facing action is reachable from the command palette and keyboard.
- A disabled control always explains itself and points to a next action.

### Non-goals

- A general-purpose component library beyond AXION's screens.
- Custom OS window decorations beyond the current native baseline.

## 3. User stories

- As a solo full-stack or mobile developer (P1), I want the following outcome: one design-token global drives color, typography, spacing, radius, elevation, and motion.
- As a knowledge worker (P2), I want the following outcome: theme changes apply live without restart.
- As a automator or power user (P4), I want the following outcome: every user-facing action is reachable from the command palette and keyboard.
- As a constrained-environment user (P6), I want the following outcome: a disabled control always explains itself and points to a next action.

## 4. Functional requirements (EARS)

| ID | Requirement | Priority | Source |
| --- | --- | --- | --- |
| REQ-001-01 | The UI shall define colors, typography, spacing, radius, elevation, and motion once as design tokens in a Slint global; each of the nine themes shall be a token set. | MUST | seed §4.4 |
| REQ-001-02 | When the user changes theme, the system shall apply it live without restart in under 100 ms. | MUST | seed §4.4 |
| REQ-001-03 | The shell shall provide a top bar (session tabs, command search), left sidebar, main canvas, collapsible right dock, and status bar. | MUST | seed §4.4 |
| REQ-001-04 | The command palette (Ctrl or Cmd+K) shall reach every user-facing action with fuzzy search and show shortcuts. | MUST | seed §4.4 |
| REQ-001-05 | When a control is disabled, the system shall expose a reason string and a next action on hover and on focus. | MUST | seed §4.4 |

## 5. Acceptance criteria

| ID | Given / When / Then | Requirements | Verification |
| --- | --- | --- | --- |
| AC-001-01 | Given a built UI, when any screen renders, then every color, type, spacing, radius, elevation, and motion value comes from the token global and a source scan finds no hard-coded palette values. | REQ-001-01 | UI snapshot + keyboard traversal |
| AC-001-02 | Given a running session, when the user selects another theme, then the whole UI reflects the new palette within 100 ms without restart, verified by an automated timing test. | REQ-001-02 | UI snapshot + keyboard traversal |
| AC-001-03 | Given any route, when the app renders, then top bar, sidebar, canvas, collapsible dock, and status bar are present with the interactions defined in the seed. | REQ-001-03 | UI snapshot + keyboard traversal |
| AC-001-04 | Given the app is focused, when the user presses Ctrl/Cmd+K, then a fuzzy-search palette lists every user-facing action with its shortcut and executes the selected action. | REQ-001-04 | UI snapshot + keyboard traversal |
| AC-001-05 | Given a disabled control, when the user hovers or focuses it, then a reason string and a next action are shown, verified by a test that enumerates disabled controls. | REQ-001-05 | UI snapshot + keyboard traversal |
| AC-001-06 | Given all nine themes, when contrast is measured, then body text passes WCAG AA. | REQ-001-01, REQ-001-02 | automated contrast check |
| AC-001-07 | Given a keyboard-only session, when the user traverses the app, then every action is reachable. | REQ-001-04 | automated traversal test |
| AC-001-08 | Given every disabled control, when enumerated, then none lacks a reason and a next action. | REQ-001-05 | disabled-control audit |

## 6. Non-functional requirements

| ID | Requirement | Verification |
| --- | --- | --- |
| NFR-001-01 | Theme switch completes in <100 ms on reference hardware. | Measured per test strategy and the feature plan |
| NFR-001-02 | Cold start to interactive shell is <1.5 s. | Measured per test strategy and the feature plan |
| NFR-001-03 | UI thread never blocks for more than one 16 ms frame during interaction. | Measured per test strategy and the feature plan |
| NFR-001-04 | Every screen has a snapshot in all nine themes, including System Sync under light and dark OS schemes. | Measured per test strategy and the feature plan |

## 7. Edge cases and failure modes

- System Sync follows an OS scheme change at runtime.
- Reduced-motion and high-contrast preferences.
- Font scaling and RTL readiness.
- Theme switch during streaming content.

## 8. Path when blocked (per requirement)

| Requirement | If the preferred route is unavailable |
| --- | --- |
| REQ-001-01 | If a third-party widget cannot read the token global, wrap it in an adapter with mapped values and a visual regression test; document the adapter in the plan. |
| REQ-001-02 | If a renderer cannot meet 100 ms, reload the window with a loading state, record the measured time, and file a performance issue. |
| REQ-001-03 | If a platform cannot support a detachable dock, keep it docked and state the reason and the path forward in the control's reason string. |
| REQ-001-04 | If an action cannot be invoked from the palette, expose it in a menu with the same shortcut and record a palette-coverage gap. |
| REQ-001-05 | If a control has no path forward, replace it with an explanatory empty state and an issue link. |

## 9. Security and privacy considerations

All tool output, web pages, emulator text, documents, and MCP results are untrusted data and never gain user authority (Constitution Art. III.2). Permission checks precede every effect. Secrets live only in the OS keychain and are redacted from logs, transcripts, and screenshots. Feature-specific risks are in §7 and the [threat model](../../quality/threat-model.md).

## 10. Out of scope

- Marketing site.
- Mobile or tablet client.
- Custom OS window decorations beyond the baseline.

## 11. Assumptions

- A-001: the repository is ahead of the seed's stated baseline; existing code is audited, not trusted.
- A-019: Windows 10 22H2+/11, macOS 13+, Linux x86_64 kernel 5.13+ (ratified at G0).
- A-020: this SDD is the authoritative reference for what to build.
- A-021: Apache-2.0 with Slint Royalty-free 2.0 attribution (ratified at G0).

## 12. Open questions

- [NEEDS CLARIFICATION: Default theme baseline (open decision #9).]
- [NEEDS CLARIFICATION: Scope of density modes.]

---
Traceability: REQ-001-01, REQ-001-02, REQ-001-03, REQ-001-04, REQ-001-05 -> AC-001-01, AC-001-02, AC-001-03, AC-001-04, AC-001-05, AC-001-06, AC-001-07, AC-001-08. Tasks: [tasks.md](tasks.md). Plan: [plan.md](plan.md).
