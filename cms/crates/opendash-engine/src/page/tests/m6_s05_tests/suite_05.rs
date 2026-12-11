use super::*;

#[test]
fn section_omits_w_full_when_horizontal_margin_set_and_keeps_vertical_only_padding_longhands() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![
            node(
                "sec-h-margin",
                "core/section",
                json!({
                    "content_width": "boxed",
                    "margin": { "left": 16 }
                }),
                vec![],
            ),
            node(
                "sec-v-pad",
                "core/section",
                json!({
                    "content_width": "boxed",
                    "padding": { "top": 14, "bottom": 14 }
                }),
                vec![],
            ),
            node(
                "sec-hdr-zero-lr",
                "core/section",
                json!({
                    "tag": "header",
                    "content_width": "boxed",
                    "padding": { "top": 14, "right": 0, "bottom": 14, "left": 0 }
                }),
                vec![],
            ),
        ],
    };

    let res = render_builder_resolved(&state, &doc, false).unwrap();

    // Horizontal margin drops outer w-full to avoid 100% + margin overflow
    assert!(
        res.html.contains(
            r#"<section class="od-section od-section-boxed relative ml-4" data-node-id="sec-h-margin""#,
        ),
        "{}",
        res.html
    );

    // Non-4px vertical padding emits top/bottom longhands only (never left/right: 0px)
    assert!(
        res.html.contains("padding-top:14px;padding-bottom:14px;"),
        "{}",
        res.html
    );
    assert!(
        !res.html.contains("padding:14px 0px"),
        "shorthand override leaked: {}",
        res.html
    );

    // Header with padding.left/right = 0 still keeps od-section-boxed viewport gutter on <header>
    assert!(
        res.html.contains(
            r#"<header class="od-section od-section-boxed relative w-full" data-node-id="sec-hdr-zero-lr""#,
        ),
        "{}",
        res.html
    );
    assert!(
        res.html
            .contains("padding-top:14px;padding-right:0px;padding-bottom:14px;padding-left:0px;"),
        "{}",
        res.html
    );
}
