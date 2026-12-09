use super::*;

#[test]
fn trusted_graph_preserves_optional_link_condition_semantics() {
    let html = render_preview_template_fragment_with_theme_urls_and_config(
        "optional-link",
        "<p>{% if options.hero_primary.url %}Present{% else %}No link{% endif %}</p>",
        json_to_safe_value(&serde_json::json!({"options":{"hero_primary":null}})),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &mut PreviewCompositionBudget::new(),
        &ThemeUrlPolicy::default(),
        &RenderFormattingConfig::default(),
    )
    .unwrap();
    assert_eq!(html, "<p>No link</p>");
}

#[test]
fn repeated_opaque_boundaries_charge_each_child_and_only_the_actual_shell() {
    let child = "<p>Opaque child</p>".to_owned();
    let mut budget = PreviewCompositionBudget::new();
    budget.html_bytes_used = 2 * child.len();
    let trusted = BTreeMap::from([("item".to_owned(), child.clone())]);
    let result = render_preview_template_fragment_with_theme_urls_and_config(
        "parts",
        "<div>{{ od_part(\"item\") }}{{ od_part(\"item\") }}</div>",
        json_to_safe_value(&serde_json::json!({})),
        &BTreeMap::new(),
        &trusted,
        &mut budget,
        &ThemeUrlPolicy::default(),
        &RenderFormattingConfig::default(),
    )
    .unwrap();
    assert_eq!(result, format!("<div>{child}{child}</div>"));
    assert_eq!(budget.html_bytes_used, result.len());
}

#[test]
fn prepared_full_root_accepts_opaque_main_and_part_boundaries() {
    let mut budget = PreviewCompositionBudget::new();
    let trusted = BTreeMap::from([
        ("main".into(), "<p>Main</p>".into()),
        ("header".into(), "<header>Header</header>".into()),
    ]);
    let source = r#"<!doctype html><html><head><meta charset="utf-8"></head><body>{{ od_part("header") }}<main>{{ od_part("main") }}</main></body></html>"#;
    let html = render_preview_template_fragment_with_theme_urls_and_config(
        "root",
        source,
        json_to_safe_value(&serde_json::json!({})),
        &BTreeMap::new(),
        &trusted,
        &mut budget,
        &ThemeUrlPolicy::default(),
        &RenderFormattingConfig::default(),
    )
    .unwrap();
    assert!(html.contains("<body><header>Header</header><main><p>Main</p></main></body>"));
    assert_eq!(html.matches("<!doctype").count(), 1);
}
