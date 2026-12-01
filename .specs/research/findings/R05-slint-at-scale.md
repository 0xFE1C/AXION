# R05 - Slint at Scale

Status: **Covered** for APIs and constraints; performance is **unmeasured** (S-01 required).
Access date for all sources: 2026-12-01.

## 1. Questions

How do Slint 1.19 and tokio share threads; how do we virtualize a 10k-message transcript; how do
themes, i18n, accessibility, and snapshot testing work; what are the licensing obligations?

## 2. Threading and async

- The Slint event loop runs on the **main thread**; every component is created there.
- Cross-thread updates use `slint::invoke_from_event_loop` or `Weak::upgrade_in_event_loop`.
- `ModelRc` is **not `Send`**. UI models must be mutated on the UI thread; data from tokio is
  marshalled back.
- Tokio integration is constrained: Tokio futures need a runtime context and may never complete
  because the Slint runtime cannot drive the Tokio runtime; a current-thread scheduler cannot run on
  the Slint thread. Use `slint::spawn_local` for UI-side futures and `async_compat::Compat` where
  needed, with a multi-thread Tokio runtime off-thread.
- Local baseline already uses `invoke_from_event_loop` at
  `crates/axion-app/src/main.rs:213` and `boot_bridge.rs:153,182,210`.

## 3. Virtualization

- `ListView` should contain a `for` element; elements are instantiated only when visible, which gives
  stable performance for a practically unlimited number of items. Each item must set `height`.
- `ensure-row-visible(row, behavior)` (1.19) and `Flickable.scroll-to()`/`ensure-visible()` exist.
- **Local gap:** `ui/WorkbenchView.slint:305` renders `for entry in timeline-entries` inside a
  `Flickable` (line 246), instantiating every entry. Replace it with `ListView`; keep `Flickable`
  only for free-form content.
- Variable-height rows (markdown, tool cards, error strips) need a spike before committing.

## 4. i18n and accessibility

- i18n uses the `gettext` feature with `@tr` → `dgettext` and `init_translations!`, or bundled `.po`
  at `path/<lang>/LC_MESSAGES/<domain>.po`. Local baseline uses bundled gettext in
  `crates/axion-app/build.rs` with 271 `@tr()` call sites and 11 locales.
- Accessibility is a default cargo feature; a full per-OS screen-reader audit is still required.

## 5. Testing and rendering

- `system-testing` feature + `SLINT_TEST_SERVER` enables driver-based UI tests.
- `Window::take_snapshot()` returns RGBA8 pixels, suitable for snapshot assertions.
- `renderer-skia-software` gives CPU-only Skia rendering; the local tests already use
  `MinimalSoftwareWindow` headless (`crates/axion-app/tests/home_view_shell.rs`).
- **Edition 1.19 changes `if`/`for` sizing semantics (#407) and state-default semantics (#8852).**
  `WorkbenchView.slint` has many `if` blocks; evaluate per screen before upgrading.
- No official Slint code-editor or terminal widget was found in std-widgets (unverified negative);
  assume a spike is needed.

## 6. Licensing (verified)

Slint 1.19.1: `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`.
The royalty-free option requires attribution (`AboutSlint` in About/splash or a badge on a public
download page), forbids embedded systems and standalone distribution, forbids exposing Slint APIs,
and imposes no source-code obligation. AXION uses Apache-2.0 + royalty-free (ADR-0001, ratified at G0). Full analysis: [ADR-0001](../../decisions/ADR-0001-license.md).

## 7. Recommendation

- **Adopt** ListView virtualization for the transcript, with a variable-height spike.
- **Adopt** `invoke_from_event_loop` + `spawn_local` as the only cross-thread UI path; batch model
  updates at <= 60 Hz.
- **Adopt-with-work** snapshot testing via `take_snapshot()` for all nine themes and the headless
  `MinimalSoftwareWindow` harness.
- **Adopt-with-work** gettext catalogs; keep English and Indonesian first, and audit the existing 11
  locales (open decision #12).
- **Reject** the eager `for`-in-`Flickable` transcript.
- **Defer** editor/terminal widget choice to a spike; do not assume a built-in.

## 8. Risks and open questions

- 10k-message virtualization with variable heights is unmeasured; S-01 must cover scroll smoothness,
  memory, and `ensure-row-visible` accuracy.
- Edition 1.19 layout changes may alter existing screens; upgrade screen by screen.
- Accessibility behavior per OS is unverified.
- No measured binary size or startup numbers yet; background font loading and software rendering are
  qualitative options only.
- `slint::testing` module details were not confirmed in this pass.

## 9. References

- Slint 1.19 release: https://slint.dev/blog/slint-1.19-released
- ListView: https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/listview/
- `invoke_from_event_loop`: https://docs.slint.dev/latest/docs/rust/slint/fn.invoke_from_event_loop
- `spawn_local`: https://docs.slint.dev/latest/docs/rust/slint/fn.spawn_local
- `ModelRc`: https://docs.slint.dev/latest/docs/rust/slint/struct.ModelRc
- Cargo features: https://docs.slint.dev/latest/docs/rust/slint/docs/cargo_features/index.html
- Translations: https://docs.slint.dev/latest/docs/slint/guide/development/translations/
- Licensing: https://slint.dev/pricing and https://slint.dev/terms-and-conditions.html
- Local: `ui/`, `crates/axion-app/{build.rs,src/appearance.rs,tests/*}`.

## 10. Acceptance bar

Complete for API constraints and S-01 virtualization measurement (2026-12-01, M0-06).

## 11. S-01 Spike Result (2026-12-01, M0-06)

- Migrated `ui/WorkbenchView.slint` from eager `for`-in-`Flickable` to Slint `ListView` (`content-y` / `content-height`).
- Release-mode 10,000-row variable-height spike (`spikes/s01-transcript-virtualization`, software renderer): **8 initial mounted delegates**, **1.63 ms** first paint, **0.85 ms avg (1170.1 fps, p99 0.95 ms, max 1.05 ms, 0 dropped frames)** across 240 scroll frames, **0-row jump error** using Slint 1.19 `ListView::ensure-row-visible(row, ScrollBehavior.instant)`, **0.80 ms/tick** at 60 Hz batched appends, and **16.47 MB** peak RSS (+7.14 MB delta).
- Production `AppWindow` debug test (`tst_009_01_virtualized_10k_transcript_scroll_and_memory`): 10,000 heterogeneous `TimelineEntryModel` rows bound+painted in 126 ms, +62.4 MB RSS delta (86.1 MB total < 250 MB budget).
- Finding: direct `content-y` pixel jumps drift on unmeasured variable-height rows due to Slint's dynamic height estimate; always use `ensure-row-visible` for index-based jumps. Full log: [S-01](../../plan/spikes/S-01.md).
