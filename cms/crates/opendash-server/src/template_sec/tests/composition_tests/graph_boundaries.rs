use super::*;

#[test]
fn repeated_opaque_boundaries_charge_each_child_and_only_the_actual_shell() {
    let child = "<p>Opaque child</p>".to_owned();
    let mut budget = PreviewCompositionBudget::new();
    budget.html_bytes_used = 2 * child.len();
    let trusted = BTreeMap::from([("item".to_owned(), child.clone())]);
    let result = render_preview_csec_fragment_with_theme_urls_and_config(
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
