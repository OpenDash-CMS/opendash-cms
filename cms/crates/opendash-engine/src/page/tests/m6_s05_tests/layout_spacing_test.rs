use super::*;

#[test]
fn column_custom_spacing_keeps_grid_item_identity_and_isolates_nested_nodes() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-1",
            "core/section",
            json!({}),
            vec![node(
                "row-outer",
                "core/row",
                json!({ "layout_mode": "grid_12", "gap": 24 }),
                vec![
                    node(
                        "col-1",
                        "core/column",
                        json!({
                            "span": { "desktop": 8, "mobile": 12 },
                            "row_span": { "desktop": 2, "mobile": 1 },
                            "order": { "desktop": "default", "mobile": "first" },
                            "sticky": true,
                            "z_index": "20",
                            "margin": { "desktop": { "top": 13, "left": -5, "right": 7 } },
                            "padding": { "desktop": { "left": 17 } }
                        }),
                        vec![
                            node(
                                "card-child",
                                "core/card",
                                json!({
                                    "padding": { "desktop": { "left": 11 } }
                                }),
                                vec![],
                            ),
                            node(
                                "row-nested",
                                "core/row",
                                json!({
                                    "layout_mode": "equal",
                                    "columns": 2,
                                    "margin": { "desktop": { "top": 7 } }
                                }),
                                vec![
                                    node(
                                        "col-nested-1",
                                        "core/column",
                                        json!({
                                            "margin": { "desktop": { "top": 7 } },
                                            "padding": { "desktop": { "left": 11 } }
                                        }),
                                        vec![],
                                    ),
                                    node("col-nested-2", "core/column", json!({}), vec![]),
                                ],
                            ),
                        ],
                    ),
                    node(
                        "col-2",
                        "core/column",
                        json!({ "span": { "desktop": 4, "mobile": 12 } }),
                        vec![],
                    ),
                ],
            )],
        )],
    };

    let html = render_builder_resolved(&state, &doc, false).unwrap().html;

    // 1. No margin wrapper around .od-column; grid item directly carries col-span, row-span, order, sticky, z-20, and dual spacing attr.
    assert!(!html.contains(r#"<div data-od-spacing="margin"><div class="od-column"#), "{html}");
    assert!(html.contains(r#"<div class="od-column builder-column flex flex-col col-span-full md:col-span-8 row-span-1 md:row-span-2 order-first md:order-none justify-start sticky top-4 self-start z-20 min-w-0" data-od-spacing="padding margin" data-node-id="col-1""#), "{html}");

    // 2. Scoped CSS uses token (~=) and non-leaky direct-child / owner selectors, never broad descendant rules.
    assert!(!html.contains("[data-od-node-scope=\"entry-col-1\"] [data-od-spacing"), "{html}");
    assert!(html.contains(
        "[data-od-node-scope=\"entry-col-1\"][data-od-spacing~=\"padding\"],[data-od-node-scope=\"entry-col-1\"]>[data-od-spacing~=\"padding\"]:not([data-od-node-scope]),[data-od-spacing-owner=\"entry-col-1\"][data-od-spacing~=\"padding\"]{padding-left:17px;}"
    ), "{html}");
    assert!(html.contains(
        "[data-od-node-scope=\"entry-col-1\"][data-od-spacing~=\"margin\"],[data-od-node-scope=\"entry-col-1\"]>[data-od-spacing~=\"margin\"]:not([data-od-node-scope]),[data-od-spacing-owner=\"entry-col-1\"][data-od-spacing~=\"margin\"]{margin-top:13px;margin-right:7px;margin-left:-5px;}"
    ), "{html}");

    // 3. Nested card and nested column retain independent 11px padding / 7px margin rules.
    assert!(html.contains(
        "[data-od-node-scope=\"entry-card-child\"][data-od-spacing~=\"padding\"],[data-od-node-scope=\"entry-card-child\"]>[data-od-spacing~=\"padding\"]:not([data-od-node-scope]),[data-od-spacing-owner=\"entry-card-child\"][data-od-spacing~=\"padding\"]{padding-left:11px;}"
    ), "{html}");
    assert!(html.contains(
        "[data-od-node-scope=\"entry-col-nested-1\"][data-od-spacing~=\"margin\"],[data-od-node-scope=\"entry-col-nested-1\"]>[data-od-spacing~=\"margin\"]:not([data-od-node-scope]),[data-od-spacing-owner=\"entry-col-nested-1\"][data-od-spacing~=\"margin\"]{margin-top:7px;}"
    ), "{html}");

    // 4. Deleting parent spacing keeps nested child's rules intact.
    let mut doc_no_parent_spacing = doc.clone();
    let col1 = &mut doc_no_parent_spacing.blocks[0].children[0].children[0];
    col1.props.remove("margin");
    col1.props.remove("padding");
    let html_after = render_builder_resolved(&state, &doc_no_parent_spacing, false).unwrap().html;
    assert!(
        !html_after.contains(r#"[data-od-node-scope="entry-col-1"][data-od-spacing~="#),
        "{html_after}"
    );
    assert!(!html_after.contains("padding-left:17px;"), "{html_after}");
    assert!(!html_after.contains("margin-top:13px;"), "{html_after}");
    assert!(html_after.contains("padding-left:11px;"), "{html_after}");
    assert!(html_after.contains("margin-top:7px;"), "{html_after}");
}
