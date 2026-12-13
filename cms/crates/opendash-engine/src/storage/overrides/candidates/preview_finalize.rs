use super::*;

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) fn finalize_preview_html_document(
    html: &str,
    seo: &crate::seo::SeoView,
    enqueued: &ResolvedEnqueuedAssets,
    preview_budget: &PreviewCompositionBudget,
    commerce_enabled: bool,
) -> ApiResult<String> {
    let composed = content_render::compose_document_with_seo_with_policy(
        None,
        html,
        None,
        seo,
        &[],
        enqueued,
        true,
        true,
    )?;
    let with_hooks = if !preview_budget.hook_nonces.is_empty() {
        let clear: Vec<(String, String)> = preview_budget
            .hook_nonces
            .entries()
            .iter()
            .map(|h| (h.nonce.clone(), String::new()))
            .collect();
        content_render::apply_render_hooks_to_document(composed, "", &[], &[], "", &clear)?
    } else {
        composed
    };
    let with_icons =
        content_render::finalize_document_icons(with_hooks, &preview_budget.icon_nonces)?;
    let with_images =
        content_render::finalize_document_images(with_icons, &preview_budget.image_nonces)?;
    let with_richtext =
        content_render::finalize_document_richtext(with_images, &preview_budget.richtext_nonces)?;
    let with_commerce =
        content_render::inject_commerce_css_if_enabled(with_richtext, commerce_enabled);
    Ok(content_render::inject_tailwind_runtime_if_needed(
        with_commerce,
    ))
}
