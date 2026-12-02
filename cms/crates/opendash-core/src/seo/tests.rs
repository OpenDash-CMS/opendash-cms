use super::*;
use crate::{content::PatchField, revisions::CanonicalRevisionSeo};
use serde_json::json;
use std::collections::BTreeMap;
#[test]
fn sparse_fields_distinguish_missing_null_and_false() {
    let omitted: SeoMetadataPatch = serde_json::from_value(json!({})).unwrap();
    assert!(omitted.title.is_omitted());
    assert!(omitted.robots.is_omitted());
    let patch: SeoMetadataPatch =
        serde_json::from_value(json!({"title":null,"noindex":false,"focus_keywords":[]})).unwrap();
    assert!(matches!(patch.title, PatchField::Clear));
    assert!(matches!(patch.noindex, PatchField::Set(false)));
    assert!(matches!(patch.focus_keywords,PatchField::Set(v) if v.is_empty()));
    assert!(serde_json::from_value::<SeoMetadataPatch>(json!({"body":"not permitted"})).is_err());
    assert!(serde_json::from_value::<RobotsPolicy>(json!({"nofollow":null})).is_err());
}
#[test]
fn keywords_preserve_vietnamese_and_have_real_budgets() {
    assert_eq!(
        validate_keywords(&[
            "  thiết   kế CMS ".into(),
            "THIẾT KẾ CMS".into(),
            "thiet ke CMS".into()
        ])
        .unwrap(),
        vec!["thiết kế CMS", "thiet ke CMS"]
    );
    assert!(validate_keywords(&vec!["x".into(); 6]).is_err());
    assert!(validate_keywords(&["x".repeat(81)]).is_err());
}
#[test]
fn templates_are_literal_bounded_and_scope_checked() {
    let values = BTreeMap::from([
        ("title".into(), "{site_name}".into()),
        ("site_name".into(), "Site".into()),
    ]);
    assert_eq!(
        expand_template("{title} — {site_name}", "cpt_single", &values, 120)
            .unwrap()
            .0,
        "{site_name} — Site"
    );
    for bad in ["{unknown}", "{title", "{{title}}", "<b>{title}</b>"] {
        assert!(validate_template(bad, "site").is_err());
    }
    assert!(validate_template("{term_name}", "site").is_err());
    assert!(validate_template("{term_name}", "taxonomy").is_ok());
    let (text, truncated) = expand_template(&"á".repeat(200), "site", &values, 120).unwrap();
    assert_eq!(text.chars().count(), 120);
    assert!(truncated);
}
#[test]
fn restrictive_robots_cannot_be_disabled_by_a_later_false_flag() {
    let a: RobotsPolicy =
        serde_json::from_value(json!({"noindex":true,"nofollow":true,"max_image_preview":"none"}))
            .unwrap();
    let b: RobotsPolicy = serde_json::from_value(
        json!({"noindex":false,"nofollow":false,"max_image_preview":"large","nosnippet":true}),
    )
    .unwrap();
    let merged = merge_robots(&[a, b]);
    assert_eq!(
        render_robots(&merged, false, false),
        "noindex,nofollow,nosnippet,max-image-preview:none"
    );
}
#[test]
fn legacy_revision_json_bytes_do_not_gain_empty_keys() {
    let old = r#"{"title":"SEO","description":null,"og_image_id":null,"canonical_url":null,"noindex":false}"#;
    let revision: CanonicalRevisionSeo = serde_json::from_str(old).unwrap();
    assert_eq!(serde_json::to_string(&revision).unwrap(), old);
    assert_eq!(revision.robots, RobotsPolicy::default());
    assert!(revision.focus_keywords.is_empty());
    assert!(CanonicalRevisionSeo::default().into_normalized().is_none());
    let mut keywords = CanonicalRevisionSeo::default();
    keywords.focus_keywords = vec!["CMS".into()];
    assert!(keywords.into_normalized().is_some());
}
#[test]
fn vietnamese_phrase_analysis_does_not_strip_marks_or_run_scripts() {
    let mut document = SeoAnalysisDocument::default();
    html(
        &mut document,
        "<h2>CMS</h2><p>THIẾT KẾ CMS</p><script>for(;;){secret()}</script><a href='/guide'>Guide</a><img src='/decorative.png' alt=''>",
        "/values/body",
    );
    assert!(!document.text.contains("secret"));
    assert_eq!(document.images[0].alt.as_deref(), Some(""));
    let input = SeoAnalysisInput {
        title: "Thiết kế CMS".into(),
        description: Some("Tìm hiểu thiết kế CMS".into()),
        canonical_url: None,
        own_url: None,
        noindex: false,
        focus_keywords: vec!["thiết kế CMS".into()],
        document,
    };
    let result = analyze_seo(&input);
    assert_eq!(
        result
            .findings
            .iter()
            .find(|f| f.rule_id == "keyword_content")
            .unwrap()
            .status,
        "pass"
    );
    assert_eq!(
        result
            .findings
            .iter()
            .find(|f| f.rule_id == "image_alt")
            .unwrap()
            .status,
        "pass"
    );
    assert_eq!(
        result
            .findings
            .iter()
            .find(|f| f.rule_id == "main_heading")
            .unwrap()
            .status,
        "unknown"
    );
    assert!(serde_json::to_value(result).unwrap().get("score").is_none());
}
