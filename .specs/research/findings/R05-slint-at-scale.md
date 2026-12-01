# R05 — Slint at Scale (in progress)

Status: **In progress** · Started 2026-12-01 · Acceptance bar not yet met (see §6)
Owner: research lead · Consumed by: M0, G1 UI deliverables, ADR-0001/0003/0018, spike S-01

## 1. Questions

1. How do Slint 1.19 and tokio share threads without blocking the UI?
2. How do we virtualize a 10,000-message transcript and keep scrolling smooth?
3. How do themes switch live, and what does snapshot testing look like for nine themes?
4. What is the i18n workflow (source strings, catalogs, RTL, font scaling)?
5. What accessibility does Slint expose today, and what is missing?
6. What are the viable code-editor and terminal widget options?
7. What are the licensing options and their obligations (ADR-0001)?
8. What are realistic startup, memory, and frame-rate budgets for S-01?

## 2. Verified locally (2026-12-01)

| Fact | Evidence |
| --- | --- |
| Slint 1.19.1; license expression `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` | `cargo metadata` |
| Renderers present: winit backend, FemtoVG and software renderer | `cargo check` output (`i-slint-backend-winit`, `femtovg`, `software`); `Cargo.lock` |
| UI updates from async work go through `slint::invoke_from_event_loop` | `crates/axion-app/src/main.rs:213`, `boot_bridge.rs:153,182,210` |
| Nine themes: 8 palettes + System Sync (`-1`), 320 ms palette cross-fade | `ui/theme.slint`, `ui/components/theme_card.slint` |
| i18n uses bundled gettext catalogs built by `build.rs` (`with_bundled_translations`) and `select_bundled_translation`; 271 `@tr()` call sites across 21 `.slint` files; 11 locales | `crates/axion-app/build.rs:17–33`, `appearance.rs:70–118`, `ui/**/*.slint`, `translations/` |
| UI tests run headless with `MinimalSoftwareWindow` and a custom `Platform` | `crates/axion-app/tests/home_view_shell.rs:1–40` |
| A startup benchmark test exists | `crates/axion-app/tests/startup_benchmark.rs` |
| **The transcript is not virtualized**: `WorkbenchView.slint:305` renders `for entry in timeline-entries` inside a `Flickable`, so all entries are instantiated | `ui/WorkbenchView.slint:246,305` |
| No image-snapshot comparison harness was found; tests assert properties/states, not rendered pixels | test sources inspected |

## 3. License summary (feeds ADR-0001)

| Option | Obligation | Cost | Compatibility with Apache-2.0 project |
| --- | --- | --- | --- |
| GPL-3.0 | Copyleft on the distributed combined work | Free | Project would need to be GPLv3 |
| Royalty-free 2.0 | Attribution via `AboutSlint` in About/splash **or** badge on a public download page; no embedded; no standalone; keep notices; no source obligation | Free | Yes, application license unconstrained |
| Software License 3.0 | Paid per-seat plan; audit rights; no attribution | Subscription | Yes, but recurring cost |

Full analysis: [`../../decisions/ADR-0001-license.md`](../../decisions/ADR-0001-license.md).

## 4. Preliminary adopt / reject

- **Adopt:** separate tokio runtime off the UI thread; `invoke_from_event_loop` for all UI
  mutations; headless `MinimalSoftwareWindow` for deterministic tests; bundled gettext catalogs;
  theme tokens in a Slint global.
- **Adopt with work:** a virtualized transcript (replace the eager `for` with a list view and a
  paged model); rendered snapshot tests per theme; accessibility audit.
- **Reject:** rendering streamed frames by rebuilding the whole model each tick; unbatched
  per-token model updates (must batch at ≤ 60 Hz per seed §5.3).

## 5. Open questions (must be closed by primary sources or S-01)

- [ ] Exact Slint list-view virtualization API in 1.19 and measured behavior at 10k rows.
- [ ] Official threading guidance and the cost of `invoke_from_event_loop` under token streaming.
- [ ] Snapshot-testing approach (image capture in CI across three OSes).
- [ ] Accessibility tree support and screen-reader behavior per OS.
- [ ] Code editor and terminal widget choices (native Slint text input vs embedding).
- [ ] Binary size and cold-start cost with each renderer.
- [ ] RTL and font-scaling behavior across the 11 locales.

## 6. Acceptance bar (not yet met)

Finding is complete when each open question is answered from Slint documentation/source with an
access date, the transcript virtualization approach is specified for S-01, and the licensing table
is confirmed against the license text (done) and reviewed for ADR-0001. Until then this file stays
**In progress**; no performance claim is made.

## 7. References

- Slint pricing, https://slint.dev/pricing (accessed 2026-12-01).
- Slint Terms and Conditions, Royalty-free License 2.0, https://slint.dev/terms-and-conditions.html
  (accessed 2026-12-01).
- `slint-ui/slint` source at the 1.19.1 tag (planned; registry row REF-030).
- Local: `ui/`, `crates/axion-app/{build.rs,src/appearance.rs,tests/*}`.
