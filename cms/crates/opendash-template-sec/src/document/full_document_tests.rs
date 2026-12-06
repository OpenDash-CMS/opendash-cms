use super::*;

fn source() -> &'static str {
    r##"<!doctype html><html lang="{{ locale.code }}" data-theme="starter"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="theme-color" content="#123456">{{ od_head() }}</head><body class="theme-layout" data-page="single"><main>{{ od_content() }}</main>{{ od_footer() }}</body></html>"##
}

#[test]
fn full_source_requires_one_envelope_and_correct_integration_positions() {
    assert!(prepare_full_document_source(source()).is_ok());
    assert!(prepare_full_document_source("<main>fragment</main>").is_err());
    assert!(prepare_full_document_source(&source().replace("{{ od_head() }}", "")).is_err());
    assert!(
        prepare_full_document_source(&source().replace("{{ od_footer() }}", "{{ od_head() }}"))
            .is_err()
    );
    assert!(
        prepare_full_document_source(&source().replace("</body>", "<body></body></body>")).is_err()
    );
    assert!(
        prepare_full_document_source(&source().replace(
            "<main>{{ od_content() }}</main>{{ od_footer() }}",
            "{{ od_footer() }}<main>{{ od_content() }}</main><script>afterFooter();</script>"
        ))
        .is_ok()
    );
}

#[test]
fn finalizer_preserves_authored_head_and_attributes_without_duplicate_shell() {
    let prepared = prepare_full_document_source(source()).unwrap();
    let rendered = prepared
        .replace("{{ locale.code }}", "vi")
        .replace("{{ od_content() }}", "<h1>Article</h1>");
    let result = finalize_full_document(
        &rendered,
        "<title>Article</title>",
        "<script src=\"/theme.js\"></script>",
        "en",
        "ltr",
        &["od-route-single"],
        DocumentNormalizeOptions {
            allow_trusted_theme_markup: true,
            allow_admin_media_preview: false,
        },
    )
    .unwrap();
    assert!(result.contains("<meta name=\"theme-color\" content=\"#123456\">"));
    assert!(result.contains("data-theme=\"starter\""));
    assert!(result.contains("data-page=\"single\""));
    assert!(result.contains("class=\"theme-layout od-route-single\""));
    assert!(result.contains("lang=\"en\""));
    assert_eq!(result.matches("<html").count(), 1);
    assert_eq!(result.matches("<title>").count(), 1);
    assert_eq!(result.matches("/theme.js").count(), 1);
    assert!(!result.contains(FULL_HEAD_MARKER));
}

#[test]
fn integration_markers_in_script_or_comment_text_do_not_count_as_head_slot() {
    let spoofed = source().replace(
        "{{ od_head() }}",
        "<script>const value = '{{ od_head() }}';</script>",
    );
    assert!(prepare_full_document_source(&spoofed).is_err());
    assert!(
        prepare_full_document_source(
            &source().replace("<main>", "<!-- OD_FULL_DOCUMENT_HEAD --><main>")
        )
        .is_err()
    );
}

#[test]
fn stylesheet_deduplication_keeps_the_authenticated_preview_media_policy() {
    let image = "<img src=\"/api/admin/media/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/file?v=2\" alt=\"Private preview\">";
    let rendered = prepare_full_document_source(source())
        .unwrap()
        .replace("{{ locale.code }}", "en")
        .replace("{{ od_content() }}", image);
    let options = DocumentNormalizeOptions {
        allow_trusted_theme_markup: true,
        allow_admin_media_preview: true,
    };
    let html = finalize_full_document(
        &rendered,
        "<title>Preview</title>",
        "",
        "en",
        "ltr",
        &[],
        options,
    )
    .unwrap();
    assert!(html.contains(image));
    assert!(
        finalize_full_document(
            &rendered,
            "<title>Public</title>",
            "",
            "en",
            "ltr",
            &[],
            DocumentNormalizeOptions {
                allow_admin_media_preview: false,
                ..options
            }
        )
        .is_err()
    );
}

#[test]
fn native_fallback_retains_core_produced_json_ld_integration() {
    let rendered = prepare_full_document_source(source())
        .unwrap()
        .replace("{{ locale.code }}", "en")
        .replace("{{ od_content() }}", "<p>Body</p>");
    let head =
        "<title>Entry</title><script type=\"application/ld+json\">{\"@type\":\"Article\"}</script>";
    let html = finalize_full_document(
        &rendered,
        head,
        "",
        "en",
        "ltr",
        &[],
        DocumentNormalizeOptions::default(),
    )
    .unwrap();
    assert!(html.contains(head));
}

#[test]
fn stylesheet_deduplication_preserves_distinct_media_and_inert_authored_links() {
    let print = "<link rel=\"stylesheet\" href=\"/same.css\" media=\"print\">";
    let screen = "<link rel=\"stylesheet\" href=\"/same.css\" media=\"screen\">";
    let alternate = "<link rel=\"alternate stylesheet\" href=\"/same.css\" title=\"Optional\">";
    let source = source().replace(
        "<head>",
        &format!("<head>{print}{screen}{alternate}{print}"),
    );
    let rendered = prepare_full_document_source(&source)
        .unwrap()
        .replace("{{ locale.code }}", "en")
        .replace("{{ od_content() }}", "<p>Body</p>");
    let active = "<link rel=\"stylesheet\" href=\"/same.css\">";
    let head = format!("<title>Entry</title>{active}");
    let html = finalize_full_document(
        &rendered,
        &head,
        "",
        "en",
        "ltr",
        &[],
        DocumentNormalizeOptions::default(),
    )
    .unwrap();
    for link in [print, screen, alternate, active] {
        assert_eq!(html.matches(link).count(), 1, "{html}");
    }
}

#[test]
fn theme_cannot_hide_conditional_integrations_while_untrusted_rejects_seo() {
    // Trusted themes may author custom <title> / canonical <link> in <head>.
    assert!(
        prepare_full_document_source(&source().replace("<head>", "<head><title>Custom</title>"))
            .is_ok()
    );
    assert!(
        prepare_full_document_source(&source().replace(
            "<head>",
            "<head><link rel=\"canonical\" href=\"https://example.com\">"
        ))
        .is_ok()
    );
    assert!(
        prepare_full_document_source(&source().replace(
            "{{ od_head() }}",
            "{% if site.title %}{{ od_head() }}{% endif %}"
        ))
        .is_err()
    );
    assert!(
        validate_shape(
            &source()
                .replace("<head>", "<head><title>Duplicate</title>")
                .replace("{{ od_head() }}", FULL_HEAD_MARKER)
                .replace("{{ od_footer() }}", FULL_FOOTER_MARKER)
                .replace("{{ locale.code }}", "en")
                .replace("{{ od_content() }}", "x"),
            true
        )
        .is_err()
    );
}

#[test]
fn prepare_full_document_for_template_defers_od_head_and_footer_for_extends_and_rejects_markers() {
    let child = r#"{% extends "layouts/base.html" %}{% block content %}<article>{{ od_content() }}</article>{% endblock %}"#;
    assert_eq!(
        prepare_full_document_source_for_template(child).unwrap(),
        child
    );
    let with_include = r#"{% include "partials/head.html" %}<body>{{ od_content() }}</body>"#;
    assert_eq!(
        prepare_full_document_source_for_template(with_include).unwrap(),
        with_include
    );
    assert!(
        prepare_full_document_source_for_template(&format!(
            "{{% extends \"b\" %}}{FULL_HEAD_MARKER}"
        ))
        .is_err()
    );
    assert!(
        prepare_full_document_source_for_template(&format!(
            "{{% include \"b\" %}}{FULL_FOOTER_MARKER}"
        ))
        .is_err()
    );
}
