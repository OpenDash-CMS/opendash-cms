use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{FieldSpec, valid_color_value, valid_sha256_media_id},
};
use serde_json::Value;

use super::blocks_layout::{bool_prop, spacing_classes_or_attr, str_prop};
use super::blocks_layout_surface::{
    bg_gradient_class, has_spacing_axis, reveal_attr_and_mark_js, section_border_classes,
    section_padding_classes_or_attr, section_spacing_y_classes, section_surface_classes,
};
use super::render::escape_html;
use crate::{storage::fields::HydratedMediaRow, template_sec::RenderBudget};

pub(super) fn has_positive_min_height(val: Option<&Value>) -> bool {
    match val {
        Some(Value::Object(obj)) => ["desktop", "tablet", "mobile"]
            .into_iter()
            .filter_map(|k| obj.get(k).and_then(Value::as_f64))
            .any(|n| n.is_finite() && n > 0.0),
        Some(v) => v.as_f64().is_some_and(|n| n.is_finite() && n > 0.0),
        None => false,
    }
}

pub(super) struct BackgroundMediaLayers {
    pub(super) scheme_cls: Option<&'static str>,
    pub(super) grad_cls: Option<&'static str>,
    pub(super) has_bg_color: bool,
    pub(super) has_bg_img: bool,
    pub(super) has_video: bool,
    pub(super) video_html: String,
    pub(super) overlay_html: String,
    pub(super) style_consumers: String,
}

/// Shared background-media layer builder for `core/section` (`--od-sec`) and `core/slide` (`--od-slide`).
pub(super) fn build_background_media_layers(
    node: &BlockNode,
    css_prefix: &str,
    video_class: &str,
    overlay_class: &str,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> BackgroundMediaLayers {
    let props = &node.props;
    let scheme_cls = match str_prop(props, "text_scheme", "auto") {
        "light" => Some("text-white"),
        "dark" => Some("text-od-text"),
        _ => None,
    };
    let grad_cls = bg_gradient_class(str_prop(props, "bg_gradient", "none"));
    let has_overlay = props
        .get("bg_overlay")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && s != "transparent" && valid_color_value(s));
    let has_bg_color = props
        .get("bg_color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && s != "transparent" && valid_color_value(s));
    let has_bg_img = props
        .get("bg_image")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && valid_sha256_media_id(s));
    let bg_video_id = props
        .get("bg_video")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && valid_sha256_media_id(s));

    let mut video_html = if let Some(vid) = bg_video_id {
        let url = super::media_render::versioned_media_file_url(vid, hydration_media, is_preview);
        if is_preview {
            format!(
                "<video class=\"{video_class} pointer-events-none absolute inset-0 z-0 h-full w-full object-cover\" src=\"{}\" muted loop playsinline preload=\"metadata\" aria-hidden=\"true\"></video>",
                escape_html(&url),
            )
        } else if let Some(policy) = crate::media_policy::videos(false)
            .filter(|v| !crate::media_policy::skip(node, &v.exclude, "video", video_class))
        {
            budget.needs_blocks_js = true;
            format!(
                r#"<video class="{video_class} pointer-events-none absolute inset-0 z-0 h-full w-full object-cover" data-od-src="{}" muted loop playsinline preload="none" aria-hidden="true" data-od-bg-policy="1" data-od-lazy="{}" data-od-mobile="{}" data-od-pause="{}" data-od-motion="{}" data-od-none="{}"></video>"#,
                escape_html(&url),
                policy.background,
                policy.mobile,
                policy.pause,
                policy.motion,
                matches!(
                    policy.preload,
                    crate::storage::settings::media_performance::Preload::None
                )
            )
        } else {
            budget.needs_blocks_js = true;
            format!(
                "<video class=\"{video_class} pointer-events-none absolute inset-0 z-0 h-full w-full object-cover\" src=\"{}\" muted loop playsinline preload=\"none\" aria-hidden=\"true\" data-od-bg-video=\"1\"></video>",
                escape_html(&url),
            )
        }
    } else {
        String::new()
    };
    let overlay_html = if has_overlay {
        format!(
            "<div class=\"{overlay_class} pointer-events-none absolute inset-0\" style=\"background-color:var({css_prefix}-overlay,transparent);\"></div>",
        )
    } else {
        String::new()
    };
    let mut style_consumers = String::new();
    if has_bg_color {
        style_consumers.push_str(&format!(
            "background-color:var({css_prefix}-bg,transparent);"
        ));
    }
    if has_bg_img
        && css_prefix == "--od-sec"
        && !crate::media_policy::first(node)
        && crate::media_policy::images(is_preview).is_some_and(|p| {
            p.bg && !crate::media_policy::skip(node, &p.exclude, "img", "od-section-bg")
        })
        && let Some(id) = props.get("bg_image").and_then(Value::as_str)
        && hydration_media.get(id).is_some_and(|r| r.kind == "image")
    {
        let url = super::media_render::versioned_media_file_url(id, hydration_media, false);
        video_html.insert_str(0,&format!(r#"<img class="od-section-bg pointer-events-none absolute inset-0 z-0 h-full w-full object-cover" src="{}" alt="" loading="lazy" decoding="async" style="object-position:var(--od-sec-fx,50%) var(--od-sec-fy,50%);">"#,escape_html(&url)));
    } else if has_bg_img {
        style_consumers.push_str(&format!(
            "background-image:var({css_prefix}-bg-img,none);background-size:cover;background-position:var({css_prefix}-fx,50%) var({css_prefix}-fy,50%);",
        ));
    }
    BackgroundMediaLayers {
        scheme_cls,
        grad_cls,
        has_bg_color,
        has_bg_img,
        has_video: bg_video_id.is_some(),
        video_html,
        overlay_html,
        style_consumers,
    }
}

pub(super) fn render_section(
    node: &BlockNode,
    fields: &[FieldSpec],
    child_nonce: &str,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> String {
    let tag = match str_prop(&node.props, "tag", "section") {
        "header" => "header",
        "footer" => "footer",
        _ => "section",
    };
    let bleed = bool_prop(&node.props, "bleed", false);
    let content_width = str_prop(&node.props, "content_width", "boxed");
    let width_cls = if bleed {
        "od-section-bleed"
    } else {
        match content_width {
            "narrow" => "od-section-narrow",
            "wide" => "od-section-wide",
            "full" => "od-section-full",
            _ => "od-section-boxed",
        }
    };
    let is_unbounded = bleed || content_width == "full";
    let surface = str_prop(&node.props, "surface", "default");
    let sticky_hdr = tag == "header" && bool_prop(&node.props, "sticky", false);
    let full_screen = bool_prop(&node.props, "full_screen", false);
    let has_min_h = has_positive_min_height(node.props.get("min_height"));
    let bg = build_background_media_layers(
        node,
        "--od-sec",
        "od-section-bg-video",
        "od-section-overlay",
        hydration_media,
        is_preview,
        budget,
    );

    let (pad_tw, pad_fb, handled_spacing_y) = section_padding_classes_or_attr(fields, &node.props);
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");

    let has_h_margin = has_spacing_axis(&node.props, "margin", &["left", "right"]);
    let mut outer_cls = vec![
        "od-section".to_owned(),
        width_cls.to_owned(),
        "relative".to_owned(),
    ];
    if !has_h_margin {
        outer_cls.push("w-full".to_owned());
    }
    if full_screen {
        outer_cls.extend(["min-h-svh", "flex", "flex-col", "justify-center"].map(str::to_owned));
    }
    if let Some(s) = bg.scheme_cls {
        outer_cls.push(s.to_owned());
    }
    for s in section_surface_classes(surface, bg.scheme_cls.is_none()) {
        outer_cls.push(s.to_owned());
    }
    if let Some(grad_cls) = bg.grad_cls {
        outer_cls.push(grad_cls.to_owned());
    }
    for b in section_border_classes(str_prop(&node.props, "border", "none")) {
        outer_cls.push((*b).to_owned());
    }
    if bg.has_video {
        outer_cls.push("overflow-hidden".to_owned());
    }
    if sticky_hdr {
        outer_cls.extend(["sticky", "top-0", "z-40", "backdrop-blur-md"].map(str::to_owned));
        if surface == "default" && !bg.has_bg_color && !bg.has_bg_img {
            outer_cls.push("bg-od-surface/90".to_owned());
        }
    }
    outer_cls.extend(mar_tw);

    let mut inner_cls = vec![
        "od-section-inner".to_owned(),
        "relative".to_owned(),
        "z-10".to_owned(),
        "w-full".to_owned(),
    ];
    if is_unbounded {
        inner_cls.push("max-w-none".to_owned());
    }
    if !handled_spacing_y {
        for sy in section_spacing_y_classes(str_prop(&node.props, "spacing_y", "none")) {
            inner_cls.push((*sy).to_owned());
        }
    }
    inner_cls.extend(pad_tw);

    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let reveal_attr = reveal_attr_and_mark_js(&node.props, is_preview, budget);
    let mut style_parts = String::new();
    if !full_screen && has_min_h {
        style_parts.push_str("min-height:var(--od-sec-min-h,0px);");
    }
    style_parts.push_str(&bg.style_consumers);
    let style_attr = if style_parts.is_empty() {
        String::new()
    } else {
        format!(" style=\"{style_parts}\"")
    };
    format!(
        "<{tag} class=\"{}\"{mar_attr}{reveal_attr}{style_attr}>{}{}<div class=\"{}\"{pad_attr}>{child_nonce}</div></{tag}>",
        outer_cls.join(" "),
        bg.video_html,
        bg.overlay_html,
        inner_cls.join(" "),
    )
}
