# ADR-0001 — Project License and Slint License Option

Status: **Accepted (provisional)** — owner approval 2026-12-01, ratified at G0
Date: 2026-12-01 · Deciders: product owner · Consulted: engineering, legal (recommended)

## Context and decision drivers

- The seed requires deciding the project license and verifying every dependency's license,
  **including Slint's licensing options**, before the first release (seed §1.4.4, §5.5).
- `Cargo.toml` currently declares `license = "Apache-2.0"` for the workspace (provisional,
  assumption A-002).
- `cargo metadata` for the resolved toolchain reports:
  `slint 1.19.1 :: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`.
- Key non-UI dependencies are permissive: `redb` MIT/Apache-2.0, `keyring` MIT/Apache-2.0,
  `tokio` MIT, `tracing` MIT, `tree-sitter` MIT, `image` MIT/Apache-2.0, `blake3`
  CC0-1.0/Apache-2.0, `ignore` Unlicense/MIT. **Slint is the only non-permissive license in the
  direct dependency set.** (Verified from `cargo metadata`, 2026-12-01.)
- Drivers: open-source distribution, no per-seat cost, preservation of the declared license,
  ability to ship signed desktop/mobile/web builds, and a clean `cargo-deny` story.

## Evidence (primary sources, accessed 2026-12-01)

- Slint pricing page: options are Royalty-Free, Enterprise, Small Enterprise, Startup & Individual,
  and GPLv3. Royalty-free is described as "Build proprietary applications excluding Embedded
  Systems." The comparison table lists "Attribution to Slint is optional" and "No obligation to
  provide source code upon distribution" for paid plans; the royalty-free license text governs its
  own attribution condition (below).
- Slint Royalty-free Desktop, Mobile, and Web Applications License **2.0**:
  - Grant: "world-wide, **royalty-free**, non-exclusive license to use, reproduce, make available,
    modify, display, perform, distribute the Software as part of a Desktop, Mobile, or Web
    Application."
  - Condition (attribution): either (a) display the `AboutSlint` widget in an About screen/dialog
    reachable from the top-level menu, or in the splash screen when no About exists; **or**
    (b) display the Slint attribution badge on a public download page.
  - Limitations: no standalone distribution; **no Embedded Systems**; no distributing an
    application that exposes Slint's APIs; keep license notices. **No source-code distribution
    obligation is imposed on the application.**
- Slint Software License **3.0**: paid per-seat plans; no attribution requirement; no source
  obligation; audit rights; versions limited to the paid plan.
- GPL **3.0** option: copyleft; a distributed combined work must be GPLv3; no attribution or
  payment.

## Options considered

| Option | Project license | Slint license | Pros | Cons |
| --- | --- | --- | --- | --- |
| A | GPL-3.0-only | GPL-3.0 | No attribution, no payment, fully copyleft | Forces GPLv3 on every distributed derivative; conflicts with the current Apache-2.0 declaration and with permissive downstream reuse |
| B (recommended default) | Apache-2.0 (optionally dual with MIT) | Royalty-free 2.0 | Keeps the declared permissive license; no fee or revenue cap; only attribution; no source obligation | Attribution must ship (AboutSlint or badge); `LicenseRef-Slint-*` is not OSI-approved, so `cargo-deny` and notices need explicit handling; no embedded systems |
| C | Apache-2.0 | Software License 3.0 (paid) | No attribution | Recurring per-seat cost; audit rights; contradicts a zero-cost open-source posture |
| D | Apache-2.0 OR GPL-3.0 dual | Royalty-free 2.0 for the Apache path, GPL for the GPL path | Serves both permissive and copyleft downstream users | More legal bookkeeping: each distribution path must satisfy its license; attribution still needed for the Apache path |

## Decision

**Option B accepted provisionally by the product owner on 2026-12-01** (owner directive: continue
with the recommended default; ratify in writing at G0). The project stays Apache-2.0 and uses Slint
under the **Royalty-free 2.0** license, satisfying attribution with the `AboutSlint` widget in the
existing splash/about flow (the UI already has `SplashWindow` and Settings).

Rationale: B preserves the already-declared license, costs nothing, imposes no revenue or
company-size limit, and imposes no source disclosure on AXION. The only obligations are
attribution, no embedded use, no Slint-API exposure, and keeping notices — all compatible with
this product. If the owner later requires GPL-compatible downstream distribution, switch to
Option D; choose C only if attribution is unacceptable.

## Implementation obligations if Option B is accepted

1. Render `AboutSlint` in the splash screen (or an About dialog reachable from the top-level menu).
2. Ship the Slint Royalty-free 2.0 license text in `THIRD_PARTY_NOTICES.md` and the app's notices.
3. Configure `cargo-deny` to allow `LicenseRef-Slint-Royalty-free-2.0` with a written rationale,
   and include it in the SBOM.
4. Verify AXION never exposes Slint APIs and is not an Embedded System image.
5. Record the chosen option and the attribution location in the constitution's license addendum.

## Fallback if the decision fails

- If SixtyFPS rejects this use or attribution cannot ship, fall back to Option C (paid Software
  License) at the chosen plan tier, or revisit the UI toolkit in a new ADR. A toolkit swap is a
  multi-milestone cost and is not assumed.

## Consequences

- Positive: permissive project license preserved; no licensing fee; clear attribution.
- Negative: a non-OSI custom license reference enters the supply chain; legal review is advisable.
- Follow-ups: update `Cargo.toml`/`LICENSE` only after G0 approval; add the attribution and notices
  in M0; add a license CI check.

## References

- Slint pricing page, https://slint.dev/pricing (accessed 2026-12-01).
- Slint Terms and Conditions, Royalty-free License 2.0 and Software License 3.0,
  https://slint.dev/terms-and-conditions.html (accessed 2026-12-01).
- `cargo metadata` license expression for `slint 1.19.1` (local, 2026-12-01).
- Not legal advice; the owner should obtain counsel before release.
