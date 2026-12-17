use super::*;

#[test]
fn build_public_theme_context_includes_all_strict_base_keys() {
    let site_opts = BTreeMap::new();
    let opts = BTreeMap::new();
    let assets = BTreeMap::new();
    let menus = BTreeMap::new();
    let custom_opts = BTreeMap::new();
    let pagination = PaginationView::empty();
    let search = SearchView::inactive("/");
    let ctx = build_public_theme_context(PublicThemeContextInput {
        site: &DEFAULT_SITE,
        site_options: &site_opts,
        options: &opts,
        custom_options: &custom_opts,
        theme_assets: &assets,
        menus: &menus,
        route_kind: "home",
        route_path: Some("/"),
        breadcrumbs: &[],
        pagination: &pagination,
        archive_url: None,
        previous_url: None,
        next_url: None,
        entries: &[],
        related_entries: &[],
        recent_posts: &[],
        taxonomy: None,
        taxonomies: None,
        term: None,
        content_type: None,
        entry: None,
        search: &search,
    })
    .unwrap();
    for key in [
        "site",
        "site_options",
        "options",
        "theme_options",
        "custom_options",
        "theme_assets",
        "menus",
        "route",
        "breadcrumbs",
        "pagination",
        "archive_url",
        "previous_url",
        "next_url",
        "entries",
        "related_entries",
        "recent_posts",
        "taxonomy",
        "term",
        "content_type",
        "entry",
        "search",
    ] {
        assert!(ctx.get(key).is_some(), "missing key {key}");
    }
}

#[test]
fn apply_render_hooks_injects_at_head_end_marker_despite_head_script_literal() {
    let seo = crate::seo::SeoView::for_noindex_page("vi", "Marker Test");
    let assets = ResolvedEnqueuedAssets::default();
    let composed = compose_document_with_seo_with_assets(
        None,
        &authored_document_fixture(
            "<script>window.x = \"</head>\";</script>",
            "",
            "<main>Body</main>",
        ),
        None,
        &seo,
        &[],
        &assets,
        true,
    )
    .unwrap();
    assert!(composed.contains(HEAD_END_MARKER));

    let final_html = apply_render_hooks_to_document(
        composed,
        r#"<meta name="x-hook" content="ok">"#,
        &[],
        &[],
        "",
        &[],
    )
    .unwrap();
    assert!(!final_html.contains(HEAD_END_MARKER));
    let script_end = final_html.find("</script>").unwrap();
    let hook_pos = final_html
        .find(r#"<meta name="x-hook" content="ok">"#)
        .unwrap();
    let real_head_end = final_html.rfind("</head>").unwrap();
    assert!(
        script_end < hook_pos && hook_pos < real_head_end,
        "head hook must be injected AFTER inline head script and BEFORE real </head>: {final_html}"
    );
}

#[test]
fn full_root_locale_projection_preserves_route_urls_and_exposes_language_tag() {
    let mut context = serde_json::json!({"search":{"query":"hello","has_query":true}});
    let locale = serde_json::json!({"code":"en", "bcp47_tag":"en-GB", "direction":"ltr",
        "home_url":"/en", "search_url":"/en/search", "alternates":[]});
    sync_preview_locale_and_search(&mut context, &locale);
    assert_eq!(context["locale"]["language_tag"], "en-GB");
    assert_eq!(context["locale"]["home_url"], "/en");
    assert_eq!(context["search"]["action_url"], "/en/search");
    assert!(
        context["search"]["clear_type_url"]
            .as_str()
            .unwrap()
            .contains("hello")
    );
}

#[test]
fn deterministic_head_cascade_orders_tokens_tailwind_commerce_theme_and_strips_markers() {
    let seo = crate::seo::SeoView::for_noindex_page("vi", "Cascade Test");
    let assets = ResolvedEnqueuedAssets {
        include_core_tailwind: true,
        tokens_style: Some(
            "<style id=\"od-theme-tokens\">:root{--od-color-primary:#0f766e}</style>".to_owned(),
        ),
        head_styles: vec!["<link rel=\"stylesheet\" href=\"/theme/d/assets/app.css\">".to_owned()],
        head_scripts: vec!["<script src=\"/theme/d/assets/app.js\" defer></script>".to_owned()],
        ..ResolvedEnqueuedAssets::default()
    };
    let composed = compose_document_with_seo_with_assets(
        None,
        &authored_document_fixture("", "", "<main>Body</main>"),
        None,
        &seo,
        &[],
        &assets,
        true,
    )
    .unwrap();
    assert!(composed.contains(COMMERCE_CSS_MARKER));

    let cfg = CommerceShellConfig {
        locale: "vi".to_owned(),
        prefix: String::new(),
        slugs: opendash_core::commerce::StorefrontSlugsV1::default(),
    };
    let dup = format!("{composed}{COMMERCE_CSS_MARKER}");
    let with_commerce = finalize_document_commerce_shell(dup.clone(), Some(&cfg)).unwrap();
    assert!(!with_commerce.contains(HEAD_END_MARKER));
    assert!(!with_commerce.contains(COMMERCE_CSS_MARKER));
    assert_eq!(
        with_commerce
            .matches("/assets/opendash-commerce.css")
            .count(),
        1
    );
    let i_tok = with_commerce.find("id=\"od-theme-tokens\"").unwrap();
    let i_tw = with_commerce.find("/assets/opendash-tailwind.css").unwrap();
    let i_com = with_commerce.find("/assets/opendash-commerce.css").unwrap();
    let i_theme = with_commerce.find("/theme/d/assets/app.css").unwrap();
    let i_js = with_commerce.find("/theme/d/assets/app.js").unwrap();
    assert!(
        i_tok < i_tw && i_tw < i_com && i_com < i_theme && i_theme < i_js,
        "{with_commerce}"
    );

    let preview_on = inject_commerce_css_if_enabled(dup.clone(), true);
    assert!(!preview_on.contains(COMMERCE_CSS_MARKER));
    assert_eq!(
        preview_on.matches("/assets/opendash-commerce.css").count(),
        1
    );
    assert!(
        preview_on.find("/assets/opendash-commerce.css").unwrap()
            < preview_on.find("/theme/d/assets/app.css").unwrap()
    );

    let no_commerce = finalize_document_commerce_shell(composed.clone(), None).unwrap();
    assert!(!no_commerce.contains(COMMERCE_CSS_MARKER));
    assert!(!no_commerce.contains("/assets/opendash-commerce.css"));

    let preview_off = inject_commerce_css_if_enabled(composed.clone(), false);
    assert!(!preview_off.contains(COMMERCE_CSS_MARKER));

    let stripped = strip_internal_markers(dup);
    assert!(!stripped.contains(HEAD_END_MARKER));
    assert!(!stripped.contains(COMMERCE_CSS_MARKER));
}
