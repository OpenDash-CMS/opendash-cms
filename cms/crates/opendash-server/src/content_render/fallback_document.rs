//! Embedded core document ownership, independent of the selected theme namespace.
use crate::error::{ApiError, ApiResult};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_entry_fallback_keeps_the_actual_body_inside_one_finalizable_document() {
        let raw = fallback_document("single", "<!doctype html><html><head><title>Old shell</title></head><body><main><article>Actual entry</article></main></body></html>", None).unwrap();
        assert_eq!(raw.matches("<html").count(), 1);
        assert_eq!(raw.matches("<main").count(), 1);
        assert!(raw.contains("<article>Actual entry</article>"));
        assert!(!raw.contains("Old shell"));
        let final_html = crate::document::finalize_full_document(
            &raw,
            "<title>Current SEO</title>",
            "",
            "vi",
            "ltr",
            &["od-route-single"],
            crate::document::DocumentNormalizeOptions::default(),
        )
        .unwrap();
        assert!(final_html.contains("Current SEO"));
        assert!(final_html.contains("lang=\"vi\""));
        assert!(!final_html.contains(crate::document::FULL_HEAD_MARKER));
    }

    #[test]
    fn route_family_and_diagnostic_do_not_import_theme_chrome_or_markup() {
        for (route, family) in [
            ("single", "entry"),
            ("page", "entry"),
            ("home", "listing"),
            ("archive", "listing"),
            ("taxonomy", "listing"),
            ("search", "search"),
            ("not_found", "not-found"),
        ] {
            let raw = fallback_document(
                route,
                "<p>Route result</p>",
                Some("No root <unsafe> & read-only"),
            )
            .unwrap();
            assert!(raw.contains(&format!("od-core-fallback-{family}")));
            assert!(
                raw.contains("<main class=\"od-core-fallback-main\"><p>Route result</p></main>")
            );
            assert!(raw.contains("No root &lt;unsafe&gt; &amp; read-only"));
            assert!(!raw.contains("<unsafe>"));
            assert_eq!(raw.matches(crate::document::FULL_HEAD_MARKER).count(), 1);
            assert_eq!(raw.matches(crate::document::FULL_FOOTER_MARKER).count(), 1);
            assert!(!raw.contains("od_part("));
        }
    }
}

/// Embed core-produced route content in an explicit full root. Theme source is
/// never passed here: malformed theme documents remain source diagnostics.
/// Existing native fallback HTML is only a content input, never a second root.
pub(crate) fn fallback_document(
    route_kind: &str,
    rendered_body: &str,
    diagnostic: Option<&str>,
) -> ApiResult<String> {
    fallback_document_with_media_policy(route_kind, rendered_body, diagnostic, false)
}

pub(crate) fn fallback_document_for_preview(
    route_kind: &str,
    rendered_body: &str,
    diagnostic: Option<&str>,
) -> ApiResult<String> {
    fallback_document_with_media_policy(route_kind, rendered_body, diagnostic, true)
}

fn fallback_document_with_media_policy(
    route_kind: &str,
    rendered_body: &str,
    diagnostic: Option<&str>,
    is_preview: bool,
) -> ApiResult<String> {
    let parts = crate::document::normalize_document_with_policy(
        rendered_body,
        crate::document::DocumentNormalizeOptions {
            allow_trusted_theme_markup: true,
            allow_admin_media_preview: is_preview,
        },
    )
    .map_err(|error| ApiError::internal(error.message))?;
    let family = match route_kind {
        "single" | "singular" | "single_custom" | "page" | "page_layout" | "entry" => "entry",
        "search" => "search",
        "404" | "not_found" | "not-found" => "not-found",
        _ => "listing",
    };
    let fragment = parts.body_fragment.trim();
    let already_main = fragment
        .strip_prefix("<main")
        .is_some_and(|tail| tail.starts_with('>') || tail.starts_with(char::is_whitespace))
        && fragment.ends_with("</main>");
    let main = if already_main {
        fragment.to_owned()
    } else {
        format!("<main class=\"od-core-fallback-main\">{fragment}</main>")
    };
    let diagnostic = diagnostic
        .map(|message| {
            format!(
                "<aside class=\"od-source-diagnostic\" role=\"status\">{}</aside>",
                escape(message),
            )
        })
        .unwrap_or_default();
    Ok(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{}{}</head><body class=\"od-core-fallback od-core-fallback-{family}\">{diagnostic}{main}{}</body></html>",
        parts.authorized_styles.concat(),
        crate::document::FULL_HEAD_MARKER,
        crate::document::FULL_FOOTER_MARKER,
    ))
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
#[test]
fn native_preview_allows_private_media_without_relaxing_public_fallbacks() {
    let body = "<p><img src=\"/api/admin/media/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/file?v=2\" alt=\"Private\"></p>";
    assert!(fallback_document("single", body, None).is_err());
    let preview = fallback_document_for_preview("single", body, None).unwrap();
    assert!(preview.contains(body));
}
