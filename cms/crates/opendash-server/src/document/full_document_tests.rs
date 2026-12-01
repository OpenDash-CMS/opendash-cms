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
        prepare_full_document_source(&source().replace("<main>", "{{ od_footer() }}<main>"))
            .is_err()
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
fn theme_cannot_duplicate_core_seo_or_hide_conditional_integrations() {
    assert!(
        prepare_full_document_source(&source().replace("<head>", "<head><title>Duplicate</title>"))
            .is_err()
    );
    assert!(
        prepare_full_document_source(&source().replace(
            "{{ od_head() }}",
            "{% if site.title %}{{ od_head() }}{% endif %}"
        ))
        .is_err()
    );
    assert!(
        prepare_full_document_source(&source().replace(
            "<head>",
            "<head><link rel=\"canonical\" href=\"https://example.com\">"
        ))
        .is_err()
    );
}
