//! Milestone M9 Scientific Writing Acceptance Tests (`Feature 017`, `ADR-0015`).
//!
//! Covers:
//! - `TST-017-02` (`AC-017-02`): Missing TeX falls back to Typst with conversion helper,
//!   preserving original `.tex` side-by-side and documenting every lost construct.
//! - `TST-017-03` (`AC-017-03`): 50-citation paper resolves all 50 citations and matches CSL
//!   across IEEE, APA, and custom `.csl` XML styles (plus incremental cache & actionable linting).

#![allow(clippy::expect_used)]

use axion_runtime_office::documents::{MemoryBudgetGuard, extract_pdf_report, hash_file_blake3};
use axion_runtime_office::scientific::{
    BiblatexCslResolver, CitationResolver, CslStyle, FigureSpec, IncrementalCompileCache,
    LatexCompileOutcome, LatexCompiler, LatexDistributionMode, LatexProject, LatexToTypstConverter,
    LintSeverity, ManagedLatexCompiler, NativeTypstPaperCompiler, PaperTemplate, ScientificProject,
    TypstCompiler, lint_scientific_source, render_typst_submission_template,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn tst_017_02_missing_tex_falls_back_to_typst_preserving_source_and_documenting_loss() {
    let dir = tempdir().expect("tempdir");
    let tex_path = dir.path().join("manuscript.tex");
    let latex_src = r#"\documentclass[conference]{IEEEtran}
\usepackage{amsmath}
\usetikzlibrary{arrows.meta,positioning}
\newcommand{\myvec}[1]{\mathbf{#1}}
\begin{document}
\title{Offline-First Scientific Workbenches in Rust}
\author{Nadia Rahman and Felix Pratama}
\maketitle
\begin{abstract}
We present \textbf{AXION}, an offline scientific workbench \cite{vaswani2017,lewis2020}.
\end{abstract}
\section{Architecture}
The compiler runs \emph{without} network access after setup and verifies \cite{vaswani2017}.
\begin{tikzpicture}
\draw[->] (0,0) -- (2,0);
\end{tikzpicture}
\bibliographystyle{IEEE}
\bibliography{refs}
\end{document}
"#;
    fs::write(&tex_path, latex_src).expect("write .tex");
    let tex_hash_before = hash_file_blake3(&tex_path).expect("hash tex");

    let bib_src = r#"
@inproceedings{vaswani2017,
  author = {Ashish Vaswani and Noam Shazeer and Niki Parmar},
  title = {Attention Is All You Need},
  booktitle = {NeurIPS},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762}
}
@inproceedings{lewis2020,
  author = {Patrick Lewis and Ethan Perez},
  title = {Retrieval-Augmented Generation for Knowledge-Intensive NLP Tasks},
  booktitle = {NeurIPS},
  year = {2020},
  doi = {10.48550/arXiv.2005.11401}
}
"#;

    // 1. Verify managed offline Tectonic & System TeX argv builders disable downloads & shell-escape.
    let tectonic_mode = ManagedLatexCompiler {
        mode: LatexDistributionMode::OfflineTectonicBundle {
            tectonic_binary: PathBuf::from("/opt/tectonic/tectonic"),
            bundle_path: PathBuf::from("/opt/tectonic/bundle-2026.tar"),
        },
    };
    let tec_argv = tectonic_mode
        .build_safe_tex_argv(&tex_path, dir.path())
        .expect("tectonic argv");
    assert!(tec_argv.iter().any(|a| a == "--only-cached"));
    assert!(tec_argv.iter().any(|a| a == "--bundle"));

    let sys_tex = ManagedLatexCompiler {
        mode: LatexDistributionMode::SystemTex {
            binary_path: PathBuf::from("/usr/bin/pdflatex"),
        },
    };
    let sys_argv = sys_tex
        .build_safe_tex_argv(&tex_path, dir.path())
        .expect("pdflatex argv");
    assert!(sys_argv.iter().any(|a| a == "-no-shell-escape"));

    // 2. When TeX is missing/blocked, fallback to Typst with conversion helper & documented loss.
    let missing_tex = ManagedLatexCompiler {
        mode: LatexDistributionMode::Unavailable {
            reason: "TeX distribution install blocked by offline policy".into(),
        },
    };
    let mut cache = IncrementalCompileCache::default();
    let outcome = missing_tex
        .compile_or_fallback(
            &LatexProject {
                project_name: "offline_workbench".into(),
                tex_path: tex_path.clone(),
                bibtex_source: bib_src.into(),
                csl_style: CslStyle::Ieee,
                figures: vec![FigureSpec {
                    label: "fig-latency".into(),
                    caption: "Incremental Compile Latency (ms)".into(),
                    x_axis_label: "Stage".into(),
                    y_axis_label: "ms".into(),
                    series: vec![("Cold".into(), 42.0), ("Warm".into(), 3.0)],
                }],
                output_dir: dir.path().join("out"),
            },
            &NativeTypstPaperCompiler,
            &LatexToTypstConverter,
            &mut cache,
        )
        .expect("Typst fallback must succeed");

    match outcome {
        LatexCompileOutcome::CompiledViaTypstFallback {
            unavailable_reason,
            original_tex_path,
            original_tex_blake3,
            converted_typst_path,
            conversion,
            typst_result,
        } => {
            assert!(unavailable_reason.contains("blocked"));
            assert_eq!(original_tex_path, tex_path);
            assert_eq!(original_tex_blake3, tex_hash_before);
            assert_eq!(
                hash_file_blake3(&tex_path).expect("after hash"),
                tex_hash_before
            );
            assert!(converted_typst_path.exists());
            assert!(conversion.has_conversion_loss);
            assert_eq!(conversion.loss_items.len(), 3);
            assert!(
                conversion
                    .loss_items
                    .iter()
                    .any(|i| i.construct.contains("tikzpicture"))
            );
            assert!(
                conversion
                    .loss_items
                    .iter()
                    .any(|i| i.construct.contains("usetikzlibrary"))
            );
            assert!(
                conversion
                    .loss_items
                    .iter()
                    .any(|i| i.construct.contains("newcommand"))
            );

            assert!(typst_result.offline_verified);
            assert!(typst_result.pdf_path.exists());
            assert!(typst_result.preview_png_path.exists());
            assert_eq!(typst_result.bibliography.entries.len(), 2);

            let pdf_check =
                extract_pdf_report(&typst_result.pdf_path, MemoryBudgetGuard::default())
                    .expect("compiled fallback PDF readable via lopdf");
            assert!(
                pdf_check
                    .extracted_text
                    .contains("Offline-First Scientific Workbenches")
            );
            assert!(
                pdf_check
                    .extracted_text
                    .to_ascii_lowercase()
                    .contains("attention is all you need")
            );
        }
        other => panic!("expected CompiledViaTypstFallback, got {other:?}"),
    }

    // 3. Verify `\write18` shell-escape is unconditionally flagged as a critical security error.
    let evil_diags = lint_scientific_source(
        "\\immediate\\write18{rm -rf /tmp/demo}\n@vaswani2017",
        bib_src,
        &BTreeSet::new(),
    );
    assert!(
        evil_diags
            .iter()
            .any(|d| d.code == "SCI-SEC-001" && d.severity == LintSeverity::Error)
    );
}

#[test]
fn tst_017_03_fifty_citation_paper_resolves_all_and_matches_csl() {
    let dir = tempdir().expect("tempdir");

    // Generate a realistic 50-entry BibTeX bibliography (`ref01`..`ref50`).
    let mut bib_source = String::new();
    let mut cite_tokens = Vec::with_capacity(50);
    let surnames = [
        "Zimmerman",
        "Yoshida",
        "Xiong",
        "Williams",
        "Vargas",
        "Ueda",
        "Tanaka",
        "Sato",
        "Rahman",
        "Patel",
    ];
    for i in 1..=50usize {
        let key = format!("ref{i:02}");
        cite_tokens.push(format!("@{key}"));
        let surname = surnames[(i - 1) % surnames.len()];
        let year = 2018 + (i % 9);
        let authors = match i % 3 {
            0 => format!("Ada {surname} and Grace Hopper and Alan Turing"),
            1 => format!("Ada {surname} and Grace Hopper"),
            _ => format!("Ada {surname}"),
        };
        bib_source.push_str(&format!(
            "@article{{{key},\n  author = {{{authors}}},\n  title = {{Reproducible Systems Study Number {i:02}}},\n  journal = {{Journal of Verified Computing}},\n  year = {{{year}}},\n  doi = {{10.1000/axion.2026.{i:02}}}\n}}\n\n"
        ));
    }

    let body = format!(
        "This comprehensive survey synthesizes 50 peer-reviewed works: {}.",
        cite_tokens.join(", ")
    );
    let typst_src = render_typst_submission_template(
        PaperTemplate::IeeeConference,
        "A 50-Citation Systematic Review of Local-First AI Workbenches",
        &["Nadia Rahman".into(), "Felix Pratama".into()],
        "We analyze 50 foundational papers offline with reproducible CSL bibliography formatting.",
        &[("Literature Review".into(), body)],
        None,
        "references.bib",
    );

    // 1. Compile with IEEE numeric CSL style (`[1]`..`[50]` in citation order).
    let mut cache = IncrementalCompileCache::default();
    let proj_ieee = ScientificProject {
        project_name: "fifty_cite_ieee".into(),
        template: PaperTemplate::IeeeConference,
        typst_source: typst_src.clone(),
        bibtex_source: bib_source.clone(),
        csl_style: CslStyle::Ieee,
        figures: vec![],
        output_dir: dir.path().join("ieee"),
        available_fonts: BTreeSet::new(),
    };
    let ieee_res = NativeTypstPaperCompiler
        .compile(&proj_ieee, &mut cache)
        .expect("compile 50-citation IEEE paper");
    assert!(!ieee_res.incremental_cache_hit);
    assert!(ieee_res.offline_verified);
    assert_eq!(ieee_res.bibliography.total_defined_in_bib, 50);
    assert_eq!(ieee_res.bibliography.entries.len(), 50);
    assert_eq!(ieee_res.bibliography.inline_labels.len(), 50);
    assert!(ieee_res.bibliography.unused_bib_keys.is_empty());
    assert_eq!(
        ieee_res
            .bibliography
            .inline_labels
            .get("ref01")
            .map(String::as_str),
        Some("[1]")
    );
    assert_eq!(
        ieee_res
            .bibliography
            .inline_labels
            .get("ref50")
            .map(String::as_str),
        Some("[50]")
    );
    assert!(
        ieee_res.bibliography.entries[2]
            .bibliography_line
            .contains("et al.")
    );
    assert!(
        ieee_res.bibliography.entries[49]
            .bibliography_line
            .contains("doi:10.1000/axion.2026.50")
    );

    // Verify compiled PDF round-trips via `lopdf` and includes entry #1 and entry #50 across multiple pages.
    let pdf_rep = extract_pdf_report(&ieee_res.pdf_path, MemoryBudgetGuard::default())
        .expect("read compiled 50-cite PDF");
    assert!(pdf_rep.page_count >= 2);
    assert!(pdf_rep.extracted_text.contains("[1]"));
    assert!(pdf_rep.extracted_text.contains("[50]"));
    assert!(pdf_rep.extracted_text.contains("10.1000/axion.2026.50"));

    // Verify incremental compile cache hits immediately on unchanged recompile (`NFR-017-01`).
    let ieee_cached = NativeTypstPaperCompiler
        .compile(&proj_ieee, &mut cache)
        .expect("cached recompile");
    assert!(ieee_cached.incremental_cache_hit);
    assert_eq!(ieee_cached.pdf_blake3, ieee_res.pdf_blake3);

    // 2. Verify APA CSL style sorts alphabetically by surname and formats author-year + `https://doi.org/`.
    let cited_keys: Vec<String> = (1..=50).map(|i| format!("ref{i:02}")).collect();
    let apa_bib = BiblatexCslResolver
        .resolve_bibliography(&bib_source, &cited_keys, &CslStyle::Apa)
        .expect("resolve APA 50 citations");
    assert_eq!(apa_bib.entries.len(), 50);
    // Alphabetical: Patel comes before Zimmerman!
    assert!(apa_bib.entries[0].authors_display.starts_with("Patel"));
    assert!(
        apa_bib
            .entries
            .last()
            .expect("last")
            .authors_display
            .starts_with("Zimmerman")
    );
    assert!(
        apa_bib.entries[0]
            .bibliography_line
            .contains("https://doi.org/")
    );
    assert!(
        apa_bib
            .inline_labels
            .get("ref03")
            .expect("ref03")
            .contains("et al.,")
    );

    // 3. Verify custom `.csl` XML parsing via patched `quick-xml 0.42`.
    let custom_csl = CslStyle::CustomCslXml {
        name: "axion-custom-numeric".into(),
        xml: r#"<?xml version="1.0" encoding="utf-8"?>
<style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0">
  <info>
    <title>AXION Custom Numeric</title>
    <category citation-format="numeric"/>
  </info>
</style>"#
            .into(),
    };
    let custom_bib = BiblatexCslResolver
        .resolve_bibliography(&bib_source, &cited_keys, &custom_csl)
        .expect("custom CSL XML");
    assert_eq!(custom_bib.entries.len(), 50);
    assert_eq!(
        custom_bib.inline_labels.get("ref01").map(String::as_str),
        Some("[1]")
    );

    // 4. Verify actionable citation typo linting (`NFR-017-02`).
    let typo_diags = lint_scientific_source(
        "#set text(font: \"MissingCustomSerif\")\nSee @ref0l for details.",
        &bib_source,
        &BTreeSet::new(),
    );
    assert!(
        typo_diags
            .iter()
            .any(|d| d.code == "SCI-CITE-001" && d.suggested_fix.contains("ref01"))
    );
    assert!(typo_diags.iter().any(|d| d.code == "SCI-FONT-001"));
}
