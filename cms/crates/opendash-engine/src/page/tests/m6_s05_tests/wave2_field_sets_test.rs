use super::*;
use crate::content_render::{
    fallback_document, finalize_document_icons, finalize_document_richtext,
};
use crate::document::{DocumentNormalizeOptions, finalize_full_document};
use opendash_core::{
    block_schema::{BlockSchema, RegisteredBlockSchema, parse_block_schema_with_field_sets},
    icons::CustomThemeIcon,
    registry::{DeclarationState, ProviderStatus, ResourceOwner},
};

fn render_doc_full(
    state: &BuilderRenderContext,
    doc: &BuilderDocument,
    is_preview: bool,
    custom_icons: BTreeMap<String, CustomThemeIcon>,
) -> String {
    let mut budget = RenderBudget::new();
    budget.icon_nonces.set_custom_icons(custom_icons);
    let rendered = render_builder_with_budget(
        state,
        doc,
        is_preview,
        &BTreeMap::new(),
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
        false,
        if is_preview {
            RenderAnnotationScope::EntryBodyOnly
        } else {
            RenderAnnotationScope::None
        },
        "entry",
        &mut budget,
        BlockTemplateCache::global(),
    )
    .expect("builder render succeeds");
    let fb_doc = fallback_document("page", &rendered.html, None).unwrap();
    let final_doc = finalize_full_document(
        &fb_doc,
        "<title>Wave 2 Test</title>",
        "",
        "en",
        "ltr",
        &["od-route-page"],
        DocumentNormalizeOptions::default(),
    )
    .unwrap();
    let with_icons = finalize_document_icons(final_doc, &budget.icon_nonces).unwrap();
    finalize_document_richtext(with_icons, &budget.richtext_nonces).unwrap()
}

fn brand_spark_icon() -> BTreeMap<String, CustomThemeIcon> {
    BTreeMap::from([(
        "brand-spark".to_owned(),
        CustomThemeIcon {
            metadata: Default::default(),
            name: "brand-spark".into(),
            view_box: "0 0 24 24".into(),
            inner_svg: "<path d=\"M12 2L15 9H22L16.5 13.5L18 21L12 17L6 21L7.5 13.5L2 9H9Z\"/>"
                .into(),
        },
    )])
}

#[test]
fn wave2_core_icon_custom_svg_pipeline_and_theme_switch_fallback() {
    let tile_json = r#"{
        "schema_version": 1,
        "id": "wave2-theme/brand-tile",
        "title": "Brand Tile",
        "category": "content",
        "render": "render.html",
        "fields": [
            {
                "use_field_set": "core/box_surface",
                "flatten": true,
                "field_css_vars": { "bg_color": "--od-tile-bg" }
            },
            { "type": "icon", "key": "badge_icon", "label": "Badge Icon" }
        ]
    }"#;
    let expanded = parse_block_schema_with_field_sets(tile_json, "wave2-theme", None).unwrap();
    let mut declared = crate::storage::page::embedded_core_block_defs().clone();
    declared.insert(
        "wave2-theme/brand-tile".into(),
        crate::storage::page::RegisteredBlockDef {
            block_id: "wave2-theme/brand-tile".into(),
            owner: ResourceOwner::Theme("wave2-theme".into()),
            status: ProviderStatus::Active,
            declaration_state: DeclarationState::Declared,
            schema: RegisteredBlockSchema {
                schema: expanded.schema,
            },
            template: "<div class=\"wave2-tile\" style=\"background:var(--od-tile-bg,transparent)\">{% if badge_icon and badge_icon.name %}{{ od_icon(badge_icon.name, 'w-5 h-5') }}{% endif %}</div>".into(),
            revision_digest: "rev-wave2-tile".into(),
        },
    );
    let state = BuilderRenderContext {
        declared_blocks: declared,
        ..Default::default()
    };
    let doc = doc_in_section(
        "s-ic",
        "r-ic",
        "c-ic",
        vec![
            node(
                "ic-core",
                "core/icon",
                json!({
                    "icon": "star",
                    "style": "soft",
                    "color": "#2563eb",
                    "bg_color": "#eff6ff",
                    "label": "Featured"
                }),
                vec![],
            ),
            node(
                "ic-custom",
                "core/icon",
                json!({
                    "icon": "brand-spark",
                    "link": { "url": "/brand", "label": "Brand", "new_tab": false, "nofollow": false }
                }),
                vec![],
            ),
            node(
                "bt-1",
                "wave2-theme/brand-tile",
                json!({ "bg_color": "#fef3c7", "badge_icon": "brand-spark" }),
                vec![],
            ),
            node(
                "cd-custom",
                "core/card",
                json!({ "icon": "brand-spark" }),
                vec![],
            ),
        ],
    );

    let active_html = render_doc_full(&state, &doc, false, brand_spark_icon());
    assert!(active_html.contains("role=\"img\""), "{active_html}");
    assert!(
        active_html.contains("aria-label=\"Featured\""),
        "{active_html}"
    );
    assert!(
        active_html.contains("--od-icon-color:#2563eb"),
        "{active_html}"
    );
    assert!(
        active_html.contains("--od-icon-bg:#eff6ff"),
        "{active_html}"
    );
    assert!(
        active_html.contains("--od-tile-bg:#fef3c7"),
        "{active_html}"
    );
    assert!(active_html.contains("href=\"/brand\""), "{active_html}");
    assert!(
        active_html.contains("viewBox=\"0 0 24 24\""),
        "{active_html}"
    );
    assert!(
        active_html.contains("M12 2L15 9H22L16.5 13.5L18 21L12 17L6 21L7.5 13.5L2 9H9Z"),
        "{active_html}"
    );

    // Simulate theme switch: custom theme icon missing from active IconNonceTable.
    let switched_public = render_doc_full(&state, &doc, false, BTreeMap::new());
    assert!(
        !switched_public.contains("href=\"/brand\""),
        "empty wrapper link must be suppressed when custom icon is absent: {switched_public}"
    );
    assert!(
        !switched_public.contains("[? brand-spark]"),
        "public render must stay silent for missing custom icon: {switched_public}"
    );

    let switched_preview = render_doc_full(&state, &doc, true, BTreeMap::new());
    assert!(
        switched_preview.contains("[? brand-spark]"),
        "preview render should display missing custom icon placeholder: {switched_preview}"
    );

    let bad_schema: BlockSchema = serde_json::from_value(json!({
        "schema_version": 1,
        "id": "wave2-theme/bad-icon",
        "title": "Bad Icon",
        "category": "content",
        "render": "render.html",
        "fields": []
    }))
    .unwrap();
    assert!(
        crate::template_sec::validate_block_template_trusted(
            "wave2-theme/bad-icon",
            "<main>{{ od_icon('Bad_Icon!') }}</main>",
            &bad_schema,
        )
        .is_ok()
    );
    let empty_props = BTreeMap::new();
    let fmt_cfg = crate::template_sec::RenderFormattingConfig::default();
    let mut bad_budget = RenderBudget::new();
    assert!(
        crate::template_sec::render_block_template_with_inputs(
            "wave2-theme/bad-icon",
            "<main>{{ od_icon('Bad_Icon!') }}</main>",
            crate::template_sec::BlockRenderInputs {
                hydrated_props: &empty_props,
                local_richtext_nonces: None,
                merged_options: None,
                site_options: None,
                menus: None,
                children_html: None,
                children_meta: None,
                parent_ctx: None,
                is_preview: false,
                fmt_cfg: &fmt_cfg,
                loop_context: None,
                part_context: None,
                query_bridge: None,
            },
            &mut bad_budget,
        )
        .is_err()
    );
}

#[test]
fn wave2_slide_background_slider_gallery_video_and_legacy_direct_render() {
    let img_id = "a".repeat(64);
    let vid_id = "b".repeat(64);
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        hydration_media: BTreeMap::from([
            (
                img_id.clone(),
                crate::storage::fields::HydratedMediaRow {
                    original_bytes: None,
                    location: None,
                    id: img_id.clone(),
                    kind: "image".into(),
                    mime_type: "image/png".into(),
                    version: 1,
                    width: Some(1600),
                    height: Some(900),
                    variants: Vec::new(),
                },
            ),
            (
                vid_id.clone(),
                crate::storage::fields::HydratedMediaRow {
                    original_bytes: None,
                    location: None,
                    id: vid_id.clone(),
                    kind: "video".into(),
                    mime_type: "video/mp4".into(),
                    version: 2,
                    width: Some(1280),
                    height: Some(720),
                    variants: Vec::new(),
                },
            ),
        ]),
        ..Default::default()
    };

    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "sec-w2",
            "core/section",
            json!({ "reveal": "zoom_in", "reveal_delay": "200" }),
            vec![
                node(
                    "sld-w2",
                    "core/slider",
                    json!({
                        "slides_per_view": { "desktop": 4, "mobile": 1 },
                        "gap": 24,
                        "autoplay_seconds": 15
                    }),
                    vec![node(
                        "sl-w2",
                        "core/slide",
                        json!({
                            "min_height": 420,
                            "bg_color": "#0f172a",
                            "bg_gradient": "contrast_glow",
                            "bg_image": img_id,
                            "bg_video": vid_id,
                            "bg_overlay": "rgba(0,0,0,0.45)",
                            "bg_focal_x": 30,
                            "bg_focal_y": 70
                        }),
                        vec![node(
                            "sl-h",
                            "core/heading",
                            json!({ "level": "h2", "text": "Hero Slide" }),
                            vec![],
                        )],
                    )],
                ),
                node(
                    "gal-w2",
                    "core/gallery",
                    json!({
                        "images": [img_id],
                        "layout": "masonry",
                        "columns": { "desktop": 4, "tablet": 2, "mobile": 1 },
                        "gap": { "desktop": 20, "mobile": 8 },
                        "aspect_ratio": "3_2",
                        "radius": "2xl"
                    }),
                    vec![],
                ),
                node(
                    "gal-grid-w2",
                    "core/gallery",
                    json!({
                        "images": [img_id],
                        "layout": "grid",
                        "aspect_ratio": "3_2",
                        "radius": "xl"
                    }),
                    vec![],
                ),
                node(
                    "vid-w2",
                    "core/video",
                    json!({ "video": vid_id, "aspect_ratio": "16_9", "radius": "xl" }),
                    vec![],
                ),
                node(
                    "leg-card",
                    "core/card",
                    json!({
                        "surface": "bordered",
                        "tone": "default",
                        "aspect_ratio": "3_2",
                        "image": img_id,
                        "icon": { "name": "star" },
                        "reveal": "zoom_in",
                        "reveal_delay": "100"
                    }),
                    vec![node(
                        "leg-h",
                        "core/heading",
                        json!({ "level": "h3", "text": "Legacy Card" }),
                        vec![],
                    )],
                ),
                node(
                    "leg-sld",
                    "core/slider",
                    json!({ "slides_per_view": 3 }),
                    vec![node("leg-sl1", "core/slide", json!({}), vec![])],
                ),
            ],
        )],
    };

    let mut budget = RenderBudget::new();
    let rendered = render_builder_with_budget(
        &state,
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
        BlockTemplateCache::global(),
    )
    .expect("wave2 render succeeds");
    assert!(rendered.needs_blocks_js);
    let html = &rendered.html;
    assert!(html.contains("data-od-reveal=\"zoom_in\""), "{html}");
    assert!(html.contains("data-od-reveal-delay=\"200\""), "{html}");
    assert!(html.contains("data-od-slider-autoplay=\"15\""), "{html}");
    assert!(
        html.contains("od-slider-cols-1 md:od-slider-cols-4"),
        "{html}"
    );
    assert!(
        html.contains("style=\"gap:var(--od-slider-gap,24px);\""),
        "{html}"
    );
    assert!(html.contains("--od-slider-gap:24px"), "{html}");
    assert!(html.contains("--od-slide-min-h:420px"), "{html}");
    assert!(html.contains("--od-slide-bg:#0f172a"), "{html}");
    assert!(
        html.contains("--od-slide-overlay:rgba(0,0,0,0.45)"),
        "{html}"
    );
    assert!(html.contains("--od-slide-fx:30%"), "{html}");
    assert!(html.contains("--od-slide-fy:70%"), "{html}");
    assert!(html.contains("od-slide-inner"), "{html}");
    assert!(html.contains("<video"), "{html}");
    assert!(
        html.contains("columns-1 md:columns-2 lg:columns-4"),
        "{html}"
    );
    assert!(html.contains("--od-grid-gap,20px"), "{html}");
    assert!(html.contains("--od-grid-gap:8px"), "{html}");
    assert!(html.contains("aspect-[3/2]"), "{html}");
    assert!(html.contains("rounded-2xl"), "{html}");
    assert!(html.contains("aspect-video rounded-xl"), "{html}");
    assert!(html.contains("data-od-reveal-delay=\"100\""), "{html}");
    assert!(html.contains("od-slider-cols-3"), "{html}");
    assert!(
        html.contains("shadow-xs border border-od-border"),
        "canonical surface=bordered must render border classes: {html}"
    );
    let vid_slice = &html[html.find("data-block-id=\"core/video\"").unwrap()..];
    let vid_end = vid_slice.find("</figure>").unwrap();
    assert!(!vid_slice[..vid_end].contains("object-cover"));

    let fb_doc = fallback_document("page", html, None).unwrap();
    let final_doc = finalize_full_document(
        &fb_doc,
        "<title>Wave 2 Media</title>",
        "",
        "en",
        "ltr",
        &["od-route-page"],
        DocumentNormalizeOptions::default(),
    )
    .unwrap();
    let final_html = finalize_document_icons(final_doc, &budget.icon_nonces).unwrap();
    assert!(final_html.contains("od-block-card"), "{final_html}");
    assert!(final_html.contains("<svg"), "{final_html}");
}
