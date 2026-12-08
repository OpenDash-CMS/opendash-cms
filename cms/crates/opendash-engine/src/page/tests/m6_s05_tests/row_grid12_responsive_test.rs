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
