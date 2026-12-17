use super::*;

fn render_grid12_row(row_props: Value, cols: Vec<Value>) -> String {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let children = cols
        .into_iter()
        .enumerate()
        .map(|(idx, props)| node(&format!("col-{}", idx + 1), "core/column", props, vec![]))
        .collect();
    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-g12",
            "core/section",
            json!({}),
            vec![node("row-g12", "core/row", row_props, children)],
        )],
    };
    render_builder_resolved(&state, &doc, false).unwrap().html
}

#[test]
fn grid12_stack_below_lg_uses_col_span_full_and_single_mobile_track() {
    let html = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "lg", "gap": 32 }),
        vec![
            json!({ "span": { "desktop": 8, "tablet": 12, "mobile": 12 } }),
            json!({ "span": { "desktop": 4, "tablet": 12, "mobile": 12 } }),
        ],
    );
    for expected in [
        "od-row builder-row grid grid-cols-1 lg:grid-cols-12",
        "col-span-full lg:col-span-8",
        "col-span-full lg:col-span-4",
    ] {
        assert!(html.contains(expected), "missing {expected}: {html}");
    }
    for forbidden in ["col-span-12", "md:grid-cols-12", " grid-cols-12"] {
        assert!(!html.contains(forbidden), "unexpected {forbidden}: {html}");
    }
}

#[test]
fn grid12_stack_below_md_uses_col_span_full_and_md_grid_cols_12() {
    let html = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "md", "gap": 32 }),
        vec![
            json!({ "span": { "desktop": 6, "tablet": 6, "mobile": 12 } }),
            json!({ "span": { "desktop": 6, "tablet": 6, "mobile": 12 } }),
        ],
    );
    for expected in [
        "od-row builder-row grid grid-cols-1 md:grid-cols-12",
        "col-span-full md:col-span-6",
    ] {
        assert!(html.contains(expected), "missing {expected}: {html}");
    }
    for forbidden in ["col-span-12", " grid-cols-12"] {
        assert!(!html.contains(forbidden), "unexpected {forbidden}: {html}");
    }
}

#[test]
fn grid12_explicit_subspan_overrides_enable_12_tracks_at_matching_breakpoint() {
    let md_mobile_subspan = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "md" }),
        vec![
            json!({ "span": { "desktop": 6, "tablet": 6, "mobile": 6 } }),
            json!({ "span": { "desktop": 6, "tablet": 6, "mobile": 6 } }),
        ],
    );
    assert!(
        md_mobile_subspan.contains("od-row builder-row grid grid-cols-12"),
        "{md_mobile_subspan}"
    );
    assert!(
        !md_mobile_subspan.contains("grid-cols-1 "),
        "{md_mobile_subspan}"
    );
    assert!(
        md_mobile_subspan.contains("col-span-6"),
        "{md_mobile_subspan}"
    );

    let lg_tablet_subspan = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "lg" }),
        vec![
            json!({ "span": { "desktop": 8, "tablet": 6, "mobile": 12 } }),
            json!({ "span": { "desktop": 4, "tablet": 6, "mobile": 12 } }),
        ],
    );
    assert!(
        lg_tablet_subspan.contains("od-row builder-row grid grid-cols-1 md:grid-cols-12"),
        "{lg_tablet_subspan}"
    );
    assert!(
        lg_tablet_subspan.contains("col-span-full md:col-span-6 lg:col-span-8"),
        "{lg_tablet_subspan}"
    );
    assert!(
        !lg_tablet_subspan.contains("col-span-12"),
        "{lg_tablet_subspan}"
    );

    let lg_mobile_subspan = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "lg" }),
        vec![
            json!({ "span": { "desktop": 8, "tablet": 6, "mobile": 6 } }),
            json!({ "span": { "desktop": 4, "tablet": 6, "mobile": 6 } }),
        ],
    );
    assert!(
        lg_mobile_subspan.contains("od-row builder-row grid grid-cols-12"),
        "{lg_mobile_subspan}"
    );
    assert!(
        lg_mobile_subspan.contains("col-span-6 lg:col-span-8"),
        "{lg_mobile_subspan}"
    );

    let md_tablet_only_subspan = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "md" }),
        vec![json!({ "span": { "desktop": 12, "tablet": 6 } })],
    );
    assert!(
        md_tablet_only_subspan.contains("od-row builder-row grid grid-cols-1 md:grid-cols-12"),
        "{md_tablet_only_subspan}"
    );
    assert!(
        md_tablet_only_subspan.contains("col-span-full md:col-span-6 lg:col-span-full"),
        "{md_tablet_only_subspan}"
    );
    assert!(
        !md_tablet_only_subspan.contains("col-span-12"),
        "{md_tablet_only_subspan}"
    );
}

#[test]
fn stack_below_none_preserves_grid_with_reverse_and_blank_tablet_cascade() {
    // 1. Equal 2 columns + stack_below="none" + reverse_mobile=true keeps 2 columns across all breakpoints.
    let eq_rev = render_grid12_row(
        json!({ "layout_mode": "equal", "columns": 2, "stack_below": "none", "reverse_mobile": true }),
        vec![json!({}), json!({})],
    );
    assert!(
        eq_rev.contains("od-row builder-row grid grid-cols-2"),
        "{eq_rev}"
    );
    assert!(!eq_rev.contains("flex-col-reverse"), "{eq_rev}");

    // 2. Desktop 3, blank tablet, mobile 1 with stack_below="none" yields 3/3/1 (grid-cols-1 md:grid-cols-3).
    let d3_m1_none = render_grid12_row(
        json!({ "layout_mode": "equal", "columns": { "desktop": 3, "mobile": 1 }, "stack_below": "none" }),
        vec![json!({}), json!({}), json!({})],
    );
    assert!(
        d3_m1_none.contains("od-row builder-row grid grid-cols-1 md:grid-cols-3"),
        "{d3_m1_none}"
    );
    assert!(!d3_m1_none.contains("lg:grid-cols-3"), "{d3_m1_none}");

    // 3. grid_12 with span desktop 8/4, blank tablet, mobile 12/12 + stack_below="none" gives 8/4 on desktop and tablet.
    let g12_none = render_grid12_row(
        json!({ "layout_mode": "grid_12", "stack_below": "none", "reverse_mobile": true }),
        vec![
            json!({ "span": { "desktop": 8, "mobile": 12 } }),
            json!({ "span": { "desktop": 4, "mobile": 12 } }),
        ],
    );
    assert!(
        g12_none.contains("od-row builder-row grid grid-cols-12"),
        "{g12_none}"
    );
    assert!(
        g12_none.contains("col-span-full md:col-span-8"),
        "{g12_none}"
    );
    assert!(
        g12_none.contains("col-span-full md:col-span-4"),
        "{g12_none}"
    );
    assert!(!g12_none.contains("lg:col-span-8"), "{g12_none}");

    // 4. Legacy document omitting layout_mode infers grid_12 from child span and preserves row_span tablet cascade.
    let legacy_inferred = render_grid12_row(
        json!({ "stack_below": "none" }),
        vec![
            json!({ "span": { "desktop": 8, "mobile": 12 }, "row_span": { "desktop": 2, "mobile": 1 } }),
            json!({ "span": { "desktop": 4, "mobile": 12 } }),
        ],
    );
    assert!(
        legacy_inferred.contains("grid-cols-12"),
        "{legacy_inferred}"
    );
    assert!(
        legacy_inferred.contains("col-span-full md:col-span-8"),
        "{legacy_inferred}"
    );
    assert!(
        legacy_inferred.contains("row-span-1 md:row-span-2"),
        "{legacy_inferred}"
    );
}

#[test]
fn strip_document_default_props_preserves_grid12_column_span_6_layouts() {
    use opendash_core::{
        block_schema::RegisteredBlockSchema,
        registry::{OwnedDescriptor, RegistryCatalog},
    };

    let mut catalog: RegistryCatalog<RegisteredBlockSchema> = RegistryCatalog::new();
    for (bid, def) in crate::storage::page::embedded_core_block_defs() {
        catalog.insert_loaded(
            bid.clone(),
            OwnedDescriptor {
                owner: def.owner.clone(),
                status: def.status,
                declaration_state: def.declaration_state,
                descriptor: def.schema.clone(),
            },
        );
    }
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };

    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-preserve",
            "core/section",
            json!({}),
            vec![
                // 1. 2x2 grid: 4 columns each explicitly set to span=6
                node(
                    "row-2x2",
                    "core/row",
                    json!({ "layout_mode": "grid_12" }),
                    vec![
                        node(
                            "c22-1",
                            "core/column",
                            json!({ "span": 6, "v_align": "start" }),
                            vec![],
                        ),
                        node("c22-2", "core/column", json!({ "span": 6 }), vec![]),
                        node("c22-3", "core/column", json!({ "span": 6 }), vec![]),
                        node("c22-4", "core/column", json!({ "span": 6 }), vec![]),
                    ],
                ),
                // 2. Asymmetric 3 columns: 6 + 3 + 3
                node(
                    "row-633",
                    "core/row",
                    json!({ "layout_mode": "grid_12" }),
                    vec![
                        node("c633-1", "core/column", json!({ "span": 6 }), vec![]),
                        node("c633-2", "core/column", json!({ "span": 3 }), vec![]),
                        node("c633-3", "core/column", json!({ "span": 3 }), vec![]),
                    ],
                ),
                // 3. Single 6-col column inside grid_12
                node(
                    "row-single6",
                    "core/row",
                    json!({ "layout_mode": "grid_12" }),
                    vec![node("cs6-1", "core/column", json!({ "span": 6 }), vec![])],
                ),
                // 4. Omitted layout_mode inferred as grid_12 from child span=6
                node(
                    "row-inferred",
                    "core/row",
                    json!({}),
                    vec![
                        node("ci-1", "core/column", json!({ "span": 6 }), vec![]),
                        node("ci-2", "core/column", json!({ "span": 6 }), vec![]),
                        node("ci-3", "core/column", json!({ "span": 6 }), vec![]),
                        node("ci-4", "core/column", json!({ "span": 6 }), vec![]),
                    ],
                ),
            ],
        )],
    };

    let normalized = crate::storage::builder::strip_document_default_props(&doc, &catalog);
    for row_idx in 0..4 {
        assert_eq!(
            normalized.blocks[0].children[row_idx].children[0]
                .props
                .get("span"),
            Some(&json!(6)),
            "row {row_idx} lost span=6 after strip"
        );
    }
    assert!(
        !normalized.blocks[0].children[0].children[0]
            .props
            .contains_key("v_align")
    );

    let html = render_builder_resolved(&state, &normalized, false)
        .unwrap()
        .html;
    assert_eq!(html.matches("md:col-span-6").count(), 10, "{html}");
    assert_eq!(html.matches("md:col-span-3").count(), 2, "{html}");
    assert_eq!(html.matches("md:grid-cols-12").count(), 4, "{html}");
}
