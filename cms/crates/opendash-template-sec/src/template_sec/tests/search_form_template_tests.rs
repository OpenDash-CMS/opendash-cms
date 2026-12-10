use super::*;

fn compile_theme(source: &str) -> Result<CompiledTemplateComposition, &'static str> {
    validate_and_compile_template_composition_with_theme_urls(
        "search_theme_test",
        source,
        &BTreeMap::new(),
        TemplateContentKind::NonEntry,
        &ThemeUrlPolicy::default(),
    )
}

#[test]
fn bounded_get_search_form_in_theme_compiles_and_renders() {
    let source = r#"<search><form method="get" action="{{ locale.search_url }}" role="search"><input type="search" name="s" value="{{ search.query }}" maxlength="200"><select name="type"><option value="">All</option>{% for facet in search.facets %}<option value="{{ facet.slug }}">{{ facet.label }}</option>{% endfor %}</select><button type="submit">{{ od_icon('search', 'w-4 h-4') }}</button></form></search>"#;
    let compiled = compile_theme(source).unwrap();
    let rendered = compiled
        .render(
            minijinja::context! {
                locale => minijinja::context! {
                    home_url => "/vi",
                    search_url => "/vi",
                },
                search => minijinja::context! {
                    query => "rust fts5",
                    action_url => "/vi",
                    facets => vec![minijinja::context! { slug => "post", label => "Posts" }],
                },
            },
            None,
        )
        .unwrap();
    assert!(rendered.contains(r#"<form method="get" action="&#x2f;vi" role="search">"#));
    assert!(rendered.contains(r#"<option value="post">Posts</option>"#));
    assert!(rendered.contains(r#"value="rust fts5""#));
}

#[test]
fn theme_search_form_rejects_unsafe_methods_actions_inputs_and_nesting() {
    for bad in [
        r#"<form method="get" action="/">{{ od_content() }}</form>"#,
        r#"<form method="get" action="/">{{ invalid_syntax"#,
    ] {
        assert!(compile_theme(bad).is_err(), "expected err for: {bad}");
    }
    for trusted_good in [
        r#"<form method="post" action="/contact"><input type="email" name="email" required><input type="date" name="day"><button type="submit">Send</button></form>"#,
        r#"<form method="post" action="/newsletter"><input type="tel" name="phone"></form>"#,
        r#"<form method="get" action="{{ entry.url }}"></form>"#,
    ] {
        assert!(
            compile_theme(trusted_good).is_ok(),
            "expected trusted theme form ok for: {trusted_good}"
        );
    }
}

#[test]
fn extension_and_block_search_form_validators() {
    let form_src = r#"<form method="get" action="/"><input type="search" name="s"></form>"#;
    let schema: opendash_core::block_schema::BlockSchema =
        serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "id": "search/test",
            "title": "Search test",
            "category": "content",
            "render": "render.html",
            "fields": [{ "type": "text", "key": "q", "label": "Q" }]
        }))
        .unwrap();
    assert!(validate_block_template_trusted("search/test", form_src, &schema).is_ok());
    assert!(
        validate_block_template_trusted(
            "search/test",
            r#"<form method="post" action="/contact"><input type="email" name="email"><input type="date" name="day"></form>"#,
            &schema
        )
        .is_ok()
    );
    assert!(validate_html_and_css_context(form_src, true, false, false).is_err());
    assert!(validate_html_and_css_context(form_src, true, false, true).is_ok());
    assert!(
        validate_html_and_css_context(
            r#"<form method="post" action="/"></form>"#,
            true,
            false,
            true
        )
        .is_err()
    );
    assert!(
        validate_html_and_css_context(r#"<form action="/api/x"></form>"#, true, false, true)
            .is_err()
    );
    assert!(
        validate_html_and_css_context(
            r#"<form method="post" action="/contact"><input type="email" name="email"></form>"#,
            true,
            true,
            false
        )
        .is_ok()
    );
}
