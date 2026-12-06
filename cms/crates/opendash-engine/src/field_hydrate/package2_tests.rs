use super::*;

#[test]
fn classic_body_preview_keeps_large_richtext_and_private_image_urls() {
    let spec: FieldSpec =
        serde_json::from_value(json!({"type":"richtext", "key":"body", "label":"Body"})).unwrap();
    let id = "a".repeat(64);
    let raw = Value::String(format!(
        "<p>{}</p><img src=\"/media/{id}/file\">",
        "x".repeat(40 * 1024)
    ));
    let media = BTreeMap::new();
    let entries = BTreeMap::new();
    let terms = BTreeMap::new();
    let ctx = HydrationContext {
        media: &media,
        entries: &entries,
        terms: &terms,
        is_preview: true,
        tag_media_provenance: false,
        allow_unfiltered_html: false,
    };
    let visibility = HydrationVisibility::ContentPublic {
        max_view_role: opendash_core::content::FieldRole::Editor,
    };
    let root =
        hydrate_field_value_with_richtext(&spec, Some(&raw), &ctx, None, visibility, None, None)
            .unwrap();
    let html = root.as_str().unwrap();
    assert!(html.len() > 40 * 1024);
    assert!(html.contains(&format!("/api/admin/media/{id}/file")));
    assert!(
        hydrate_field_value_with_richtext(
            &spec,
            Some(&raw),
            &ctx,
            None,
            visibility,
            None,
            Some("nested")
        )
        .is_ok()
    );
    let oversized = Value::String(format!("<p>{}</p>", "x".repeat(4 * 1024 * 1024 + 64)));
    assert!(
        hydrate_field_value_with_richtext(
            &spec,
            Some(&oversized),
            &ctx,
            None,
            visibility,
            None,
            Some("nested")
        )
        .is_err()
    );
}
