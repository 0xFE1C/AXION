//! Integration tests for `T021`: Click-to-Edit Visual Element Picker (`#4BF3FF`),
//! Base64 VLQ SourceMap v3 source locator, and live Console/Network diagnostics streaming.

use axion_runtime_browser::cdp::CdpSessionBridge;
use axion_runtime_browser::picker::{
    ElementBoundingBox, ElementPickPayload, PICKER_HIGHLIGHT_HEX, PICKER_OVERLAY_JS,
    SourceFramework, resolve_sourcemap_v3,
};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn element_picker_sourcemap_resolves_source_coords_and_streams_console_network_errors()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Overlay script uses exact #4BF3FF highlight and extracts React/Vue/Svelte fiber metadata.
    assert_eq!(PICKER_HIGHLIGHT_HEX, "#4BF3FF");
    assert!(PICKER_OVERLAY_JS.contains("#4BF3FF"));
    assert!(PICKER_OVERLAY_JS.contains("__reactFiber$"));
    assert!(PICKER_OVERLAY_JS.contains("__vueParentComponent"));
    assert!(PICKER_OVERLAY_JS.contains("__svelte_meta"));

    // 2. SourceMap v3 Base64 VLQ resolution:
    // Mapping ";;EAEE" => line 3, gen_col 2 -> source 0 ("src/PricingCard.tsx"), orig_line 2 (1-based: 3), orig_col 2 (1-based: 3).
    let map_json = json!({
        "version": 3,
        "sources": ["src/PricingCard.tsx"],
        "mappings": ";;EAEE"
    })
    .to_string();

    let loc = resolve_sourcemap_v3(&map_json, 3, 2)?;
    assert_eq!(loc.file_path, "src/PricingCard.tsx");
    assert_eq!(loc.line, 3);
    assert_eq!(loc.column, 3);
    assert_eq!(loc.framework, SourceFramework::Sourcemap);

    // Build full ElementPickPayload cleanly.
    let mut styles = BTreeMap::new();
    styles.insert("display".to_string(), "flex".to_string());
    let picked = ElementPickPayload {
        outer_html: "<div class=\"card\">Pro Plan</div>".to_string(),
        css_selector: "#pricing-card".to_string(),
        xpath: "//div".to_string(),
        computed_styles: styles,
        bounding_box: ElementBoundingBox {
            x: 120.0,
            y: 240.0,
            width: 320.0,
            height: 180.0,
        },
        cropped_png_base64: "iVBORw0KGgo=".to_string(),
        source_location: Some(loc),
    };
    assert_eq!(
        picked
            .source_location
            .as_ref()
            .map(|s| s.file_path.as_str()),
        Some("src/PricingCard.tsx")
    );

    // 3. Live console errors + HTTP >= 400 network failure diagnostics stream.
    let mut cdp = CdpSessionBridge::default();
    cdp.ingest_cdp_event(
        &json!({
            "method": "Runtime.consoleAPICalled",
            "params": {
                "type": "error",
                "args": [{"value": "TypeError: Cannot read properties of undefined"}]
            }
        }),
        1000,
    );
    cdp.ingest_cdp_event(
        &json!({
            "method": "Network.responseReceived",
            "params": {
                "method": "POST",
                "response": {"url": "http://localhost:5173/api/checkout", "status": 500, "statusText": "Internal Server Error"}
            }
        }),
        1050,
    );
    cdp.ingest_cdp_event(
        &json!({
            "method": "Network.responseReceived",
            "params": {
                "method": "GET",
                "response": {"url": "http://localhost:5173/health", "status": 200, "statusText": "OK"}
            }
        }),
        1060,
    );

    let diag = cdp.diagnostics_since(900);
    assert_eq!(diag.console_errors.len(), 1);
    assert!(diag.console_errors[0].contains("TypeError"));
    assert_eq!(diag.network_failures.len(), 1);
    assert_eq!(diag.network_failures[0].status, 500);
    Ok(())
}
