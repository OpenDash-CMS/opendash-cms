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
    assert!(
        !html.contains(r#"<div data-od-spacing="margin"><div class="od-column"#),
        "{html}"
    );
    assert!(html.contains(r#"<div class="od-column builder-column flex flex-col col-span-full md:col-span-8 row-span-1 md:row-span-2 order-first md:order-none justify-start sticky top-4 self-start z-20 min-w-0" data-od-spacing="padding margin" data-node-id="col-1""#), "{html}");

    // 2. Scoped CSS uses token (~=) and non-leaky direct-child / owner selectors, never broad descendant rules.
    assert!(
        !html.contains("[data-od-node-scope=\"entry-col-1\"] [data-od-spacing"),
        "{html}"
    );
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
    let html_after = render_builder_resolved(&state, &doc_no_parent_spacing, false)
        .unwrap()
        .html;
    assert!(
        !html_after.contains(r#"[data-od-node-scope="entry-col-1"][data-od-spacing~="#),
        "{html_after}"
    );
    assert!(!html_after.contains("padding-left:17px;"), "{html_after}");
    assert!(!html_after.contains("margin-top:13px;"), "{html_after}");
    assert!(html_after.contains("padding-left:11px;"), "{html_after}");
    assert!(html_after.contains("margin-top:7px;"), "{html_after}");
}

#[test]
fn stack_responsive_gap_and_narrower_spacing_cascade_without_zeroing_wider() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };

    // 1. Odd gap falls back to --od-stack-gap CSS variable across desktop/tablet/mobile.
    let stack_odd = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-s",
            "core/section",
            json!({}),
            vec![node(
                "stk-1",
                "core/stack",
                json!({ "gap": { "desktop": 28, "tablet": 16, "mobile": 8 } }),
                vec![],
            )],
        )],
    };
    let html_odd = render_builder_resolved(&state, &stack_odd, false)
        .unwrap()
        .html;
    assert!(
        html_odd.contains("style=\"gap:var(--od-stack-gap,28px);\""),
        "{html_odd}"
    );
    assert!(!html_odd.contains("style=\"gap:28px;\""), "{html_odd}");
    assert!(
        html_odd.contains("[data-od-node-scope=\"entry-stk-1\"]{--od-stack-gap:28px;}"),
        "{html_odd}"
    );
    assert!(
        html_odd.contains(
            "@media (width < 1024px){[data-od-node-scope=\"entry-stk-1\"]{--od-stack-gap:16px;}}"
        ),
        "{html_odd}"
    );
    assert!(
        html_odd.contains(
            "@media (width < 768px){[data-od-node-scope=\"entry-stk-1\"]{--od-stack-gap:8px;}}"
        ),
        "{html_odd}"
    );

    // 2. Odd tablet gap (28px) also triggers responsive --od-stack-gap.
    let stack_t28 = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-t",
            "core/section",
            json!({}),
            vec![node(
                "stk-t",
                "core/stack",
                json!({ "gap": { "desktop": 32, "tablet": 28, "mobile": 8 } }),
                vec![],
            )],
        )],
    };
    let html_t28 = render_builder_resolved(&state, &stack_t28, false)
        .unwrap()
        .html;
    assert!(
        html_t28.contains("[data-od-node-scope=\"entry-stk-t\"]{--od-stack-gap:32px;}"),
        "{html_t28}"
    );
    assert!(
        html_t28.contains(
            "@media (width < 1024px){[data-od-node-scope=\"entry-stk-t\"]{--od-stack-gap:28px;}}"
        ),
        "{html_t28}"
    );
    assert!(
        html_t28.contains(
            "@media (width < 768px){[data-od-node-scope=\"entry-stk-t\"]{--od-stack-gap:8px;}}"
        ),
        "{html_t28}"
    );

    // 3. All Tailwind steps emit Tailwind responsive classes instead of inline gap style.
    let stack_tw = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-tw",
            "core/section",
            json!({}),
            vec![node(
                "stk-tw",
                "core/stack",
                json!({ "gap": { "desktop": 32, "tablet": 16, "mobile": 8 } }),
                vec![],
            )],
        )],
    };
    let html_tw = render_builder_resolved(&state, &stack_tw, false)
        .unwrap()
        .html;
    assert!(html_tw.contains("gap-2 md:gap-4 lg:gap-8"), "{html_tw}");
    assert!(!html_tw.contains("--od-stack-gap"), "{html_tw}");

    // 4. Desktop odd gap + mobile 0px and omitted tablet inheritance.
    let stack_zero_m = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-z",
            "core/section",
            json!({}),
            vec![
                node(
                    "stk-z0",
                    "core/stack",
                    json!({ "gap": { "desktop": 28, "mobile": 0 } }),
                    vec![],
                ),
                node(
                    "stk-inh",
                    "core/stack",
                    json!({ "gap": { "desktop": 28, "mobile": 8 } }),
                    vec![],
                ),
            ],
        )],
    };
    let html_zm = render_builder_resolved(&state, &stack_zero_m, false)
        .unwrap()
        .html;
    assert!(
        html_zm.contains("[data-od-node-scope=\"entry-stk-z0\"]{--od-stack-gap:28px;}"),
        "{html_zm}"
    );
    assert!(
        html_zm.contains(
            "@media (width < 768px){[data-od-node-scope=\"entry-stk-z0\"]{--od-stack-gap:0px;}"
        ),
        "{html_zm}"
    );
    assert!(
        html_zm.contains("[data-od-node-scope=\"entry-stk-inh\"]{--od-stack-gap:28px;}"),
        "{html_zm}"
    );
    assert!(
        !html_zm.contains("entry-stk-inh\"]{--od-stack-gap:16px"),
        "{html_zm}"
    );

    // 5. Narrower-only spacing override falls back to mobile-only scoped CSS without zeroing desktop/tablet.
    let mobile_pad = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-mp",
            "core/section",
            json!({}),
            vec![node(
                "col-mp",
                "core/column",
                json!({ "padding": { "mobile": { "top": 20 } } }),
                vec![],
            )],
        )],
    };
    let html_mp = render_builder_resolved(&state, &mobile_pad, false)
        .unwrap()
        .html;
    assert!(!html_mp.contains("md:pt-0"), "{html_mp}");
    assert!(!html_mp.contains("lg:pt-0"), "{html_mp}");
    assert!(html_mp.contains("data-od-spacing=\"padding\""), "{html_mp}");
    assert!(html_mp.contains("@media (width < 768px){[data-od-node-scope=\"entry-col-mp\"][data-od-spacing~=\"padding\"]"), "{html_mp}");
    assert!(html_mp.contains("{padding-top:20px;}"), "{html_mp}");
}

#[test]
fn section_spacing_y_per_side_cascade_preserves_unmodified_edges_and_gutter() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };

    // Case A: spacing_y = md without vertical padding emits py-12 md:py-16, even with horizontal padding.
    let doc_a = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-a",
            "core/section",
            json!({ "spacing_y": "md", "padding": { "desktop": { "left": 16, "right": 16 } } }),
            vec![],
        )],
    };
    let html_a = render_builder_resolved(&state, &doc_a, false).unwrap().html;
    assert!(html_a.contains("py-12 md:py-16"), "{html_a}");
    assert!(html_a.contains("px-4"), "{html_a}");

    // Case B: spacing_y = md + mobile top 20px (Tailwind step) -> top 64/64/20 & bottom 64/64/48, no left/right 0px.
    let doc_b = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-b",
            "core/section",
            json!({ "spacing_y": "md", "padding": { "mobile": { "top": 20 } } }),
            vec![],
        )],
    };
    let html_b = render_builder_resolved(&state, &doc_b, false).unwrap().html;
    assert!(
        html_b.contains("pt-5 pb-12 md:py-16") || html_b.contains("pt-5 pb-12 md:pt-16 md:pb-16"),
        "{html_b}"
    );
    assert!(!html_b.contains("pl-0"), "{html_b}");
    assert!(!html_b.contains("padding-left:0px"), "{html_b}");

    // Case C: spacing_y = md + non-step mobile top 17px -> scoped CSS fallback, desktop/tablet 64px, mobile 17px/48px, no px-0.
    let doc_c = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-c",
            "core/section",
            json!({ "spacing_y": "md", "padding": { "mobile": { "top": 17 } } }),
            vec![],
        )],
    };
    let html_c = render_builder_resolved(&state, &doc_c, false).unwrap().html;
    assert!(html_c.contains("data-od-spacing=\"padding\""), "{html_c}");
    assert!(
        html_c.contains("{padding-top:64px;padding-bottom:64px;}"),
        "{html_c}"
    );
    assert!(html_c.contains("@media (width < 768px){[data-od-node-scope=\"entry-sec-c\"][data-od-spacing~=\"padding\"]"), "{html_c}");
    assert!(
        html_c.contains("{padding-top:17px;padding-bottom:48px;}"),
        "{html_c}"
    );
    assert!(!html_c.contains("padding-left:0px"), "{html_c}");
    assert!(!html_c.contains("padding-right:0px"), "{html_c}");

    // Case D: explicit desktop top 0px overrides only top while keeping bottom vertical rhythm.
    let doc_d = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-d",
            "core/section",
            json!({ "spacing_y": "md", "padding": { "desktop": { "top": 0 } } }),
            vec![],
        )],
    };
    let html_d = render_builder_resolved(&state, &doc_d, false).unwrap().html;
    assert!(html_d.contains("pt-0 pb-12 md:pb-16"), "{html_d}");
    assert!(!html_d.contains("pl-0"), "{html_d}");
}

#[test]
fn section_full_screen_overrides_min_height_while_preserving_ast_prop() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };

    let doc_full = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-fs",
            "core/section",
            json!({ "full_screen": true, "min_height": 500 }),
            vec![],
        )],
    };
    let html_full = render_builder_resolved(&state, &doc_full, false)
        .unwrap()
        .html;
    assert!(html_full.contains("min-h-svh"), "{html_full}");
    assert!(
        !html_full.contains("min-height:var(--od-sec-min-h,0px);"),
        "{html_full}"
    );

    let doc_min = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-fs",
            "core/section",
            json!({ "full_screen": false, "min_height": 500 }),
            vec![],
        )],
    };
    let html_min = render_builder_resolved(&state, &doc_min, false)
        .unwrap()
        .html;
    assert!(!html_min.contains("min-h-svh"), "{html_min}");
    assert!(
        html_min.contains("min-height:var(--od-sec-min-h,0px);"),
        "{html_min}"
    );
    assert!(html_min.contains("--od-sec-min-h:500px;"), "{html_min}");
}
