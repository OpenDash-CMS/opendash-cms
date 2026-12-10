use super::*;

#[test]
fn renders_section_style_box_spacing_rich_text_button_flags_and_new_schema_fields() {
    use opendash_core::{
        block_schema::BlockSchema,
        registry::{DeclarationState, ProviderStatus, ResourceOwner},
    };

    let bg_id = "f".repeat(64);
    let schema: BlockSchema = serde_json::from_value(json!({
        "schema_version": 1,
        "id": "demo/ux-card",
        "title": "UX Card",
        "category": "content",
        "render": "render.html",
        "fields": [
            {
                "type": "radio_buttons",
                "key": "align",
                "label": "Align",
                "options": [{ "value": "left", "label": "Trái" }, { "value": "center", "label": "Giữa" }],
                "css_var": "--od-card-align",
                "responsive": true
            },
            {
                "type": "spacing",
                "key": "pad",
                "label": "Padding",
                "unit": "px",
                "css_var": "--od-card-pad",
                "responsive": true
            },
            { "type": "link", "key": "cta", "label": "CTA" }
        ]
    }))
    .unwrap();
    let template = "<div class=\"ux-card\">{% if cta %}<a href=\"{{ cta.url }}\" target=\"{{ cta.target }}\" rel=\"{{ cta.rel }}\">{{ cta.label }}</a>{% endif %}</div>".to_string();
    crate::template_sec::validate_block_template_untrusted("demo/ux-card", &template, &schema)
        .expect("untrusted template using Link synthetic attrs must pass validation");

    let mut declared = crate::storage::page::embedded_core_block_defs().clone();
    declared.insert(
        "demo/ux-card".into(),
        crate::storage::page::RegisteredBlockDef {
            block_id: "demo/ux-card".into(),
            owner: ResourceOwner::Theme("demo".into()),
            status: ProviderStatus::Active,
            declaration_state: DeclarationState::Declared,
            schema: opendash_core::block_schema::RegisteredBlockSchema {
                schema: schema.clone(),
            },
            template,
            revision_digest: "rev-demo-1".into(),
        },
    );
    let state = BuilderRenderContext {
        declared_blocks: declared,
        ..Default::default()
    };

    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![
            node(
                "sec-ux",
                "core/section",
                json!({
                    "content_width": "boxed",
                    "bg_color": "#0f172a",
                    "bg_image": bg_id,
                    "padding": {
                        "desktop": { "top": 40, "right": 16, "bottom": 40, "left": 16 }
                    },
                    "margin": {
                        "desktop": { "top": 0, "bottom": 24 }
                    }
                }),
                vec![node(
                    "row-ux",
                    "core/row",
                    json!({
                        "layout_mode": "equal",
                        "columns": { "desktop": 3, "mobile": 1 },
                        "gap": { "desktop": 24, "mobile": 16 }
                    }),
                    vec![node(
                        "col-ux",
                        "core/column",
                        json!({
                            "text_align": { "desktop": "justify" }
                        }),
                        vec![
                            node(
                                "el-rich",
                                "core/text",
                                json!({
                                    "content": "<p>Hello <strong>Rich</strong><script>bad()</script></p>"
                                }),
                                vec![],
                            ),
                            node(
                                "el-btn",
                                "core/button",
                                json!({
                                    "cta": {
                                        "label": "Visit",
                                        "url": "https://opendash.vn",
                                        "new_tab": true,
                                        "nofollow": true
                                    }
                                }),
                                vec![],
                            ),
                            node(
                                "el-ux",
                                "demo/ux-card",
                                json!({
                                    "align": { "desktop": "center", "mobile": "left" },
                                    "pad": { "desktop": { "top": 20, "right": 12, "bottom": 20, "left": 12 } },
                                    "cta": { "label": "Go", "url": "https://opendash.vn/docs", "new_tab": true, "nofollow": false }
                                }),
                                vec![],
                            ),
                        ],
                    )],
                )],
            ),
            node(
                "sec-custom",
                "core/section",
                json!({
                    "padding": { "desktop": { "top": 37 } }
                }),
                vec![node(
                    "row-custom",
                    "core/row",
                    json!({
                        "layout_mode": "equal",
                        "columns": { "desktop": 2, "mobile": 2 },
                        "gap": 19
                    }),
                    vec![],
                )],
            ),
        ],
    };

    let mut budget = RenderBudget::new();
    let cache = BlockTemplateCache::new();
    let preview = render_builder_with_budget(
        &state,
        &doc,
        true,
        &BTreeMap::new(),
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
        false,
        RenderAnnotationScope::EntryBodyOnly,
        "entry",
        &mut budget,
        &cache,
    )
    .unwrap();

    assert!(preview.html.contains("--od-sec-bg:#0f172a;"));
    assert!(preview.html.contains(&format!(
        "--od-sec-bg-img:url(\"/api/admin/media/{bg_id}/file\");"
    )));
    assert!(preview.html.contains("mt-0 mb-6"));
    assert!(preview.html.contains("max-w-7xl mx-auto px-4 py-10"));
    assert!(
        preview
            .html
            .contains("od-row builder-row grid grid-cols-1 md:grid-cols-3 items-stretch justify-start gap-4 md:gap-6")
    );
    assert!(
        preview
            .html
            .contains("od-column builder-column flex flex-col text-justify justify-start")
    );
    assert!(!preview.html.contains("padding-top:40px;"));
    assert!(!preview.html.contains("text-align:justify;"));
    assert!(preview.html.contains("padding:37px 0px 0px 0px;"));
    assert!(preview.html.contains("gap:var(--od-row-gap,19px);"));
    assert!(preview.html.contains("--od-row-gap:19px;"));
    assert!(preview.html.contains("od-row builder-row grid grid-cols-2"));
    assert!(
        preview
            .html
            .contains("class=\"od-rich-text od-prose text-base\"")
    );
    assert!(preview.html.contains("data-node-id=\"el-rich\""));
    assert!(
        preview
            .html
            .contains("<p>Hello <strong>Rich</strong></p></div>")
    );
    assert!(!preview.html.contains("<script>"));
    assert!(
        preview
            .html
            .contains("target=\"_blank\" rel=\"noopener noreferrer nofollow\"")
    );
    assert!(preview.html.contains("--od-card-align:center;"));
    assert!(preview.html.contains("--od-card-pad:20px 12px 20px 12px;"));
    assert!(
        preview
            .html
            .contains("target=\"_blank\" rel=\"noopener noreferrer\">Go</a>")
    );
}

#[test]
fn renders_social_follow_block_from_site_options_for_public_and_preview() {
    let doc = doc_in_section(
        "sec-sf",
        "row-sf",
        "col-sf",
        vec![node(
            "sf-1",
            "core/social-follow",
            json!({
                "heading": "Theo dõi",
                "show_facebook": true,
                "show_youtube": false,
                "display_style": "pill",
                "open_new_tab": true
            }),
            vec![],
        )],
    );

    let cache = BlockTemplateCache::new();
    let state_with_links = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        site_options: BTreeMap::from([
            (
                "social_facebook".into(),
                json!("https://facebook.com/opendash"),
            ),
            (
                "social_youtube".into(),
                json!("https://youtube.com/@opendash"),
            ),
        ]),
        ..Default::default()
    };
    let mut budget = RenderBudget::new();
    let rendered = render_builder_with_budget(
        &state_with_links,
        &doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
        false,
        RenderAnnotationScope::None,
        "entry",
        &mut budget,
        &cache,
    )
    .unwrap();
    assert!(
        rendered.diagnostics.is_empty(),
        "{:?}",
        rendered.diagnostics
    );
    let decoded_html = opendash_core::richtext::decode_html5_entities(&rendered.html);
    assert!(
        decoded_html.contains("href=\"https://facebook.com/opendash\""),
        "{decoded_html}"
    );
    assert!(!decoded_html.contains("youtube.com/@opendash"));
    assert!(decoded_html.contains("target=\"_blank\" rel=\"noopener noreferrer\""));

    // Empty global links: public omits output, preview shows configuration hint.
    let state_empty = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let mut pub_budget = RenderBudget::new();
    let pub_empty = render_builder_with_budget(
        &state_empty,
        &doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
        false,
        RenderAnnotationScope::None,
        "entry",
        &mut pub_budget,
        &cache,
    )
    .unwrap();
    assert!(!pub_empty.html.contains("od-social-follow"));

    let mut prev_budget = RenderBudget::new();
    let prev_empty = render_builder_with_budget(
        &state_empty,
        &doc,
        true,
        &BTreeMap::new(),
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
        false,
        RenderAnnotationScope::EntryBodyOnly,
        "entry",
        &mut prev_budget,
        &cache,
    )
    .unwrap();
    assert!(prev_empty.html.contains("od-social-follow-empty"));
    assert!(prev_empty.html.contains("Customize"));
}

#[test]
fn ergonomics_section_bleed_row_grid12_contact_grid_and_unstyled_loop() {
    use opendash_core::{
        builder::BuilderDocument,
        contact::{FormField, FormKind, FormSchema},
    };
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let cache = BlockTemplateCache::new();
    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![
            node(
                "sec-bleed",
                "core/section",
                json!({ "bleed": true }),
                vec![
                    node(
                        "row-auto12",
                        "core/row",
                        json!({ "stack_below": "lg" }),
                        vec![
                            node("c1", "core/column", json!({ "span": 7 }), vec![]),
                            node("c2", "core/column", json!({ "span": 5 }), vec![]),
                        ],
                    ),
                    node(
                        "row-starter",
                        "core/row",
                        json!({ "columns": 3 }),
                        vec![node("c3", "core/column", json!({ "span": 12 }), vec![])],
                    ),
                ],
            ),
            node(
                "sec-cf",
                "core/section",
                json!({}),
                vec![node(
                    "row-cf",
                    "core/row",
                    json!({ "columns": { "desktop": 3, "tablet": 2 } }),
                    vec![node(
                        "col-cf",
                        "core/column",
                        json!({}),
                        vec![
                            node(
                                "cf-1",
                                "core/contact-form",
                                json!({ "form_id": "9" }),
                                vec![],
                            ),
                            node(
                                "list-1",
                                "core/list",
                                json!({
                                    "type_key": "post",
                                    "show_pagination": false,
                                    "gap": 18,
                                    "columns": { "desktop": 3, "tablet": 2 }
                                }),
                                vec![node(
                                    "li-1",
                                    "core/loop-item",
                                    json!({ "surface_style": "unstyled" }),
                                    vec![node("et-1", "core/entry-title", json!({}), vec![])],
                                )],
                            ),
                        ],
                    )],
                )],
            ),
        ],
    };
    let mut forms = ContactFormResults::new();
    forms.insert(
        "cf-1".into(),
        Some(crate::storage::contact::ContactFormRecord {
            id: 9,
            slug: "lead".into(),
            title: "Lead".into(),
            status: "active".into(),
            schema: FormSchema {
                version: 1,
                fields: vec![
                    FormField {
                        key: "name".into(),
                        label: "Name".into(),
                        kind: FormKind::Text,
                        required: true,
                        options: None,
                        placeholder: Some("Nguyen Van A".into()),
                        default_value: None,
                        col_span: Some(6),
                    },
                    FormField {
                        key: "topic".into(),
                        label: "Topic".into(),
                        kind: FormKind::Select,
                        required: true,
                        options: Some(vec!["Sales".into()]),
                        placeholder: Some("Pick one".into()),
                        default_value: None,
                        col_span: Some(6),
                    },
                ],
                reply_to_field: None,
            },
            version: 1,
            created_at: String::new(),
            updated_at: String::new(),
        }),
    );
    let mut lists = ListResults::new();
    lists.insert(
        "list-1".into(),
        ResolvedList::Page {
            page: 1,
            items: vec![],
            has_next: true,
            out_of_range: false,
            hydrated_entries: Some(vec![crate::content_render::EntryView {
                id: 1,
                title: "First CPT Card".into(),
                ..Default::default()
            }]),
            entry_schema: None,
            filter_bar: None,
        },
    );
    let mut budget = RenderBudget::new();
    budget.locale = "vi".into();
    let res = render_builder_with_budget_and_base_path(
        &state,
        &doc,
        false,
        &lists,
        &forms,
        None,
        &BTreeMap::new(),
        false,
        RenderAnnotationScope::None,
        "entry",
        "/",
        &mut budget,
        &cache,
    )
    .unwrap();
    assert!(res.html.contains("od-section-bleed") && res.html.contains("max-w-none"));
    assert!(res.html.contains("lg:grid-cols-12") && res.html.contains("lg:col-span-7"));
    assert!(res.html.contains(
        "od-column builder-column flex flex-col col-span-full lg:col-span-7 justify-start min-w-0",
    ));
    assert!(
        res.html
            .contains("od-column builder-column flex flex-col justify-start min-w-0")
    );
    assert!(
        res.html.contains("md:grid-cols-3")
            && res
                .html
                .contains("grid-cols-1 md:grid-cols-2 lg:grid-cols-3")
    );
    assert!(
        res.html
            .contains("builder-contact-grid grid grid-cols-12 gap-4")
    );
    assert!(
        res.html.contains("md:col-span-6") && res.html.contains("placeholder=\"Nguyen Van A\"")
    );
    assert!(
        res.html
            .contains("<option value=\"\" disabled selected>Pick one</option>")
    );
    assert!(res.html.contains("Gửi tin nhắn"));
    assert!(!res.html.contains("builder-list-nav"));
    assert!(res.html.contains("--od-grid-gap,18px"));
    assert!(res.html.contains("od-loop-item builder-loop-item"));
    assert!(!res.html.contains("rounded-lg flex flex-col gap-3"));
}

#[test]
fn section_content_width_auto_horizontal_gutter_and_overrides() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let render_sec = |props: Value| {
        let doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![node("sec-1", "core/section", props, vec![])],
        };
        render_builder_resolved(&state, &doc, false).unwrap().html
    };

    // (a) Default auto_px == true for omitted/"boxed", "wide", and "narrow" (incl. vertical-only padding)
    for props in [
        json!({}),
        json!({ "content_width": "boxed", "padding": { "desktop": { "top": 32, "bottom": 32 } } }),
    ] {
        let html = render_sec(props);
        assert!(
            html.contains("max-w-7xl mx-auto px-4 sm:px-6 lg:px-8"),
            "{html}"
        );
    }
    let wide_default = render_sec(json!({ "content_width": "wide" }));
    assert!(
        wide_default.contains("max-w-screen-2xl mx-auto px-4 sm:px-6 lg:px-8"),
        "{wide_default}"
    );
    let narrow_default = render_sec(json!({ "content_width": "narrow" }));
    assert!(
        narrow_default.contains("max-w-3xl mx-auto px-4 sm:px-6")
            && !narrow_default.contains("lg:px-8"),
        "{narrow_default}"
    );

    // (b) Explicit padding.left or padding.right disables auto_px
    let boxed_pad_l = render_sec(json!({ "content_width": "boxed", "padding": { "left": 24 } }));
    assert!(
        boxed_pad_l.contains("max-w-7xl mx-auto pl-6"),
        "{boxed_pad_l}"
    );
    for cls in ["px-4", "sm:px-6", "lg:px-8"] {
        assert!(
            !boxed_pad_l.contains(cls),
            "unexpected {cls}: {boxed_pad_l}"
        );
    }
    let wide_pad_r = render_sec(json!({
        "content_width": "wide",
        "padding": { "mobile": { "right": 0 } }
    }));
    assert!(
        wide_pad_r.contains("max-w-screen-2xl mx-auto"),
        "{wide_pad_r}"
    );
    for cls in ["px-4", "sm:px-6", "lg:px-8"] {
        assert!(!wide_pad_r.contains(cls), "unexpected {cls}: {wide_pad_r}");
    }

    // (c) "full" and bleed: true keep max-w-none without px-*
    for props in [
        json!({ "content_width": "full" }),
        json!({ "content_width": "boxed", "bleed": true }),
        json!({ "content_width": "wide", "bleed": true }),
    ] {
        let html = render_sec(props);
        assert!(
            html.contains(r#"class="od-section-inner relative z-10 w-full max-w-none""#),
            "{html}"
        );
        for cls in ["px-4", "sm:px-6", "lg:px-8"] {
            assert!(!html.contains(cls), "unexpected {cls}: {html}");
        }
    }
}
