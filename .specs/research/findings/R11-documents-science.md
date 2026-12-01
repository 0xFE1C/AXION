# R11 - Documents and Science

Status: **Partial** - library choices are defensible; fidelity is unproven and no credible PPTX
writer exists.
Access date for all sources: 2026-12-01.

## 1. Findings

- `rust_xlsxwriter` 0.105.0 explicitly **cannot modify an existing file**; it writes new workbooks and
  has a `chart` module.
- `calamine` 0.39.0 is a pure-Rust reader (including VBA) that returns cached values; it does **not**
  evaluate formulas.
- No single Rust crate covers edit-in-place XLSX. Recalculation needs an external engine:
  LibreOffice headless (MPL-2.0) or IronCalc 0.9.1 (Apache-2.0 per repository; crates.io license
  field blank - **verify**).
- `docx-rs` 0.4.22 provides read and write. `lopdf` 0.47.0 is structural PDF manipulation only.
  `pdfium-render` 0.9.6 binds PDFium (BSD-3-Clause) and exposes form fields, the only credible fill
  path, at the cost of shipping a native `pdfium` binary per OS/arch.
- **PPTX has no credible Rust writer.** Candidates are single-maintainer crates (`ppt-rs` 0.2.38
  Apache-2.0, `powerpoint-ooxml` 1.0.0 MIT, `pptxboss-write` 2.4.0 MIT/Apache). Treat PPTX as
  template-clone plus a render/fidelity gate, not as a from-scratch writer.
- Typst 0.15.1 accepts BibLaTeX `.bib` and custom CSL styles. Tectonic 0.17.0 (MIT) is embeddable
  but automatically downloads support files at build time - a runtime-network and reproducibility
  hazard for AXION.
- LibreOffice is MPL-2.0; Pandoc is GPL-2.0-or-later. Pandoc may be used only as an external CLI,
  never linked into the app.

## 2. Version and license table

| Component | Version | License | Note |
| --- | --- | --- | --- |
| rust_xlsxwriter | 0.105.0 | MIT OR Apache-2.0 | new workbooks only |
| calamine | 0.39.0 | MIT | read only, cached values |
| docx-rs | 0.4.22 | MIT | read + write |
| lopdf | 0.47.0 | MIT | structural |
| pdfium-render / PDFium | 0.9.6 / native | MIT OR Apache-2.0 / BSD-3-Clause | ship binary |
| typst | 0.15.1 | Apache-2.0 | |
| typst-pdf | latest | **verify** | crates.io field empty |
| tectonic | 0.17.0 | MIT | downloads support files |
| hayagriva / citationberg | 0.10.1 / 0.7.0 | MIT OR Apache-2.0 | CSL |
| ocrs / rten | 0.14.0 / 0.28.0 | MIT OR Apache-2.0 | OCR accuracy verify |
| IronCalc | 0.9.1 | Apache-2.0 (verify) | recalc fallback |
| LibreOffice | 26.8.3 | MPL-2.0 | external process |
| Pandoc | 3.14 | GPL-2.0-or-later | CLI only |

## 3. Recommendation

- **Adopt:** calamine + rust_xlsxwriter for new workbooks, docx-rs, pdfium-render, typst with
  hayagriva/citationberg, LibreOffice as an isolated renderer/recalculator, and tree-sitter/LSP for
  science tooling.
- **Adopt-with-work:** pdfium native-library packaging matrix; IronCalc as an in-process recalc
  fallback after license confirmation; OCR behind a spike; PPTX via template clone plus render gate.
- **Reject:** Pandoc as a linked dependency (GPL); MuPDF (AGPL); any claim that XLSX edit-in-place is
  solved natively.

## 4. Risks and open questions

- XLSX/DOCX/PPTX round-trip fidelity is unproven; fixtures are required before M9.
- PPTX writer maturity is a release risk; the template path is the fallback.
- `pdfium` must be shipped per OS/arch; verify redistribution and update policy.
- Tectonic network downloads conflict with offline-first; prefer a pinned bundle or Typst-only path.
- `typst-pdf` license and OCR accuracy are unverified.

## 5. References

- rust_xlsxwriter: https://docs.rs/rust_xlsxwriter/latest/rust_xlsxwriter/
- calamine: https://docs.rs/calamine/latest/calamine/
- docx-rs: https://docs.rs/docx-rs/latest/docx_rs/
- lopdf: https://docs.rs/lopdf/latest/lopdf/
- pdfium-render: https://docs.rs/pdfium-render/latest/pdfium_render/ and
  https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE
- Typst bibliography: https://typst.app/docs/reference/model/bibliography/
- Tectonic: https://tectonic-typesetting.github.io/en-US/
- LibreOffice license: https://www.libreoffice.org/about-us/licenses/
- Pandoc: https://pandoc.org/MANUAL.html and https://raw.githubusercontent.com/jgm/pandoc/main/COPYRIGHT
- IronCalc: https://github.com/ironcalc/IronCalc
- Prior input: `docs/research/04-workflows-tools.md` (2026-11-30).

## 6. Acceptance bar

Requires format fixtures, round-trip tests, and a packaging plan for pdfium; M9 work. No fidelity
claim is made.
