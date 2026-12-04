use super::*;

#[test]
fn scroll_behavior_allowed_everywhere_while_ie_behavior_still_blocked() {
    let css_ok =
        "html { scroll-behavior: smooth; overscroll-behavior-y: contain; --my-behavior: 1; }";
    validate_safe_css(css_ok).unwrap();
    validate_safe_css_for_path(css_ok, Some("assets/main.css")).unwrap();
    validate_safe_scoped_block_css(&format!("[data-od-node-scope=\"a\"]{{{css_ok}}}"), false)
        .unwrap();
    validate_template_csec(
        "scroll_ok",
        &format!("<style>{css_ok}</style><div>ok</div>"),
    )
    .unwrap();

    for bad_css in [
        "div { behavior: url(/evil.htc); }",
        "div{behavior:url(x)}",
        "div { color: red;behavior: url(x); }",
        "behavior: url(x);",
        "div { behavior : url(x); }",
    ] {
        assert!(validate_safe_css(bad_css).is_err(), "{bad_css}");
        assert!(
            validate_safe_css_for_path(bad_css, Some("assets/main.css")).is_err(),
            "{bad_css}"
        );
        assert!(
            validate_safe_scoped_block_css(
                &format!("[data-od-node-scope=\"a\"]{{{bad_css}}}"),
                false
            )
            .is_err(),
            "{bad_css}"
        );
    }
}

#[test]
fn empty_css_url_allowed_in_inline_style_for_null_cover_url() {
    let compiled = validate_and_compile_csec_composition_with_loader(
        "single.html",
        r#"<div style="background-image: url('{{ entry.cover_url | default('') }}'); scroll-behavior: smooth;">{{ entry.title }}{{ od_content() }}</div>"#,
        &BTreeMap::new(),
        &BTreeMap::new(),
        CsecContentKind::Entry,
        &ThemeUrlPolicy::default(),
        false,
    )
    .unwrap();
    let html = compiled
        .render(
            minijinja::context! {
                entry => minijinja::context! { title => "Hero", cover_url => Value::UNDEFINED },
            },
            None,
        )
        .unwrap();
    assert!(html.contains("url('')"), "{html}");

    let schema: opendash_core::block_schema::BlockSchema =
        serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "id": "demo/cover-style",
            "title": "Cover Style",
            "category": "content",
            "render": "render.html",
            "fields": [
                { "type": "media", "key": "hero", "label": "Hero", "media_kind": "image" },
                { "type": "text", "key": "title", "label": "Title" }
            ]
        }))
        .unwrap();
    let blk_tpl = r#"<section style="background-image: url('{{ hero.url | default('') }}')"><h2>{{ title }}</h2></section>"#;
    validate_block_template_csec("demo/cover-style", blk_tpl, &schema).unwrap();
    let fmt_cfg = RenderFormattingConfig::default();
    let props = BTreeMap::from([("title".to_owned(), serde_json::json!("Hi"))]);
    let mut budget = RenderBudget::new();
    let out = render_block_csec_with_inputs(
        "demo/cover-style",
        blk_tpl,
        BlockRenderInputs {
            part_context: None,
            hydrated_props: &props,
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
        },
        &mut budget,
    )
    .unwrap();
    assert!(out.contains("url('')"), "{out}");
}

#[test]
fn minijinja_loader_templates_partials_layouts_macros_and_od_part_work_end_to_end() {
    let loader = BTreeMap::from([
        (
            "layouts/base.html".to_owned(),
            "<!doctype html><html><body>{{ od_part('header') }}{% block content %}{% endblock %}</body></html>".to_owned(),
        ),
        (
            "partials/card.html".to_owned(),
            "<article class=\"card\">{{ badge(card_title) }}</article>".to_owned(),
        ),
        (
            "macros/ui.html".to_owned(),
            "{% macro badge(label) %}<span class=\"badge\">{{ label }}</span>{% endmacro %}".to_owned(),
        ),
    ]);
    let parts = BTreeMap::from([(
        "header".to_owned(),
        "<header><nav>TopNav</nav></header>".to_owned(),
    )]);
    let root = r#"{% extends "layouts/base.html" %}{% from "macros/ui.html" import badge %}{% block content %}{% set card_title = "Road" %}{% include "partials/card.html" %}{{ od_content() }}{% endblock %}"#;

    let comp = validate_and_compile_csec_composition_with_loader(
        "page.html",
        root,
        &parts,
        &loader,
        CsecContentKind::Entry,
        &ThemeUrlPolicy::default(),
        false,
    )
    .unwrap();
    let out = comp
        .render(Value::UNDEFINED, Some("<p>MainBody</p>"))
        .unwrap();
    assert!(out.contains("<nav>TopNav</nav>"), "{out}");
    assert!(out.contains("<span class=\"badge\">Road</span>"), "{out}");
    assert!(out.contains("<p>MainBody</p>"), "{out}");

    assert!(
        validate_and_compile_csec_composition_with_loader(
            "page.html",
            r#"{% extends "layouts/missing.html" %}{% block content %}{% endblock %}"#,
            &parts,
            &loader,
            CsecContentKind::Entry,
            &ThemeUrlPolicy::default(),
            false,
        )
        .is_err()
    );

    let keys =
        preview_csec_part_keys_with_loader("page.html", root, &loader, &ThemeUrlPolicy::default())
            .unwrap();
    assert_eq!(keys, vec!["header".to_owned()]);

    let mut budget = PreviewCompositionBudget::new();
    let preview = render_preview_csec_fragment_with_loader_and_config(
        "page.html",
        root,
        Value::UNDEFINED,
        &BTreeMap::new(),
        &BTreeMap::from([(
            "header".to_owned(),
            "<header>BuilderHeader</header>".to_owned(),
        )]),
        &loader,
        &mut budget,
        &ThemeUrlPolicy::default(),
        &RenderFormattingConfig::default(),
    )
    .unwrap();
    assert!(
        preview.contains("<header>BuilderHeader</header>"),
        "{preview}"
    );
    assert!(
        preview.contains("<span class=\"badge\">Road</span>"),
        "{preview}"
    );
}

#[test]
fn block_anti_editor_xss_and_safe_utilities_enforced() {
    let mut block_env = trusted_block_environment_core();
    block_env
        .add_template("raw_safe", "{{ val | safe }}")
        .unwrap();
    assert!(
        block_env
            .get_template("raw_safe")
            .unwrap()
            .render(minijinja::context! { val => "<b>x</b>" })
            .is_err()
    );

    let schema: opendash_core::block_schema::BlockSchema =
        serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "id": "demo/xss",
            "title": "XSS",
            "category": "content",
            "render": "render.html",
            "fields": [
                { "type": "text", "key": "title", "label": "Title" }
            ]
        }))
        .unwrap();

    for bad in [
        "<div>{{ title | safe }}</div>",
        "<a href=\"{{ title }}\">x</a>",
        "<div onclick=\"{{ title }}\">x</div>",
    ] {
        assert!(
            validate_block_template_csec("demo/xss", bad, &schema).is_err(),
            "expected block XSS rejection for: {bad}"
        );
    }

    let no_policy_tpl = r#"{% macro pill(txt) %}<span>{{ txt }}</span>{% endmacro %}{{ pill(title | split(',') | first) }}<div data-json="{{ title | tojson_attr }}">{{ theme_options.brand_name }}</div>"#;
    assert!(validate_block_template_csec("demo/xss", no_policy_tpl, &schema).is_err());

    let brand_policy = ThemeUrlPolicy::from_option_specs(
        &[opendash_core::field_schema::FieldSpec {
            key: "brand_name".to_owned(),
            label: "Brand Name".to_owned(),
            field_type: opendash_core::field_schema::FieldType::Text,
            public: true,
            ..Default::default()
        }],
        std::collections::BTreeSet::new(),
    );
    validate_block_template_csec_with_policy(
        "demo/xss",
        no_policy_tpl,
        &schema,
        false,
        Some(&brand_policy),
    )
    .unwrap();
    let ok_tpl = no_policy_tpl;
    let fmt_cfg = RenderFormattingConfig::default();
    let props = BTreeMap::from([(
        "title".to_owned(),
        serde_json::json!("<script>alert(1)</script>,rest"),
    )]);
    let merged_opts = BTreeMap::from([("brand_name".to_owned(), serde_json::json!("HondaClub"))]);
    let mut budget = RenderBudget::new();
    let out = render_block_csec_with_inputs(
        "demo/xss",
        ok_tpl,
        BlockRenderInputs {
            part_context: None,
            hydrated_props: &props,
            local_richtext_nonces: None,
            merged_options: Some(&merged_opts),
            site_options: None,
            menus: None,
            children_html: None,
            children_meta: None,
            parent_ctx: None,
            is_preview: false,
            fmt_cfg: &fmt_cfg,
            loop_context: None,
        },
        &mut budget,
    )
    .unwrap();
    assert!(!out.contains("<script>alert(1)</script>"), "{out}");
    assert!(out.contains("HondaClub"), "{out}");
}
