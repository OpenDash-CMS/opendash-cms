use super::*;
use opendash_core::{
    block_schema::RegisteredBlockSchema,
    builder::{BuilderContextTarget, NodeMeta, sanitize_public_embed_url},
    registry::{OwnedDescriptor, RegistryCatalog},
    richtext::sanitize_richtext,
};

#[test]
fn v2_node_meta_allows_tailwind_arbitrary_values_and_blocks_url_and_xss() {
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
    let ctx = BuilderContextTarget::EntryBody {
        content_type: "page".into(),
    };
    for ok_cls in [
        "md:mt-12 bg-white/10 !p-8",
        "hover:scale-[1.01] text-[clamp(2rem,5vw,4rem)] border-[#38bdf8]/40",
        "grid-cols-[1fr_2fr] bg-slate-950/80",
    ] {
        let mut s_node = node("sec-ok", "core/section", json!({}), vec![]);
        s_node.meta = Some(NodeMeta {
            class_name: Some(ok_cls.to_owned()),
            ..Default::default()
        });
        let doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![s_node],
        };
        assert!(
            doc.validate_for_save(&catalog, &ctx, None).is_ok(),
            "{ok_cls}"
        );
    }
    for bad_cls in [
        "bg-[url(https://evil.test/x.png)]",
        "BG-[URL(https://evil.test/x.png)]",
        "<script>alert(1)</script>",
        "foo\"onclick=\"x()",
        "foo;color:red",
    ] {
        let mut s_node = node("sec-bad", "core/section", json!({}), vec![]);
        s_node.meta = Some(NodeMeta {
            class_name: Some(bad_cls.to_owned()),
            ..Default::default()
        });
        let doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![s_node],
        };
        assert!(
            doc.validate_for_save(&catalog, &ctx, None).is_err(),
            "{bad_cls}"
        );
    }
}

#[test]
fn v2_bento_section_hero_bg_video_and_reveal_gates_blocks_js() {
    let vid_id = "c".repeat(64);
    let declared = crate::storage::page::embedded_core_block_defs().clone();
    let media_row = crate::storage::fields::HydratedMediaRow {
        original_bytes: None,
        id: vid_id.clone(),
        kind: "video".into(),
        mime_type: "video/mp4".into(),
        version: 3,
        width: Some(1280),
        height: Some(720),
        variants: vec![],
        location: None,
    };
    let state = BuilderRenderContext {
        declared_blocks: declared.clone(),
        hydration_media: BTreeMap::from([(vid_id.clone(), media_row)]),
        ..Default::default()
    };

    // 1. Hero full_screen + glass + bg_gradient + bg_video + Bento row_span/order/sticky_offset + reveal
    let hero_doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![
            node(
                "hero-sec",
                "core/section",
                json!({
                    "full_screen": true,
                    "surface": "glass",
                    "bg_gradient": "contrast_glow",
                    "bg_video": vid_id,
                    "reveal": "fade_up",
                    "content_width": "wide"
                }),
                vec![node(
                    "bento-row",
                    "core/row",
                    json!({ "columns": { "desktop": 3, "mobile": 1 }, "stack_below": "lg" }),
                    vec![
                        node(
                            "col-featured",
                            "core/column",
                            json!({
                                "row_span": { "desktop": 2 },
                                "order": { "desktop": "default", "mobile": "first" },
                                "z_index": "20",
                                "surface": "glass",
                                "sticky": true,
                                "sticky_offset": "header"
                            }),
                            vec![
                                node(
                                    "h-ed",
                                    "core/heading",
                                    json!({
                                        "text": "Editorial Mono",
                                        "font_family": "mono",
                                        "tracking": "widest",
                                        "line_height": "none",
                                        "italic": true,
                                        "uppercase": true,
                                        "margin": { "desktop": { "bottom": 16 } }
                                    }),
                                    vec![],
                                ),
                                node(
                                    "btn-al",
                                    "core/button",
                                    json!({
                                        "cta": { "url": "/start", "label": "Start" },
                                        "align": { "mobile": "center", "desktop": "right" }
                                    }),
                                    vec![],
                                ),
                            ],
                        ),
                        node(
                            "col-default",
                            "core/column",
                            json!({ "row_span": 1 }),
                            vec![node(
                                "card-rev",
                                "core/card",
                                json!({ "surface": "glass", "reveal": "fade_in" }),
                                vec![node(
                                    "txt-1",
                                    "core/text",
                                    json!({ "content": "<p>Glass Bento</p>" }),
                                    vec![],
                                )],
                            )],
                        ),
                    ],
                )],
            ),
            node(
                "sec-social",
                "core/section",
                json!({}),
                vec![node(
                    "row-social",
                    "core/row",
                    json!({ "columns": 1 }),
                    vec![node(
                        "col-social",
                        "core/column",
                        json!({}),
                        vec![
                            node(
                                "sl-5",
                                "core/slider",
                                json!({ "slides_per_view": { "desktop": "5", "mobile": "2" } }),
                                vec![
                                    node("s1", "core/slide", json!({}), vec![]),
                                    node("s2", "core/slide", json!({}), vec![]),
                                ],
                            ),
                            node(
                                "ls-mq",
                                "core/logo-strip",
                                json!({
                                    "layout": "marquee",
                                    "speed": "fast",
                                    "items": [{ "name": "Acme", "url": "https://acme.example" }]
                                }),
                                vec![],
                            ),
                        ],
                    )],
                )],
            ),
        ],
    };

    let pub_out = render_builder_resolved(&state, &hero_doc, false).unwrap();
    assert!(pub_out.needs_blocks_js);
    assert!(pub_out.html.contains("min-h-svh"));
    assert!(pub_out.html.contains("backdrop-blur-md bg-od-surface/75"));
    assert!(pub_out.html.contains("od-bg-grad-contrast-glow"));
    assert!(pub_out.html.contains("overflow-hidden"));
    assert!(
        pub_out
            .html
            .contains("preload=\"none\" aria-hidden=\"true\" data-od-bg-video=\"1\"")
    );
    assert!(pub_out.html.contains("?v=3"));
    assert!(pub_out.html.contains("data-od-reveal=\"fade_up\""));
    assert!(pub_out.html.contains("row-span-1 lg:row-span-2"));
    assert!(pub_out.html.contains("order-first md:order-none"));
    assert!(pub_out.html.contains("z-20"));
    assert!(pub_out.html.contains("sticky top-20 self-start"));
    assert_eq!(pub_out.html.matches("row-span-").count(), 2);
    assert!(
        pub_out
            .html
            .contains("font-od-mono font-bold tracking-widest")
    );
    assert!(pub_out.html.contains("leading-none italic uppercase"));
    assert!(
        pub_out
            .html
            .contains("od-btn-wrap flex w-full justify-center md:justify-end")
    );
    assert!(pub_out.html.contains("data-od-reveal=\"fade_in\""));
    assert!(
        pub_out
            .html
            .contains("od-slider-cols-2 md:od-slider-cols-5")
    );
    assert!(pub_out.html.contains("data-od-marquee-clone=\"1\""));
    assert!(pub_out.html.contains("aria-hidden=\"true\""));

    // Preview mode must NOT autoplay bg_video or load preload="none"
    let prev_out = render_builder_resolved(&state, &hero_doc, true).unwrap();
    assert!(prev_out.html.contains("preload=\"metadata\""));
    assert!(!prev_out.html.contains("data-od-bg-video=\"1\""));
    assert!(!prev_out.needs_blocks_js);

    // Pure static document with reveal=none and no interactive blocks keeps needs_blocks_js == false
    let static_doc = doc_in_section(
        "st-s",
        "st-r",
        "st-c",
        vec![node(
            "st-h",
            "core/heading",
            json!({ "text": "Static Only" }),
            vec![],
        )],
    );
    let static_out = render_builder_resolved(&state, &static_doc, false).unwrap();
    assert!(!static_out.needs_blocks_js);
}

#[test]
fn v2_menu_drawer_in_popup_guard_and_reserved_popup_prefix() {
    let declared = crate::storage::page::embedded_core_block_defs().clone();
    let state = BuilderRenderContext {
        declared_blocks: declared,
        ..Default::default()
    };
    let menu_vm = crate::storage::menu::MenuViewModel {
        menu_id: 1,
        menu_key: "main".into(),
        title: "Main Nav".into(),
        items: vec![crate::storage::menu::MenuItemView {
            id: 10,
            label: "Docs".into(),
            url: "/docs".into(),
            is_active: false,
            is_ancestor: false,
            is_external: false,
            depth: 0,
            children: vec![],
        }],
        diagnostics: vec![],
    };
    let site = crate::content_render::SiteContext {
        title: "OpenDash",
        tagline: "",
        timezone: "UTC",
        origin: "https://example.test",
        current_year: 2026,
    };
    let loc = crate::content_render::LocaleRenderContext {
        code: "vi".into(),
        bcp47_tag: "vi".into(),
        label: "Tiếng Việt".into(),
        direction: "ltr".into(),
        home_url: "/".into(),
        search_url: "/search".into(),
        alternates: vec![],
    };
    let menus_by_slot = BTreeMap::from([("primary".to_owned(), menu_vm)]);
    let empty_by_key = BTreeMap::new();
    let td = crate::content_render::TemplateRenderData {
        site: &site,
        site_logo: None,
        locale: &loc,
        menus_by_slot: &menus_by_slot,
        menus_by_key: &empty_by_key,
        breadcrumbs: &[],
        pagination: None,
        entry: None,
        entry_schema: None,
        entry_body_html: None,
        entry_has_builder_body: false,
        adjacent_entries_global: None,
        adjacent_entries_same_taxonomy: None,
        related_entries: &[],
        archive_entries: &[],
        archive_taxonomy_filters: &[],
        active_term_id: None,
        content_type: None,
        term: None,
        is_preview: false,
        query_bridge: None,
    };
    let empty_parts = BTreeMap::new();
    let ctx = BuilderTemplateContext {
        content_html: None,
        route_context: None,
        fmt_cfg: None,
        parts: &empty_parts,
        search: None,
        template_data: Some(&td),
        query_bridge: None,
    };

    // 1. Default mobile_style = "inline" stays checkbox-based
    let inline_doc = doc_in_section(
        "s1",
        "r1",
        "c1",
        vec![node(
            "m-in",
            "core/menu",
            json!({ "source_mode": "slot", "slot_key": "primary" }),
            vec![],
        )],
    );
    let inline_res = render_builder_with_template_context(
        &state,
        &inline_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx),
    )
    .unwrap();
    assert!(inline_res.html.contains("peer-checked:flex"));
    assert!(!inline_res.html.contains("data-od-menu-drawer"));

    // 2. drawer_right emits dialog[data-od-menu-drawer="1"] + needs_blocks_js in public, falls back in preview or inside core/popup
    let drawer_doc = doc_in_section(
        "s2",
        "r2",
        "c2",
        vec![node(
            "m-drw",
            "core/menu",
            json!({ "source_mode": "slot", "slot_key": "primary", "mobile_style": "drawer_right" }),
            vec![],
        )],
    );
    let drawer_pub = render_builder_with_template_context(
        &state,
        &drawer_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx),
    )
    .unwrap();
    assert!(drawer_pub.needs_blocks_js);
    assert!(drawer_pub.html.contains("data-od-menu-drawer=\"1\""));
    assert!(drawer_pub.html.contains("--od-popup-w:22rem;"));

    let drawer_prev = render_builder_with_template_context(
        &state,
        &drawer_doc,
        true,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx),
    )
    .unwrap();
    assert!(!drawer_prev.html.contains("data-od-menu-drawer"));

    let in_popup_doc = doc_in_section(
        "s3",
        "r3",
        "c3",
        vec![node(
            "pop-wrap",
            "core/popup",
            json!({ "popup_id": "nav-modal" }),
            vec![node(
                "m-nested",
                "core/menu",
                json!({ "source_mode": "slot", "slot_key": "primary", "mobile_style": "drawer_left" }),
                vec![],
            )],
        )],
    );
    let in_popup_out = render_builder_with_template_context(
        &state,
        &in_popup_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx),
    )
    .unwrap();
    assert!(!in_popup_out.html.contains("data-od-menu-drawer"));

    // 3. Reserved prefix od-menu-* rejected in core/popup
    let bad_popup_doc = doc_in_section(
        "s4",
        "r4",
        "c4",
        vec![node(
            "pop-bad",
            "core/popup",
            json!({ "popup_id": "od-menu-hijack" }),
            vec![],
        )],
    );
    let bad_pub = render_builder_resolved(&state, &bad_popup_doc, false).unwrap();
    assert!(!bad_pub.html.contains("od-menu-hijack"));
}

#[test]
fn v2_embed_sanitizer_core_fallback_and_new_blocks() {
    assert_eq!(
        sanitize_public_embed_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
        Some("https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ".into())
    );
    assert_eq!(
        sanitize_public_embed_url("https://youtu.be/abc123XYZ_0"),
        Some("https://www.youtube-nocookie.com/embed/abc123XYZ_0".into())
    );
    assert_eq!(
        sanitize_public_embed_url("https://vimeo.com/12345678"),
        Some("https://player.vimeo.com/video/12345678".into())
    );
    for bad_url in [
        "http://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "javascript:alert(1)",
        "https://127.0.0.1/embed",
        "https://[::1]/embed",
        "https://localhost/embed",
        "https://intranet/dashboard",
        "https://api.internal/secret",
        "https://127.0.0.1.nip.io/embed",
        "https://example.com:8443/embed",
        "https://user:pass@example.com/embed",
    ] {
        assert_eq!(sanitize_public_embed_url(bad_url), None, "{bad_url}");
    }

    // RichText sanitizer must strip data-od-* attributes while keeping valid media img data-od-media-id
    let media_id = "d".repeat(64);
    let cleaned = sanitize_richtext(&format!(
        "<button data-od-embed-trigger=\"1\" data-od-popup-trigger=\"x\">Hit</button><img src=\"/media/{media_id}/file\" alt=\"Ok\">"
    ))
    .unwrap();
    assert!(!cleaned.contains("data-od-embed-trigger"));
    assert!(!cleaned.contains("data-od-popup-trigger"));
    assert!(cleaned.contains(&format!("data-od-media-id=\"{media_id}\"")));

    // CoreFallback + CoreEmbed (without poster -> RichtextNonceTable -> finalize) & new blocks
    let poster_id = "e".repeat(64);
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let doc = doc_in_section(
        "s-v2",
        "r-v2",
        "c-v2",
        vec![
            node(
                "em-direct",
                "core/embed",
                json!({ "url": "https://www.youtube.com/shorts/abcDEF_1234", "title": "Shorts" }),
                vec![],
            ),
            node(
                "em-poster",
                "core/embed",
                json!({ "url": "https://vimeo.com/98765432", "poster": poster_id, "title": "Trailer" }),
                vec![],
            ),
            node(
                "pr-1",
                "core/pricing-card",
                json!({
                    "name": "Pro",
                    "badge": "Best",
                    "price": "$49",
                    "featured": true,
                    "features": [{ "text": "Bento 2D", "included": true }],
                    "cta": { "url": "/buy", "label": "Buy" }
                }),
                vec![],
            ),
            node(
                "sp-1",
                "core/spec-list",
                json!({
                    "variant": "table",
                    "heading": "Specs",
                    "items": [{ "label": "Latency", "meta": "Edge", "detail": "P95", "value": "19ms", "highlight": true }]
                }),
                vec![],
            ),
            node(
                "toc-1",
                "core/toc",
                json!({ "title": "Mục lục", "max_level": "h4", "style": "rail" }),
                vec![],
            ),
            node(
                "cd-1",
                "core/countdown",
                json!({ "target_datetime": "2030-01-01T00:00:00Z", "variant": "pills" }),
                vec![],
            ),
        ],
    );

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
    .unwrap();
    let fb_doc = crate::content_render::fallback_document("page", &rendered.html, None).unwrap();
    let final_doc = crate::document::finalize_full_document(
        &fb_doc,
        "<title>Fallback Embed</title>",
        "",
        "vi",
        "ltr",
        &["od-route-page"],
        crate::document::DocumentNormalizeOptions::default(),
    )
    .unwrap();
    let with_icons =
        crate::content_render::finalize_document_icons(final_doc, &budget.icon_nonces).unwrap();
    let final_html =
        crate::content_render::finalize_document_richtext(with_icons, &budget.richtext_nonces)
            .unwrap();
    assert!(final_html.contains("src=\"https://www.youtube-nocookie.com/embed/abcDEF_1234\""));
    assert!(
        final_html.contains(
            "sandbox=\"allow-scripts allow-same-origin allow-presentation allow-popups\""
        )
    );
    assert!(final_html.contains("data-od-embed-src=\"https://player.vimeo.com/video/98765432\""));
    assert!(final_html.contains("od-block-pricing-card"));
    assert!(final_html.contains("overflow-x-auto rounded-od-card"));
    assert!(final_html.contains("data-od-toc data-od-toc-max=\"h4\""));
    assert!(final_html.contains("data-od-countdown data-od-cd-target=\"2030-01-01T00:00:00Z\""));
}
