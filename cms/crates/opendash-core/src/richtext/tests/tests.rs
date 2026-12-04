use super::*;

#[test]
fn sanitizes_basic_allowlist_and_adds_rel() {
    let out = sanitize_richtext(
        r#"<p class="x" onclick="evil()">Hello <strong>World</strong> and <a href="https://example.com/path?a=1&b=2" target="_blank">Link</a></p>"#,
    )
    .unwrap();
    assert_eq!(
        out,
        r#"<p class="x">Hello <strong>World</strong> and <a href="https://example.com/path?a=1&amp;b=2" rel="noopener noreferrer">Link</a></p>"#
    );
    // Idempotent under second sanitize pass
    assert_eq!(sanitize_richtext(&out).unwrap(), out);
}

#[test]
fn blocks_url_entity_smuggling_and_duplicate_href() {
    let cases = [
        r#"<a href="java&#x09;script:alert(1)">bad</a>"#,
        r#"<a href="java&#10;script:alert(1)">bad</a>"#,
        r#"<a href="&#106;&#97;vascript:alert(1)">bad</a>"#,
        r#"<a href="&#0000106avascript:alert(1)">bad</a>"#,
        r#"<a href="javascript&colon;alert(1)">bad</a>"#,
        r#"<a href="java&#0;script:alert(1)">bad</a>"#,
        r#"<a href="data:text/html,<script>alert(1)</script>">bad</a>"#,
        r#"<a href="vbscript:msgbox(1)">bad</a>"#,
        r#"<a href="//evil.com/phish">bad</a>"#,
        r#"<a href="/foo/../secret">bad</a>"#,
        r#"<a href="https://safe.com" href="javascript:alert(1)">bad</a>"#,
    ];
    for raw in cases {
        assert_eq!(sanitize_richtext(raw).unwrap(), "bad", "failed on {raw}");
    }
}

#[test]
fn forbids_nested_anchors_and_balances_misnested_tags() {
    let nested = sanitize_richtext(
        r#"<a href="https://a.example">outer <a href="https://b.example">inner</a></a>"#,
    )
    .unwrap();
    assert_eq!(
        nested,
        r#"<a href="https://a.example" rel="noopener noreferrer">outer inner</a>"#
    );

    let balanced = sanitize_richtext("<b><i>bolditalic</b> tail</i>").unwrap();
    assert_eq!(balanced, "<b><i>bolditalic</i></b> tail");
}

#[test]
fn strips_rawtext_rcdata_foreign_and_html5_comments() {
    assert_eq!(
        sanitize_richtext("<p>ok</p><script>alert(1)</script><style>body{}</style>").unwrap(),
        "<p>ok</p>"
    );
    assert_eq!(
        sanitize_richtext("<title><img src=x onerror=1></title><p>hi</p>").unwrap(),
        "<p>hi</p>"
    );
    assert_eq!(
        sanitize_richtext("<textarea>bad</textarea><xmp>bad</xmp><noembed>bad</noembed><noframes>bad</noframes><p>fine</p>").unwrap(),
        "<p>fine</p>"
    );
    assert_eq!(
        sanitize_richtext("<p>a</p><plaintext><b>ignored forever</b>").unwrap(),
        "<p>a</p>"
    );
    assert_eq!(
        sanitize_richtext(
            "<iframe src='x'>sub</iframe><object>obj</object><embed src='y'><span>kept</span>"
        )
        .unwrap(),
        "<span>kept</span>"
    );
    assert_eq!(
        sanitize_richtext(
            "<svg><svg></svg><script>alert(1)</script></svg><math><mtext>x</mtext></math><b>ok</b>"
        )
        .unwrap(),
        "<b>ok</b>"
    );
    assert_eq!(sanitize_richtext("<!--><b>ok</b>").unwrap(), "<b>ok</b>");
    assert_eq!(sanitize_richtext("<!---><p>x</p>").unwrap(), "<p>x</p>");
    assert_eq!(
        sanitize_richtext("<!-- hide --!><p>ok</p>").unwrap(),
        "<p>ok</p>"
    );
}

#[test]
fn enforces_depth_cap_null_and_byte_limits() {
    assert!(sanitize_richtext("abc\0def").is_err());

    let too_big = "a".repeat(MAX_RICHTEXT_INPUT_BYTES + 1);
    assert!(sanitize_richtext(&too_big).is_err());

    // Raw & expands to &amp; (5x), exceeding 4 MiB output limit even under 4 MiB input.
    let amplifies = "&".repeat(MAX_RICHTEXT_OUTPUT_BYTES / 4);
    assert!(sanitize_richtext(&amplifies).is_err());

    let deep_open = "<b>".repeat(MAX_RICHTEXT_DEPTH + 4);
    let deep_close = "</b>".repeat(MAX_RICHTEXT_DEPTH + 4);
    let out = sanitize_richtext(&format!("{deep_open}hi{deep_close}")).unwrap();
    assert_eq!(
        out,
        format!(
            "{}hi{}",
            "<b>".repeat(MAX_RICHTEXT_DEPTH),
            "</b>".repeat(MAX_RICHTEXT_DEPTH)
        )
    );
}

#[test]
fn strips_richtext_to_plain_cleanly() {
    assert_eq!(
        strip_richtext_to_plain(
            "<p>Xin   chào</p><script>evil()</script><style>.x{display:none}</style><!-- bí mật --><p><b>OpenDash</b>&nbsp;Studio &amp; CMS</p>"
        ),
        "Xin chào OpenDash Studio & CMS"
    );
    assert_eq!(
        strip_richtext_to_plain("<p>1 < 2 it's ok</p><!-- unclosed secret"),
        "1 < 2 it's ok"
    );
    assert_eq!(
        strip_richtext_to_plain("<p>Giữ nguyên</p><script>unclosed"),
        "Giữ nguyên"
    );
    assert_eq!(
        strip_richtext_to_plain("&amp;lt;script&amp;gt;"),
        "&lt;script&gt;"
    );
}

#[test]
fn normalizes_internal_images_and_extracts_only_sanitized_refs() {
    let id = "a".repeat(64);
    for path in [
        format!("/media/{id}"),
        format!("/media/{id}/thumbnail"),
        format!("/api/admin/media/{id}/file"),
    ] {
        let raw = format!(r#"<img src="{path}" alt="A &amp; B" onerror="evil()">"#);
        let clean =
            format!(r#"<img src="/media/{id}/file" data-od-media-id="{id}" alt="A &amp; B">"#);
        assert_eq!(sanitize_richtext(&raw).unwrap(), clean);
        assert_eq!(sanitize_richtext(&clean).unwrap(), clean);
        assert_eq!(
            extract_richtext_media_ids_with_limits(&raw, 65536, 32768).unwrap(),
            std::collections::BTreeSet::from([id.clone()])
        );
    }
    for raw in [
        format!(r#"<img src="https://evil.test/{id}">"#),
        format!(
            r#"<img src="/media/{id}/file" data-od-media-id="{}">"#,
            "b".repeat(64)
        ),
        format!(r#"<img src="/media/{id}/file" src="/media/{id}/file">"#),
    ] {
        assert_eq!(sanitize_richtext(&raw).unwrap(), "");
    }
}

#[test]
fn preserves_editor_structures_and_safe_semantic_layout() {
    let raw = "<h2 class='x' onclick='evil()'>Title</h2><h3>Sub</h3><h4>Small</h4><s>x</s><del>y</del><pre><code>a &lt; b</code></pre><hr><table><thead><tr><th scope='col'>A</th></tr></thead><tbody><tr><td style='color:red'>B</td></tr></tbody></table><section class='card' data-id='42' aria-label='Card'><details open><summary>More</summary><p>Inside</p></details></section>";
    let clean = sanitize_richtext(raw).unwrap();
    assert!(clean.contains(r#"<h2 class="x">Title</h2>"#));
    assert!(clean.contains("<pre><code>a &lt; b</code></pre><hr><table>"));
    assert!(clean.contains(r#"<section class="card" data-id="42" aria-label="Card"><details open><summary>More</summary><p>Inside</p></details></section>"#));
    assert!(!clean.contains("style="));
    assert!(!clean.contains("onclick="));
    assert_eq!(sanitize_richtext(&clean).unwrap(), clean);
    assert_eq!(
        strip_richtext_to_plain("<table><tr><td>A</td><td>B</td></tr></table><pre>C</pre>"),
        "A B C"
    );
}

#[test]
fn nested_richtext_refs_respect_public_field_acl() {
    use crate::field_schema::{FieldSpec, collect_media_ids, collect_public_media_ids};
    use serde_json::json;
    use std::collections::BTreeMap;
    let id = "a".repeat(64);
    let fields: Vec<FieldSpec> = serde_json::from_value(json!([
        {"type":"group", "key":"group", "label":"Group", "fields":[
            {"type":"richtext", "key":"body", "label":"Body"},
            {"type":"richtext", "key":"secret", "label":"Secret", "acl":{"public_exposure":"private"}}
        ]}
    ]))
    .unwrap();
    let hidden = "b".repeat(64);
    let values = BTreeMap::from([(
        "group".into(),
        json!({"body": format!("<img src=\"/media/{id}/file\">"), "secret": format!("<img src=\"/media/{hidden}/file\">")}),
    )]);
    assert!(
        collect_media_ids(&fields, &values)
            .image_ids
            .contains(&hidden)
    );
    let public = collect_public_media_ids(&fields, &values, false);
    assert!(public.image_ids.contains(&id));
    assert!(!public.image_ids.contains(&hidden));
}

#[test]
fn classic_body_accepts_large_4mib_and_unfiltered_rejects_internal_markers() {
    let raw = format!("<p>{}</p>", "x".repeat(40 * 1024));
    assert!(sanitize_richtext(&raw).is_ok());
    let overflow = "界".repeat(MAX_RICHTEXT_INPUT_BYTES / 2);
    assert!(sanitize_richtext(&overflow).is_err());

    assert!(
        validate_unfiltered_html(
            "<iframe src='https://youtube.com/embed/1'></iframe><button onclick='x()'>Go</button>",
            MAX_RICHTEXT_INPUT_BYTES,
            false
        )
        .is_ok()
    );
    assert!(validate_unfiltered_html("bad\0html", MAX_RICHTEXT_INPUT_BYTES, false).is_err());
    for marker in [
        "OD_CONTENT_SLOT_COMPILE_MARKER",
        "OD_CONTENT_abc",
        "OD_RICHTEXT_0123456789abcdef",
        "__OD_CHILDREN_NONCE_1",
        "OD_ICON_1",
        "OD_IMAGE_1",
        "OD_HOOK_1",
        "OD_PREVIEW_PART_1",
        "<!-- OD_FULL_DOCUMENT_HEAD -->",
        "<!-- OD_FULL_DOCUMENT_FOOTER -->",
        "<!-- opendash-head-end -->",
    ] {
        assert!(
            validate_unfiltered_html(marker, 1024, false).is_err(),
            "marker not rejected: {marker}"
        );
    }
    assert!(
        validate_unfiltered_html("<!-- od:core/text {\"id\":\"t1\"} -->", 1024, false).is_err()
    );
    assert!(validate_unfiltered_html("<!-- /od:core/text -->", 1024, false).is_err());
    assert!(validate_unfiltered_html("<!-- od:core/text {\"id\":\"t1\"} -->", 1024, true).is_ok());
}
