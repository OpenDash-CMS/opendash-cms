use super::*;

fn render_row_html(row_props: Value, col_props: Value, children: Vec<BlockNode>) -> String {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-eq",
            "core/section",
            json!({}),
            vec![node(
                "row-eq",
                "core/row",
                row_props,
                vec![node("col-eq", "core/column", col_props, children)],
            )],
        )],
    };
    render_builder_resolved(&state, &doc, false).unwrap().html
}

#[test]
fn core_row_equal_rows_respects_stack_below_breakpoint() {
    for props in [json!({}), json!({ "equal_rows": false })] {
        let html = render_row_html(props, json!({}), vec![]);
        assert!(!html.contains("auto-rows-fr"), "{html}");
    }

    for props in [
        json!({ "equal_rows": true }),
        json!({ "equal_rows": true, "stack_below": "md" }),
    ] {
        let html = render_row_html(props, json!({}), vec![]);
        assert!(html.contains("md:auto-rows-fr"), "{html}");
        assert!(!html.contains("lg:auto-rows-fr"), "{html}");
        assert!(!html.contains(" auto-rows-fr "), "{html}");
    }

    let lg_html = render_row_html(
        json!({ "equal_rows": true, "stack_below": "lg" }),
        json!({}),
        vec![],
    );
    assert!(lg_html.contains("lg:auto-rows-fr"), "{lg_html}");
    assert!(!lg_html.contains("md:auto-rows-fr"), "{lg_html}");
    assert!(!lg_html.contains(" auto-rows-fr "), "{lg_html}");

    let none_html = render_row_html(
        json!({ "equal_rows": true, "stack_below": "none" }),
        json!({}),
        vec![],
    );
    assert!(none_html.contains(" auto-rows-fr "), "{none_html}");
    assert!(!none_html.contains("md:auto-rows-fr"), "{none_html}");
    assert!(!none_html.contains("lg:auto-rows-fr"), "{none_html}");
}

#[test]
fn core_column_v_align_stretch_emits_od_col_stretch_without_justify_stretch() {
    let stretch_html = render_row_html(json!({}), json!({ "v_align": "stretch" }), vec![]);
    assert!(stretch_html.contains("od-col-stretch"), "{stretch_html}");
    assert!(!stretch_html.contains("justify-stretch"), "{stretch_html}");

    for (val, expected) in [
        ("start", "justify-start"),
        ("center", "justify-center"),
        ("end", "justify-end"),
    ] {
        let html = render_row_html(json!({}), json!({ "v_align": val }), vec![]);
        assert!(html.contains(expected), "missing {expected}: {html}");
        assert!(!html.contains("od-col-stretch"), "{html}");
        assert!(!html.contains("justify-stretch"), "{html}");
    }
}

#[test]
fn card_and_testimonial_equal_height_structure_in_stretch_row() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-cards",
            "core/section",
            json!({}),
            vec![node(
                "row-cards",
                "core/row",
                json!({ "columns": 3, "v_align": "stretch", "equal_rows": true }),
                vec![
                    node(
                        "col-card",
                        "core/column",
                        json!({}),
                        vec![node("card-1", "core/card", json!({}), vec![])],
                    ),
                    node(
                        "col-tm",
                        "core/column",
                        json!({ "v_align": "stretch" }),
                        vec![node(
                            "tm-1",
                            "core/testimonial",
                            json!({ "quote": "Fast layout.", "author_name": "An" }),
                            vec![],
                        )],
                    ),
                    node(
                        "col-center",
                        "core/column",
                        json!({ "v_align": "center" }),
                        vec![node("card-2", "core/card", json!({}), vec![])],
                    ),
                ],
            )],
        )],
    };
    let html = render_builder_resolved(&state, &doc, false).unwrap().html;
    for tok in [
        "od-row builder-row grid grid-cols-1 md:grid-cols-3 md:auto-rows-fr items-stretch",
        "od-column builder-column flex flex-col justify-start",
        "od-column builder-column flex flex-col od-col-stretch",
        "od-column builder-column flex flex-col justify-center",
        "od-block-card",
        "od-card-body flex-1",
        "od-block-testimonial flex flex-col justify-between",
    ] {
        assert!(html.contains(tok), "missing {tok}: {html}");
    }
    assert!(!html.contains("justify-stretch"), "{html}");
}
