# Third-Party Software Notices and Licenses

AXION is licensed under the **Apache License, Version 2.0** (`Cargo.toml`, ADR-0001 Option B).
This file documents third-party software components redistributed or statically linked in AXION,
including the verbatim **Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0**
required under ADR-0001 Option B.

## 1. Slint UI Toolkit Attribution (ADR-0001 Option B)

- **Component:** `slint` / `slint-build` (`1.19.1`, https://slint.dev/)
- **Selected license:** `LicenseRef-Slint-Royalty-free-2.0` (permitted in `deny.toml` with rationale)
- **Attribution widget:** The official `AboutSlint` widget (`std-widgets.slint`) is rendered on the
  application splash screen (`ui/SplashWindow.slint`), satisfying Section 2(a) of the Slint
  Royalty-free Desktop, Mobile, and Web Applications License 2.0.
- **Compliance guarantees:**
  - AXION is distributed solely as a Desktop Application (never as an Embedded System).
  - AXION does not expose Slint's APIs to end users or third-party extensions.
  - All Slint license notices are retained verbatim below and verified in CI via `cargo deny check`.

---

# Slint Royalty-free Desktop, Mobile, and Web Applications License

Version 2.0

## Preamble

Slint is a toolkit that can be used to build user interfaces for applications. Slint (hereafter referred to as **Software**) is made available under different licenses by SixtyFPS GmbH incorporated at Oranienburger Str. 44, 16540 Hohen Neuendorf, Germany (**SixtyFPS**). The **Slint Royalty-free Desktop, Mobile, and Web Applications License** is suitable for those who develop desktop, mobile, or web applications and do not want to use open source components under copyleft licenses.

## 1. Grant of Rights

SixtyFPS hereby grants You a world-wide, royalty-free, non-exclusive license to use, reproduce, make available, modify, display, perform, distribute the Software as part of a Desktop, Mobile, or Web Application.

A **Desktop Application** is a computer program that is designed to run on a general-purpose computer (PC or notebook), typically installed and executed locally on the computer's operating system.

A **Mobile Application** is a computer program that is designed to run on a general-purpose mobile computer (mobile phone or tablet), typically installed and executed locally on the computer's operating system.

A **Web Application** is a computer program that is designed to run in the sandbox environment provided by a web browser.

Desktop Application, Mobile Application, and Web Application are hereafter referred to as **Application**.

## 2. License Conditions - Attribution

You may distribute the Software as part of an Application, modified or unmodified, provided that You do either of the following:

(a) Display the [`AboutSlint`](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/misc/aboutslint/) widget in an "About" screen or dialog that is accessible from the top level menu of the Application. In the absence of such a screen or dialog, display the widget in the "Splash Screen" of the Application.

(b) Display the [Slint attribution badge](https://github.com/slint-ui/slint/tree/master/logo/MadeWithSlint-logo-whitebg.png) on a public webpage, preferably where the binaries of your Application can be downloaded from, in such a way that it can be easily found by any visitor to that page.

## 3. Limitations

The License does not permit to distribute or make the Software publicly available alone and without integration into an Application. For this purpose you may use the Software under the GNU General Public License, version 3.

The License does not permit the use of the Software within Embedded Systems. An **Embedded System** is a computer system designed to perform a specific task within a larger mechanical or electrical system.

The License does not permit the distribution of Application that exposes the APIs, in part or in total, of the Software.

You may not remove or alter any license notices (including copyright notices, disclaimers of warranty, or limitations of liability) contained within the source code form of the Software.

## 4. Warranty and Liability

SixtyFPS is only liable for conflicting rights of third parties if SixtyFPS was aware of these rights without informing you. Unless required by applicable law or agreed to in writing, SixtyFPS provides the Software on an "as is" basis, without warranties or conditions of any kind, either express or implied, including, without limitation, any warranties or conditions of merchantability, or fitness for a particular purpose.

Unless required by law, SixtyFPS won't be liable for any direct, indirect, incidental, or consequential damages arising in any way out of the use of the Software.

---

## 2. Direct Workspace Dependencies

Verified from `cargo metadata --format-version 1` against `Cargo.lock` (2026-12-01):

| Crate | Version | SPDX License Expression | Upstream |
| --- | --- | --- | --- |
| `blake3` | `1.8.8` | `CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception` | https://github.com/BLAKE3-team/BLAKE3 |
| `dirs` | `7.0.0` | `MIT OR Apache-2.0` | https://codeberg.org/dirs/dirs-rs |
| `futures-util` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `ignore` | `0.4.35` | `Unlicense OR MIT` | https://github.com/BurntSushi/ripgrep/tree/master/crates/ignore |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | https://github.com/image-rs/image |
| `keyring` | `3.6.3` | `MIT OR Apache-2.0` | https://github.com/hwchen/keyring-rs.git |
| `postcard` | `1.2.0` | `MIT OR Apache-2.0` | https://github.com/jamesmunns/postcard |
| `redb` | `2.6.4` | `MIT OR Apache-2.0` | https://github.com/cberner/redb |
| `reqwest` | `0.12.28` | `MIT OR Apache-2.0` | https://github.com/seanmonstar/reqwest |
| `serde` | `1.0.229` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_json` | `1.0.154` | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| `slint` | `1.19.1` | `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` | https://github.com/slint-ui/slint |
| `slint-build` | `1.19.1` | `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` | https://github.com/slint-ui/slint |
| `thiserror` | `1.0.69` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror` | `2.0.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `tokio` | `1.54.1` | `MIT` | https://github.com/tokio-rs/tokio |
| `tracing` | `0.1.44` | `MIT` | https://github.com/tokio-rs/tracing |
| `tracing-subscriber` | `0.3.23` | `MIT` | https://github.com/tokio-rs/tracing |
| `tree-sitter` | `0.25.10` | `MIT` | https://github.com/tree-sitter/tree-sitter |
| `tree-sitter-go` | `0.25.0` | `MIT` | https://github.com/tree-sitter/tree-sitter-go |
| `tree-sitter-python` | `0.25.0` | `MIT` | https://github.com/tree-sitter/tree-sitter-python |
| `tree-sitter-rust` | `0.24.2` | `MIT` | https://github.com/tree-sitter/tree-sitter-rust |
| `tree-sitter-typescript` | `0.23.2` | `MIT` | https://github.com/tree-sitter/tree-sitter-typescript |
| `ulid` | `1.2.1` | `MIT` | https://github.com/dylanhart/ulid-rs |
| `biblatex` | `0.12.0` | `MIT OR Apache-2.0` | https://github.com/typst/biblatex |
| `calamine` | `0.39.0` | `MIT` | https://github.com/tafia/calamine |
| `lopdf` | `0.47.0` | `MIT` | https://github.com/J-F-Liu/lopdf |
| `quick-xml` | `0.42.0` | `MIT` | https://github.com/tafia/quick-xml |
| `rust_xlsxwriter` | `0.105.0` | `MIT OR Apache-2.0` | https://github.com/jmcnamara/rust_xlsxwriter |
| `zip` | `9.9.0` | `MIT` | https://github.com/zip-rs/zip2 |

### 2.1 Optional External CLI Boundary Tools (Never Statically Linked — ADR-0014 / ADR-0015 / NFR-016-04)

| Tool | Boundary | License | Accepted ADR | Note |
| --- | --- | --- | --- | --- |
| LibreOffice (`soffice --headless`) | External CLI subprocess | `MPL-2.0` | `ADR-0014` | Optional recalc/render engine; pure-Rust fallback ships offline |
| Pandoc | External CLI subprocess | `GPL-2.0-or-later` | `ADR-0014` / `ADR-0015` | Strictly CLI-only; NEVER linked or bundled |
| Tectonic / System TeX | External CLI subprocess | `MIT` / LPPL | `ADR-0015` | Offline pinned bundle only (`--only-cached`, `--no-shell-escape`) |
| Typst CLI | External CLI subprocess | `Apache-2.0` | `ADR-0015` | Optional CLI; pure-Rust native compiler ships offline |
| PDFium / Tesseract OCR | Optional external CLI | `BSD-3-Clause` / `Apache-2.0` | `ADR-0014` | Optional CLI; `lopdf` structural + text-layer fallback ships offline |

## 3. Transitive Dependency License Summary (654 Resolved External Packages)

All external crates in `Cargo.lock` are continuously checked in CI by `cargo deny check` (`deny.toml`).

| SPDX License Expression | Package Count |
| --- | ---: |
| `MIT OR Apache-2.0` | 291 |
| `MIT` | 154 |
| `Apache-2.0 OR MIT` | 55 |
| `Unicode-3.0` | 27 |
| `Apache-2.0` | 17 |
| `MIT/Apache-2.0` | 14 |
| `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` | 14 |
| `Zlib OR Apache-2.0 OR MIT` | 12 |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 9 |
| `MIT OR Apache-2.0 OR Zlib` | 8 |
| `Unlicense OR MIT` | 7 |
| `BSD-3-Clause` | 6 |
| `Apache-2.0/MIT` | 4 |
| `Zlib` | 3 |
| `ISC` | 3 |
| `BSL-1.0` | 2 |
| `Apache-2.0 OR ISC OR MIT` | 2 |
| `MIT OR Zlib OR Apache-2.0` | 2 |
| `BSD-3-Clause OR Apache-2.0` | 2 |
| `BSD-3-Clause OR MIT OR Apache-2.0` | 2 |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 2 |
| `Unlicense/MIT` | 2 |
| `BSD-2-Clause OR Apache-2.0 OR MIT` | 2 |
| `0BSD OR MIT OR Apache-2.0` | 1 |
| `BSD-2-Clause` | 1 |
| `CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception` | 1 |
| `MIT / Apache-2.0` | 1 |
| `CC0-1.0 OR MIT-0 OR Apache-2.0` | 1 |
| `Apache-2.0 AND MIT` | 1 |
| `Apache-2.0 / MIT` | 1 |
| `CC0-1.0 OR Apache-2.0` | 1 |
| `Unlicense` | 1 |
| `MPL-2.0` | 1 |
| `Apache-2.0 AND ISC` | 1 |
| `Apache-2.0 OR BSL-1.0` | 1 |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 1 |
| `CDLA-Permissive-2.0` | 1 |
