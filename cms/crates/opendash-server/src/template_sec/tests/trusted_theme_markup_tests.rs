use super::*;

fn theme(source: &str) -> Result<CompiledCsecComposition, &'static str> {
    validate_and_compile_csec_composition(
        "trusted_markup",
        source,
        &BTreeMap::new(),
        CsecContentKind::NonEntry,
    )
}

fn block_schema() -> opendash_core::block_schema::BlockSchema {
    serde_json::from_value(serde_json::json!({
        "schema_version": 1,
        "id": "trusted/markup",
        "title": "Trusted markup",
        "category": "content",
        "render": "render.html",
        "fields": [{ "type": "text", "key": "label", "label": "Label" }]
    }))
    .unwrap()
}

#[test]
fn trusted_theme_svg_scripts_events_and_raw_text_survive_compile_and_render() {
    let source = r##"<main onclick="this.dataset.clicked='1'"><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 20 20"><title>Icon</title><use xlink:href="#symbol"/></svg><script>if (window.innerWidth < 768 && 3 > 1) { document.body.dataset.mobile = '1'; }</script></main>"##;
    let compiled = theme(source).unwrap();
    let output = compiled.render(Value::UNDEFINED, None).unwrap();
    assert_eq!(output, source);

    let nested =
        r#"<svg xmlns="http://www.w3.org/2000/svg"><svg><title>Nested</title></svg></svg>"#;
    assert_eq!(
        theme(nested)
            .unwrap()
            .render(Value::UNDEFINED, None)
            .unwrap(),
        nested
    );
}

#[test]
fn legacy_render_and_validation_stay_strict() {
    for source in [
        "<svg><title>Icon</title></svg>",
        "<script>const a = 1 < 2;</script>",
        "<button onclick=\"go()\">Click</button>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
    ] {
        assert!(
            validate_template_csec("legacy", source).is_err(),
            "{source}"
        );
        assert!(
            render_csec("legacy", source, Value::UNDEFINED).is_err(),
            "{source}"
        );
    }
}

#[test]
fn trusted_theme_allows_author_js_and_rejects_breakouts_or_syntax_errors() {
    for bad in [
        "<style>.a{color:red}</style >",
        "<style>.a{color:red}",
        "<p>{{ unclosed",
    ] {
        assert!(theme(bad).is_err(), "accepted unsafe template: {bad}");
    }
    for good in [
        r#"<button onclick="{{ entry.title }}">Click</button>"#,
        r#"<button onclick="{% if active %}go(){% endif %}">Click</button>"#,
        r#"<svg onload="{{ title }}"></svg>"#,
        "<script>\n<!--\n/*<script>*/\n// </script>\n{{ entry.title }}\n<!-- </script> -->",
        r#"<script>const value = {{ entry.title | tojson }};</script>"#,
        r#"<script>{% if cond %}console.log(1);{% endif %}</script>"#,
    ] {
        assert!(theme(good).is_ok(), "expected ok for: {good}");
    }
}

#[test]
fn block_template_allows_static_js_svg_but_rejects_dynamic_handlers_and_scripts() {
    let schema = block_schema();
    let source = r#"<button onclick="this.dataset.ok='1'">{{ label }}</button><svg xmlns="http://www.w3.org/2000/svg"><title>OK</title></svg><script>if (1 < 2 && 3 > 2) { document.body.dataset.ok = '1'; }</script>"#;
    validate_block_template_csec("trusted/markup", source, &schema).unwrap();
    let mut budget = RenderBudget::new();
    let props = BTreeMap::from([("label".to_owned(), serde_json::json!("<safe>"))]);
    let fmt_cfg = RenderFormattingConfig::default();
    let rendered = render_block_csec_with_inputs(
        "trusted/markup",
        source,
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
            query_bridge: None,
        },
        &mut budget,
    )
    .unwrap();
    assert!(rendered.contains("onclick=\"this.dataset.ok='1'\""));
    assert!(rendered.contains("&lt;safe&gt;"));
    assert!(rendered.contains("if (1 < 2 && 3 > 2)"));

    for source in [
        r#"<button onclick="{{ label }}">Click</button>"#,
        r#"<button onclick="{% if label %}go(){% endif %}">Click</button>"#,
        "<script>\n<!--\n/*<script>*/\n// </script>\n{{ label }}\n<!-- </script> -->",
        "<svg><script><![CDATA[// </script>\n{{ label }}\n//<!-- ]]> </script> --> </svg>",
        r#"<script/>"#,
        r#"</script>"#,
    ] {
        assert!(
            validate_block_template_csec("trusted/markup", source, &schema).is_err(),
            "accepted unsafe block: {source}"
        );
    }
}

#[test]
fn icon_nonce_replacement_never_inserts_svg_in_script_rawtext() {
    let nonce = "OD_ICON_0123456789abcdef0123456789abcdef";
    let table = IconNonceTable::from_test_entries(vec![(nonce.to_owned(), "<svg/>".to_owned())]);
    let source = format!("<script>if (1 < 2 && 3 > 1) {{ console.log('{nonce}'); }}</script>");
    assert!(table.substitute_into_document(source).is_err());
}

#[test]
fn loader_inheritance_supports_od_head_and_footer_and_trusted_block_and_css_validators() {
    let loader = BTreeMap::from([(
        "layouts/base.html".to_owned(),
        "<!doctype html><html><head>{{ od_head() }}</head><body>{% block main %}{% endblock %}{{ od_footer() }}<script>after();</script></body></html>".to_owned(),
    )]);
    let child = r#"{% extends "layouts/base.html" %}{% block main %}<main>{{ od_content() }}</main>{% endblock %}"#;
    let compiled = validate_and_compile_csec_composition_with_loader(
        "single.html",
        child,
        &BTreeMap::new(),
        &loader,
        CsecContentKind::Entry,
        &ThemeUrlPolicy::default(),
        false,
    )
    .unwrap();
    let rendered = compiled
        .render(Value::UNDEFINED, Some("<p>Post</p>"))
        .unwrap();
    assert!(rendered.contains(composition::FULL_HEAD_MARKER));
    assert!(rendered.contains(composition::FULL_FOOTER_MARKER));
    assert!(rendered.contains("<main><p>Post</p></main>"));

    let schema = block_schema();
    assert!(
        validate_block_template_trusted(
            "trusted/card",
            r#"<div onclick="{{ label }}"><style>@import url("https://cdn.example/a.css");</style>{{ label | safe }}</div>"#,
            &schema,
        )
        .is_ok()
    );
    assert!(validate_block_template_trusted("trusted/bad", "{{ unclosed", &schema).is_err());
    assert!(
        validate_block_template_trusted(
            "trusted/forged",
            "<div>OD_RICHTEXT_0123456789abcdef0123456789abcdef</div>",
            &schema,
        )
        .is_err()
    );
    assert!(
        validate_trusted_css_breakout_only(
            r#"@import url("https://fonts.example/css"); body{color:red}"#
        )
        .is_ok()
    );
    assert!(validate_trusted_css_breakout_only("body{}</style >").is_err());
    assert!(validate_trusted_css_breakout_only("body{content:'\0'}").is_err());
}

#[test]
fn trusted_theme_block_include_helpers_and_transitive_guards() {
    let schema: opendash_core::block_schema::BlockSchema =
        serde_json::from_value(serde_json::json!({
            "id": "theme/card",
            "title": "Theme Card",
            "category": "content",
            "render": "render.html",
            "supports_children": false,
            "fields": [
                { "type": "text", "key": "badge_text", "label": "Badge" },
                { "type": "text", "key": "chip_label", "label": "Chip" }
            ]
        }))
        .unwrap();

    let loader = BTreeMap::from([
        (
            "blocks/card/_item.html".to_owned(),
            r#"<span class="badge">{{ badge_text }}</span>"#.to_owned(),
        ),
        (
            "partials/chip.html".to_owned(),
            r#"<em data-chip="{{ chip_label }}">{{ chip_label }}</em>"#.to_owned(),
        ),
    ]);
    let policy = ThemeUrlPolicy::default().with_block_loader_templates(loader);
    let source = r#"<div class="card">{% include "blocks/card/_item.html" %}{% include "partials/chip.html" %}</div>"#;

    validate_block_template_trusted_with_policy(
        "theme/card",
        source,
        &schema,
        false,
        Some(&policy),
    )
    .expect("theme block including helper and theme partial must pass");

    let base_env = compile_block_template_base_env_with_loader("theme/card", source, Some(&policy))
        .expect("compile theme block with loader");
    let props = BTreeMap::from([
        ("badge_text".to_owned(), serde_json::json!("Hot")),
        ("chip_label".to_owned(), serde_json::json!("New")),
    ]);
    let fmt_cfg = RenderFormattingConfig::default();
    let mut budget = RenderBudget::new();
    let html = render_block_csec_compiled(
        "theme/card",
        &base_env,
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
            query_bridge: None,
        },
        &mut budget,
    )
    .expect("render compiled block with helper");
    assert!(html.contains(r#"<span class="badge">Hot</span>"#), "{html}");
    assert!(html.contains(r#"<em data-chip="New">New</em>"#), "{html}");

    // Transitive spoofed internal marker in helper must fail.
    let spoof_policy = ThemeUrlPolicy::default().with_block_loader_templates(BTreeMap::from([(
        "blocks/card/_item.html".to_owned(),
        "<span>OD_RICHTEXT_0123456789abcdef0123456789abcdef</span>".to_owned(),
    )]));
    assert!(
        validate_block_template_trusted_with_policy(
            "theme/card",
            r#"{% include "blocks/card/_item.html" %}"#,
            &schema,
            false,
            Some(&spoof_policy),
        )
        .is_err()
    );

    // Transitive </style> breakout in helper must fail.
    let style_policy = ThemeUrlPolicy::default().with_block_loader_templates(BTreeMap::from([(
        "blocks/card/_item.html".to_owned(),
        "<style>.x{color:red}</style></style><script>1</script>".to_owned(),
    )]));
    assert!(
        validate_block_template_trusted_with_policy(
            "theme/card",
            r#"{% include "blocks/card/_item.html" %}"#,
            &schema,
            false,
            Some(&style_policy),
        )
        .is_err()
    );

    // Transitive children_html when supports_children == false must fail.
    let child_policy = ThemeUrlPolicy::default().with_block_loader_templates(BTreeMap::from([(
        "blocks/card/_item.html".to_owned(),
        "<div>{{ children_html | safe }}</div>".to_owned(),
    )]));
    assert!(
        validate_block_template_trusted_with_policy(
            "theme/card",
            r#"{% include "blocks/card/_item.html" %}"#,
            &schema,
            false,
            Some(&child_policy),
        )
        .is_err()
    );

    // Missing include target must fail fail-closed.
    assert!(
        validate_block_template_trusted_with_policy(
            "theme/card",
            r#"{% include "blocks/card/_missing.html" %}"#,
            &schema,
            false,
            Some(&policy),
        )
        .is_err()
    );
}

#[test]
fn block_template_cache_isolates_plugin_and_user_from_theme_trusted_loader() {
    use opendash_core::registry::ResourceOwner;

    let schema: opendash_core::block_schema::BlockSchema =
        serde_json::from_value(serde_json::json!({
            "id": "shared/box",
            "title": "Box",
            "category": "content",
            "render": "render.html",
            "fields": []
        }))
        .unwrap();
    let policy = ThemeUrlPolicy::default().with_block_loader_templates(BTreeMap::from([(
        "partials/chip.html".to_owned(),
        "<span>chip</span>".to_owned(),
    )]));
    let cache = crate::page::BlockTemplateCache::new();
    let script_source = "<section><script>window.__demo=1;</script></section>";

    // Theme owner trusts inline <script>, whereas Plugin & User stay fail-closed on csec.
    assert!(
        cache
            .get_or_validate_for_owner(
                &ResourceOwner::Theme("alpha".into()),
                "shared/box",
                &schema,
                script_source,
                false,
                Some(&policy),
            )
            .is_ok()
    );
    assert!(
        cache
            .get_or_validate_for_owner(
                &ResourceOwner::Plugin("shop".into()),
                "shared/box",
                &schema,
                script_source,
                false,
                Some(&policy),
            )
            .is_err()
    );
    assert!(
        cache
            .get_or_validate_for_owner(
                &ResourceOwner::User,
                "shared/box",
                &schema,
                script_source,
                false,
                Some(&policy),
            )
            .is_err()
    );

    // Even a benign partial include must not grant ThemeUrlPolicy loader to Plugin or User.
    let include_source = r#"<section>{% include "partials/chip.html" %}</section>"#;
    assert!(
        cache
            .get_or_validate_for_owner(
                &ResourceOwner::Theme("alpha".into()),
                "shared/include-box",
                &schema,
                include_source,
                false,
                Some(&policy),
            )
            .is_ok()
    );
    assert!(
        cache
            .get_or_validate_for_owner(
                &ResourceOwner::Plugin("shop".into()),
                "shared/include-box",
                &schema,
                include_source,
                false,
                Some(&policy),
            )
            .is_err()
    );
    assert!(
        cache
            .get_or_validate_for_owner(
                &ResourceOwner::User,
                "shared/include-box",
                &schema,
                include_source,
                false,
                Some(&policy),
            )
            .is_err()
    );
}
