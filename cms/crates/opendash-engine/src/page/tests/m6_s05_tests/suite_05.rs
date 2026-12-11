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

#[test]
fn styled_loop_item_emits_tailwind_padding_classes_or_scoped_css_longhands() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let cache = BlockTemplateCache::default();
    let render_card = |id: &str, props: Value| {
        let doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![node(
                "sec-1",
                "core/section",
                json!({}),
                vec![node(
                    "list-1",
                    "core/list",
                    json!({ "type_key": "post" }),
                    vec![node(
                        id,
                        "core/loop-item",
                        props,
                        vec![node("et-1", "core/entry-title", json!({}), vec![])],
                    )],
                )],
            )],
        };
        let mut lists = ListResults::new();
        lists.insert(
            "list-1".into(),
            ResolvedList::Page {
                page: 1,
                items: vec![],
                has_next: false,
                out_of_range: false,
                hydrated_entries: Some(vec![crate::content_render::EntryView {
                    id: 1,
                    title: "Card Title".into(),
                    ..Default::default()
                }]),
                entry_schema: None,
                filter_bar: None,
            },
        );
        let mut budget = RenderBudget::new();
        render_builder_with_budget_and_base_path(
            &state,
            &doc,
            false,
            &lists,
            &ContactFormResults::new(),
            None,
            &BTreeMap::new(),
            false,
            RenderAnnotationScope::None,
            "entry",
            "/",
            &mut budget,
            &cache,
        )
        .unwrap()
        .html
    };

    // Bordered card with 20px all-sides emits p-5 Tailwind class and no data-od-spacing attribute.
    let card_20 = render_card(
        "card-20",
        json!({ "surface": "bordered", "padding": { "top": 20, "right": 20, "bottom": 20, "left": 20 } }),
    );
    assert!(
        card_20.contains("rounded-lg p-5 flex flex-col"),
        "{card_20}"
    );
    assert!(
        !card_20.contains("data-od-spacing=\"padding\""),
        "{card_20}"
    );

    // Bordered card with omitted padding uses schema default (16px) -> p-4.
    let card_default = render_card("card-def", json!({ "surface": "bordered" }));
    assert!(
        card_default.contains("rounded-lg p-4 flex flex-col"),
        "{card_default}"
    );
    assert!(
        !card_default.contains("data-od-spacing=\"padding\""),
        "{card_default}"
    );

    // Non-4px padding falls back to data-od-spacing="padding" with scoped CSS longhands.
    let card_14 = render_card(
        "card-14",
        json!({ "surface": "bordered", "padding": { "top": 14, "right": 14, "bottom": 14, "left": 14 } }),
    );
    assert!(card_14.contains("data-od-spacing=\"padding\""), "{card_14}");
    assert!(
        card_14
            .contains("padding-top:14px;padding-right:14px;padding-bottom:14px;padding-left:14px;"),
        "{card_14}"
    );

    // Unstyled card (surface: "none") without explicit padding omits both p-* and data-od-spacing.
    let card_none = render_card("card-none", json!({ "surface": "none" }));
    assert!(
        card_none.contains(
            r#"<article class="od-loop-item builder-loop-item" data-node-id="card-none""#
        ),
        "{card_none}"
    );
    assert!(
        !card_none.contains("data-od-spacing=\"padding\""),
        "{card_none}"
    );
}
