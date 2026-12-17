use super::*;

pub(super) fn full_document_head(
    seo: &crate::seo::SeoView,
    enqueued: &ResolvedEnqueuedAssets,
) -> String {
    let mut head = String::new();
    head.push_str(&format!("<title>{}</title>", escape_html_attr(&seo.title)));
    head.push_str(&format!(
        "<meta name=\"robots\" content=\"{}\">",
        escape_html_attr(&seo.robots)
    ));
    if let Some(desc) = &seo.description {
        head.push_str(&format!(
            "<meta name=\"description\" content=\"{}\">",
            escape_html_attr(desc)
        ));
    }
    if let Some(canonical) = &seo.canonical_url {
        head.push_str(&format!(
            "<link rel=\"canonical\" href=\"{}\">",
            escape_html_attr(canonical)
        ));
    }
    for alt in &seo.alternates {
        head.push_str(&format!(
            "<link rel=\"alternate\" hreflang=\"{}\" href=\"{}\">",
            escape_html_attr(&alt.hreflang),
            escape_html_attr(&alt.href)
        ));
    }
    head.push_str(&format!(
        "<meta property=\"og:title\" content=\"{}\">",
        escape_html_attr(&seo.og_title)
    ));
    if let Some(og_desc) = &seo.og_description {
        head.push_str(&format!(
            "<meta property=\"og:description\" content=\"{}\">",
            escape_html_attr(og_desc)
        ));
    }
    if let Some(og_url) = &seo.og_url {
        head.push_str(&format!(
            "<meta property=\"og:url\" content=\"{}\">",
            escape_html_attr(og_url)
        ));
    }
    if let Some(og_img) = &seo.og_image_url {
        head.push_str(&format!(
            "<meta property=\"og:image\" content=\"{}\">",
            escape_html_attr(og_img)
        ));
    }
    for block in &seo.json_ld {
        head.push_str("<script type=\"application/ld+json\">");
        head.push_str(&serialize_json_ld_safe(block));
        head.push_str("</script>");
    }
    if let Some(tokens_style) = &enqueued.tokens_style {
        head.push_str(tokens_style);
    }
    let mut seen_urls: BTreeSet<String> = enqueued.head_style_urls.iter().cloned().collect();
    if enqueued.include_core_tailwind {
        head.push_str("<link rel=\"stylesheet\" href=\"/assets/opendash-tailwind.css\">");
        seen_urls.insert("/assets/opendash-tailwind.css".to_owned());
    } else if enqueued.tailwind_mode == opendash_core::theme::ThemeTailwindMode::Runtime {
        let rt_url = format!(
            "/assets/opendash-tailwind-runtime.js?v={}",
            crate::builtin_themes::public_tailwind_runtime_js_version_hash()
        );
        head.push_str(&format!("<script src=\"{rt_url}\"></script>"));
    }
    head.push_str(COMMERCE_CSS_MARKER);
    for style in &enqueued.head_styles {
        head.push_str(style);
    }
    for script in &enqueued.head_scripts {
        head.push_str(script);
    }
    head.push_str(HEAD_END_MARKER);
    head
}
