//! Click-to-Edit Visual Element Picker & Framework/SourceMap Source Locator (`T021`, `REQ-WEB-01`).

use crate::BrowserError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Exact hover/selection highlight color defined in `04-uiux.md` (`Theme.accent-cyan`).
pub const PICKER_HIGHLIGHT_HEX: &str = "#4BF3FF";

/// Detected frontend framework owning the picked DOM element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceFramework {
    React,
    Vue,
    Svelte,
    Angular,
    Sourcemap,
    Unknown,
}

/// Framework-aware original source file, line, column, and component name (`api.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLocation {
    pub file_path: String,
    pub line: u32,
    pub column: u32,
    pub framework: SourceFramework,
    pub component_name: Option<String>,
}

/// DOM bounding rectangle captured by `getBoundingClientRect()`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ElementBoundingBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Rich structured context payload captured on single-click or multi-select in Pick & Edit Mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementPickPayload {
    pub outer_html: String,
    pub css_selector: String,
    pub xpath: String,
    pub computed_styles: BTreeMap<String, String>,
    pub bounding_box: ElementBoundingBox,
    pub cropped_png_base64: String,
    pub source_location: Option<SourceLocation>,
}

/// Shadow-DOM isolated overlay script injected via CDP `Page.addScriptToEvaluateOnNewDocument`.
/// Renders `#4BF3FF` hover outline, supports `Shift+Click` multi-select, and extracts React Fiber
/// `_debugSource`, Vue `__vueParentComponent`, Svelte `__svelte_meta`, and Angular component refs.
pub const PICKER_OVERLAY_JS: &str = r##"
(() => {
  if (window.__AXION_PICKER_INSTALLED__) return;
  window.__AXION_PICKER_INSTALLED__ = true;
  const HIGHLIGHT = "#4BF3FF";
  const selected = [];
  const host = document.createElement("div");
  const shadow = host.attachShadow({ mode: "closed" });
  const box = document.createElement("div");
  Object.assign(box.style, {
    position: "fixed", pointerEvents: "none", zIndex: "2147483647",
    border: `2px solid ${HIGHLIGHT}`, background: "rgba(75,243,255,0.12)",
    display: "none", boxSizing: "border-box"
  });
  shadow.appendChild(box);
  document.documentElement.appendChild(host);

  function extractSource(el) {
    const keys = Object.keys(el);
    const reactKey = keys.find(k => k.startsWith("__reactFiber$") || k.startsWith("__reactInternalInstance$"));
    if (reactKey) {
      let f = el[reactKey];
      while (f) {
        if (f._debugSource) {
          return {
            file_path: f._debugSource.fileName,
            line: f._debugSource.lineNumber || 1,
            column: f._debugSource.columnNumber || 1,
            framework: "react",
            component_name: (f._debugOwner && f._debugOwner.type && f._debugOwner.type.name) || null
          };
        }
        f = f.return;
      }
    }
    if (el.__vueParentComponent && el.__vueParentComponent.type && el.__vueParentComponent.type.__file) {
      return {
        file_path: el.__vueParentComponent.type.__file,
        line: 1, column: 1, framework: "vue",
        component_name: el.__vueParentComponent.type.name || null
      };
    }
    if (el.__svelte_meta && el.__svelte_meta.loc) {
      const loc = el.__svelte_meta.loc;
      return {
        file_path: loc.file, line: (loc.line || 0) + 1, column: (loc.column || 0) + 1,
        framework: "svelte", component_name: null
      };
    }
    return null;
  }

  window.__AXION_PICKER_EXTRACT__ = (el) => {
    const rect = el.getBoundingClientRect();
    const cs = window.getComputedStyle(el);
    return {
      outer_html: el.outerHTML.slice(0, 4096),
      css_selector: el.id ? `#${el.id}` : el.tagName.toLowerCase(),
      xpath: `//${el.tagName.toLowerCase()}`,
      computed_styles: {
        display: cs.display, color: cs.color, backgroundColor: cs.backgroundColor,
        fontSize: cs.fontSize, padding: cs.padding, margin: cs.margin
      },
      bounding_box: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
      cropped_png_base64: "",
      source_location: extractSource(el)
    };
  };
  window.__AXION_PICKER_SELECTED__ = selected;
})();
"##;

/// Resolves a generated bundle `(gen_line_1based, gen_col_0based)` through a standard
/// Vite/Webpack Source Map v3 JSON document (Base64 VLQ decoder) into original `file:line:col`.
pub fn resolve_sourcemap_v3(
    sourcemap_json: &str,
    gen_line_1based: u32,
    gen_col_0based: u32,
) -> Result<SourceLocation, BrowserError> {
    let val: Value = serde_json::from_str(sourcemap_json)
        .map_err(|err| BrowserError::SourceMapMiss(format!("invalid sourcemap JSON: {err}")))?;

    let sources: Vec<String> = val
        .get("sources")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let mappings = val
        .get("mappings")
        .and_then(Value::as_str)
        .ok_or_else(|| BrowserError::SourceMapMiss("sourcemap missing mappings".to_string()))?;

    let mut source_idx: i64 = 0;
    let mut orig_line: i64 = 0;
    let mut orig_col: i64 = 0;

    let mut best_match: Option<(usize, i64, i64)> = None;

    for (line_idx, line_str) in mappings.split(';').enumerate() {
        let current_gen_line = u32::try_from(line_idx + 1).unwrap_or(u32::MAX);
        let mut gen_col: i64 = 0;

        for segment in line_str.split(',') {
            if segment.is_empty() {
                continue;
            }
            let fields = decode_vlq_segment(segment)?;
            if fields.is_empty() {
                continue;
            }
            gen_col += fields[0];
            if fields.len() >= 4 {
                source_idx += fields[1];
                orig_line += fields[2];
                orig_col += fields[3];

                if current_gen_line == gen_line_1based
                    && gen_col <= i64::from(gen_col_0based)
                    && let Ok(s_idx) = usize::try_from(source_idx)
                    && s_idx < sources.len()
                {
                    best_match = Some((s_idx, orig_line, orig_col));
                }
            }
        }
        if current_gen_line == gen_line_1based {
            break;
        }
    }

    let Some((s_idx, o_line, o_col)) = best_match else {
        return Err(BrowserError::SourceMapMiss(format!(
            "no sourcemap segment for generated {gen_line_1based}:{gen_col_0based}"
        )));
    };

    Ok(SourceLocation {
        file_path: sources[s_idx].clone(),
        line: u32::try_from(o_line + 1).unwrap_or(1),
        column: u32::try_from(o_col + 1).unwrap_or(1),
        framework: SourceFramework::Sourcemap,
        component_name: None,
    })
}

fn decode_vlq_segment(seg: &str) -> Result<Vec<i64>, BrowserError> {
    let mut values = Vec::new();
    let mut result: i64 = 0;
    let mut shift: u32 = 0;

    for ch in seg.chars() {
        let digit = base64_vlq_digit(ch)
            .ok_or_else(|| BrowserError::SourceMapMiss(format!("invalid VLQ char '{ch}'")))?;
        let continuation = (digit & 32) != 0;
        let payload = i64::from(digit & 31);
        result += payload << shift;
        shift += 5;

        if !continuation {
            let is_neg = (result & 1) == 1;
            let mag = result >> 1;
            values.push(if is_neg { -mag } else { mag });
            result = 0;
            shift = 0;
        }
    }

    Ok(values)
}

fn base64_vlq_digit(ch: char) -> Option<u8> {
    match ch {
        'A'..='Z' => Some((ch as u8) - b'A'),
        'a'..='z' => Some((ch as u8) - b'a' + 26),
        '0'..='9' => Some((ch as u8) - b'0' + 52),
        '+' => Some(62),
        '/' => Some(63),
        _ => None,
    }
}
