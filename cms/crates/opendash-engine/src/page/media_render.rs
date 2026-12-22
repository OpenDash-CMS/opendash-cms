use std::collections::BTreeMap;

use opendash_core::media::ResponsivePictureInput;

use super::escape_html;
use crate::{
    field_hydrate::{build_media_urls_and_srcsets, legacy_media_file_url, media_file_url},
    storage::fields::HydratedMediaRow,
};

pub(super) fn versioned_media_file_url(
    media_id: &str,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
) -> String {
    match hydration_media.get(media_id) {
        Some(row) => media_file_url(row, is_preview),
        None => legacy_media_file_url(media_id, None, is_preview),
    }
}

pub(super) fn render_responsive_image_html(
    media_id: &str,
    alt: &str,
    class: &str,
    sizes: &str,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
) -> String {
    render_responsive_image_html_with_priority(
        media_id,
        alt,
        class,
        sizes,
        hydration_media,
        is_preview,
        "lazy",
        "",
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_responsive_image_html_with_priority(
    media_id: &str,
    alt: &str,
    class: &str,
    sizes: &str,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
    loading: &str,
    fetchpriority: &str,
) -> String {
    image(
        media_id,
        alt,
        class,
        sizes,
        hydration_media,
        is_preview,
        loading,
        fetchpriority,
        None,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn image(
    media_id: &str,
    alt: &str,
    class: &str,
    sizes: &str,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
    loading: &str,
    fetchpriority: &str,
    node: Option<&opendash_core::builder::BlockNode>,
) -> String {
    let row = hydration_media.get(media_id).filter(|r| r.kind == "image");
    let url = versioned_media_file_url(media_id, hydration_media, is_preview);
    let (webp, fallback) = row
        .map(|r| {
            let (_, _, _, w, f) = build_media_urls_and_srcsets(r, is_preview);
            (w, f)
        })
        .unwrap_or_default();
    let mut input = ResponsivePictureInput {
        url: &url,
        width: row.and_then(|r| r.width),
        height: row.and_then(|r| r.height),
        webp_srcset: webp.as_deref(),
        fallback_srcset: fallback.as_deref(),
        sizes,
        class,
        picture_class: "",
        alt,
        loading,
        decoding: "async",
        fetchpriority,
    };
    let attrs = crate::media_policy::apply(&mut input, is_preview, node, fetchpriority == "low");
    if row.is_some()
        && let Some(html) =
            opendash_core::media::render_picture_with_delivery(&input, is_preview, attrs)
    {
        return html;
    }
    let fetchpriority = input.fetchpriority;
    let loading = attrs.attributes(input.loading);
    let class_attr = if class.is_empty() {
        String::new()
    } else {
        format!(" class=\"{}\"", escape_html(class))
    };
    let fp_attr = if fetchpriority.is_empty() {
        String::new()
    } else {
        format!(" fetchpriority=\"{}\"", escape_html(fetchpriority))
    };
    format!(
        "<img src=\"{}\" alt=\"{}\"{}{fp_attr}{class_attr}>",
        escape_html(&versioned_media_file_url(
            media_id,
            hydration_media,
            is_preview
        )),
        escape_html(alt),
        loading,
    )
}
