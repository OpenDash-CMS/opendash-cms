use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{FieldSpec, valid_safe_url, valid_sha256_media_id},
};
use serde_json::Value;

use super::{
    blocks_layout::NativeParentInfo,
    blocks_leaf_actions::{render_badge, render_button},
    blocks_leaf_content::{
        LeafOptionEnv, render_divider, render_heading, render_icon, render_text,
    },
    render::escape_html,
    root_wrapper::{RootAttrs, apply_single_root_wrapper},
};
use crate::{error::ApiError, error::ApiResult, template_sec::RenderBudget};

pub(super) fn str_prop<'a>(
    props: &'a BTreeMap<String, Value>,
    key: &str,
    default: &'a str,
) -> &'a str {
    props
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default)
}

pub(super) fn link_rel(new_tab: bool, nofollow: bool) -> &'static str {
    match (new_tab, nofollow) {
        (true, true) => "noopener noreferrer nofollow",
        (false, true) => "nofollow",
        _ => "noopener noreferrer",
    }
}

pub(super) fn link_props<'a>(
    props: &'a BTreeMap<String, Value>,
    key: &str,
) -> Option<(&'a str, &'a str, bool, bool)> {
    let obj = props.get(key)?.as_object()?;
    let url = obj.get("url").and_then(Value::as_str).map(str::trim)?;
    if !valid_safe_url(url) {
        return None;
    }
    let label = obj
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let new_tab = obj.get("new_tab").and_then(Value::as_bool).unwrap_or(false);
    let nofollow = obj
        .get("nofollow")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some((url, label, new_tab, nofollow))
}

fn render_html(
    node: &BlockNode,
    hydration_media: &BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    is_preview: bool,
    allow_unfiltered_html: bool,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    let raw = node.props.get("html").and_then(Value::as_str).unwrap_or("");
    if raw.trim().is_empty() {
        return Ok(if is_preview {
            "<div class=\"text-xs text-od-muted\">HTML</div>".to_owned()
        } else {
            String::new()
        });
    }
    let clean = if allow_unfiltered_html {
        opendash_core::richtext::validate_unfiltered_html(
            raw,
            opendash_core::richtext::MAX_RICHTEXT_OUTPUT_BYTES,
            false,
        )
        .map(|()| raw.to_owned())
    } else {
        opendash_core::richtext::sanitize_richtext(raw)
    }
    .map(|html| crate::field_hydrate::render_richtext_media(html, hydration_media, is_preview))
    .unwrap_or_else(|_| escape_html(raw));
    budget
        .richtext_nonces
        .register_sanitized(clean)
        .map_err(ApiError::bad_request)
}

fn render_image(
    node: &BlockNode,
    hydration_media: &BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    is_preview: bool,
    native_parent: NativeParentInfo<'_>,
) -> String {
    let Some(id) = node
        .props
        .get("image")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| valid_sha256_media_id(id))
    else {
        return String::new();
    };
    let alt = node.props.get("alt").and_then(Value::as_str).unwrap_or("");
    let caption = node
        .props
        .get("caption")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut img_cls = vec!["w-full".to_owned()];
    img_cls.extend(super::blocks_media_share::media_frame_classes(
        str_prop(&node.props, "aspect_ratio", "auto"),
        Some(str_prop(&node.props, "object_fit", "cover")),
        str_prop(&node.props, "radius", "lg"),
        false,
    ));
    let fetchpriority = if native_parent.in_deferred_media {
        "low"
    } else {
        ""
    };
    let img_html = super::media_render::image(
        id,
        alt,
        &img_cls.join(" "),
        "100vw",
        hydration_media,
        is_preview,
        "lazy",
        fetchpriority,
        Some(node),
    );
    let img_html = crate::media_policy::annotate_image(img_html, is_preview);
    let media_html = match link_props(&node.props, "link") {
        Some((url, _, new_tab, nofollow)) => {
            let target = if new_tab { " target=\"_blank\"" } else { "" };
            let rel = link_rel(new_tab, nofollow);
            format!(
                "<a href=\"{}\"{target} rel=\"{rel}\" class=\"block\">{img_html}</a>",
                escape_html(url),
            )
        }
        None => img_html,
    };
    let cap_html = caption
        .map(|c| {
            format!(
                "<figcaption class=\"mt-2 text-sm text-od-muted\">{}</figcaption>",
                escape_html(c)
            )
        })
        .unwrap_or_default();
    format!("<figure class=\"od-image\">{media_html}{cap_html}</figure>")
}

fn render_video(
    budget: &mut RenderBudget,
    node: &BlockNode,
    hydration_media: &BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    is_preview: bool,
) -> String {
    let Some(id) = node
        .props
        .get("video")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| valid_sha256_media_id(id))
    else {
        return String::new();
    };
    let video_url = super::media_render::versioned_media_file_url(id, hydration_media, is_preview);
    let mut vid_cls = vec!["w-full".to_owned()];
    vid_cls.extend(super::blocks_media_share::media_frame_classes(
        str_prop(&node.props, "aspect_ratio", "auto"),
        None,
        str_prop(&node.props, "radius", "lg"),
        false,
    ));
    let preload =
        crate::media_policy::video_attrs(Some(node), &vid_cls.join(" "), is_preview, budget)
            .unwrap_or("preload=\"metadata\"");
    let mut attrs = format!(
        "src=\"{}\" {preload} playsinline class=\"{}\"",
        escape_html(&video_url),
        vid_cls.join(" "),
    );
    let mut fallback = String::new();
    if let Some(poster) = node
        .props
        .get("poster")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| valid_sha256_media_id(id))
    {
        let poster_url =
            super::media_render::versioned_media_file_url(poster, hydration_media, is_preview);
        if preload.contains("data-od-near")
            && crate::media_policy::defer_poster(node, is_preview)
            && hydration_media.contains_key(poster)
        {
            attrs.push_str(&format!(
                r#" data-od-poster="{}""#,
                escape_html(&poster_url)
            ));
            fallback = format!(
                r#"<noscript><a href="{}"><img loading="lazy" src="{}" alt="Poster"></a></noscript>"#,
                escape_html(&poster_url),
                escape_html(&poster_url)
            );
        } else {
            attrs.push_str(&format!(r#" poster="{}""#, escape_html(&poster_url)));
        }
    }
    if node
        .props
        .get("controls")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        attrs.push_str(" controls");
    }
    if node
        .props
        .get("muted")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        attrs.push_str(" muted");
    }
    if node
        .props
        .get("loop")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        attrs.push_str(" loop");
    }
    format!("<figure class=\"od-video\"><video {attrs}></video>{fallback}</figure>")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_native_leaf(
    node: &BlockNode,
    fields: &[FieldSpec],
    hydration_media: &BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    leaf_opts: LeafOptionEnv<'_>,
    is_preview: bool,
    allow_unfiltered_html: bool,
    native_parent: NativeParentInfo<'_>,
    budget: &mut RenderBudget,
) -> ApiResult<Option<String>> {
    match node.block_id.as_str() {
        "core/heading" => Ok(Some(render_heading(node, fields))),
        "core/text" => render_text(
            node,
            fields,
            hydration_media,
            is_preview,
            allow_unfiltered_html,
            budget,
        )
        .map(Some),
        "core/html" => render_html(
            node,
            hydration_media,
            is_preview,
            allow_unfiltered_html,
            budget,
        )
        .map(Some),
        "core/image" => Ok(Some(render_image(
            node,
            hydration_media,
            is_preview,
            native_parent,
        ))),
        "core/video" => Ok(Some(render_video(
            budget,
            node,
            hydration_media,
            is_preview,
        ))),
        "core/button" => Ok(Some(render_button(
            node, fields, leaf_opts, is_preview, budget,
        )?)),
        "core/badge" => Ok(Some(render_badge(node, is_preview, budget)?)),
        "core/icon" => Ok(Some(render_icon(node, fields, is_preview, budget)?)),
        "core/divider" => Ok(Some(render_divider(node, fields))),
        "core/spacer" => Ok(Some(render_spacer_html().to_owned())),
        "core/gallery" => super::blocks_media_share::render_gallery(
            node,
            fields,
            hydration_media,
            is_preview,
            native_parent,
            budget,
        )
        .map(Some),
        "core/social-share" => {
            super::blocks_media_share::render_social_share(node, fields, is_preview, budget)
                .map(Some)
        }
        "core/toc" => Ok(Some(super::blocks_embed_toc::render_toc(
            node, fields, is_preview, budget,
        ))),
        "core/embed" => Ok(Some(super::blocks_embed_toc::render_embed(
            node,
            fields,
            hydration_media,
            is_preview,
            budget,
        )?)),
        "core/countdown" => Ok(Some(super::blocks_embed_toc::render_countdown(
            node, fields, is_preview, budget,
        ))),
        _ => Ok(None),
    }
}

pub(super) fn wrap_native_leaf_fragment(
    block_id: &str,
    fragment: String,
    attrs: &RootAttrs<'_>,
    is_preview: bool,
) -> String {
    if block_id == "core/html" {
        if is_preview {
            let shell = if fragment.is_empty() {
                fragment
            } else {
                format!("<div>{fragment}</div>")
            };
            apply_single_root_wrapper(&shell, attrs, true)
        } else {
            fragment
        }
    } else {
        apply_single_root_wrapper(&fragment, attrs, is_preview)
    }
}

pub(super) fn render_spacer_html() -> &'static str {
    "<div class=\"od-spacer w-full\" aria-hidden=\"true\" style=\"height:var(--od-spacer-h,32px);\"></div>"
}
