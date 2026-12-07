use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{FieldSpec, valid_color_value, valid_sha256_media_id},
};
use serde_json::Value;

use super::blocks_layout::{bool_prop, spacing_classes_or_attr, str_prop};
use super::blocks_layout_surface::{
    bg_gradient_class, has_spacing_axis, reveal_attr_and_mark_js, section_border_classes,
    section_spacing_y_classes, section_surface_classes,
};
use super::render::escape_html;
use crate::{storage::fields::HydratedMediaRow, template_sec::RenderBudget};

fn has_positive_min_height(val: Option<&Value>) -> bool {
    match val {
        Some(Value::Object(obj)) => ["desktop", "tablet", "mobile"]
            .into_iter()
            .filter_map(|k| obj.get(k).and_then(Value::as_f64))
            .any(|n| n.is_finite() && n > 0.0),
        Some(v) => v.as_f64().is_some_and(|n| n.is_finite() && n > 0.0),
        None => false,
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
    let auto_px = !has_spacing_axis(&node.props, "padding", &["left", "right"]);
    let width_cls = if bleed {
        "max-w-none"
    } else {
        match str_prop(&node.props, "content_width", "boxed") {
            "narrow" if auto_px => "max-w-3xl mx-auto px-4 sm:px-6",
            "narrow" => "max-w-3xl mx-auto",
            "full" => "max-w-none",
            "wide" if auto_px => "max-w-screen-2xl mx-auto px-4 sm:px-6 lg:px-8",
            "wide" => "max-w-screen-2xl mx-auto",
            _ if auto_px => "max-w-7xl mx-auto px-4 sm:px-6 lg:px-8",
            _ => "max-w-7xl mx-auto",
        }
    };
    let scheme_cls = match str_prop(&node.props, "text_scheme", "auto") {
        "light" => Some("text-white"),
        "dark" => Some("text-od-text"),
        _ => None,
    };
    let surface = str_prop(&node.props, "surface", "default");
    let sticky_hdr = tag == "header" && bool_prop(&node.props, "sticky", false);
    let full_screen = bool_prop(&node.props, "full_screen", false);
    let has_overlay = node
        .props
        .get("bg_overlay")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && s != "transparent" && valid_color_value(s));
    let has_min_h = has_positive_min_height(node.props.get("min_height"));
    let has_bg_color = node
        .props
        .get("bg_color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && s != "transparent" && valid_color_value(s));
    let has_bg_img = node
        .props
        .get("bg_image")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && valid_sha256_media_id(s));
    let bg_video_id = node
        .props
        .get("bg_video")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && valid_sha256_media_id(s));

    let (pad_tw, pad_fb) = spacing_classes_or_attr(fields, &node.props, "padding");
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");

    let mut outer_cls = vec![
        "od-section".to_owned(),
        "relative".to_owned(),
        "w-full".to_owned(),
    ];
    if bleed {
        outer_cls.push("od-section-bleed".to_owned());
    }
    if full_screen {
        outer_cls.extend(["min-h-svh", "flex", "flex-col", "justify-center"].map(str::to_owned));
    }
    if let Some(s) = scheme_cls {
        outer_cls.push(s.to_owned());
    }
    for s in section_surface_classes(surface, scheme_cls.is_none()) {
        outer_cls.push(s.to_owned());
    }
    if let Some(grad_cls) = bg_gradient_class(str_prop(&node.props, "bg_gradient", "none")) {
        outer_cls.push(grad_cls.to_owned());
    }
    for b in section_border_classes(str_prop(&node.props, "border", "none")) {
        outer_cls.push((*b).to_owned());
    }
    if bg_video_id.is_some() {
        outer_cls.push("overflow-hidden".to_owned());
    }
    if sticky_hdr {
        outer_cls.extend(["sticky", "top-0", "z-40", "backdrop-blur-md"].map(str::to_owned));
        if surface == "default" && !has_bg_color && !has_bg_img {
            outer_cls.push("bg-od-surface/90".to_owned());
        }
    }
    outer_cls.extend(mar_tw);

    let mut inner_cls = vec![
        "od-section-inner".to_owned(),
        "relative".to_owned(),
        "z-10".to_owned(),
        "w-full".to_owned(),
        width_cls.to_owned(),
    ];
    if !has_spacing_axis(&node.props, "padding", &["top", "bottom"]) {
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
    let video_html = if let Some(vid) = bg_video_id {
        let url = super::media_render::versioned_media_file_url(vid, hydration_media, is_preview);
        if is_preview {
            format!(
                "<video class=\"od-section-bg-video pointer-events-none absolute inset-0 z-0 h-full w-full object-cover\" src=\"{}\" muted loop playsinline preload=\"metadata\" aria-hidden=\"true\"></video>",
                escape_html(&url),
            )
        } else {
            budget.needs_blocks_js = true;
            format!(
                "<video class=\"od-section-bg-video pointer-events-none absolute inset-0 z-0 h-full w-full object-cover\" src=\"{}\" muted loop playsinline preload=\"none\" aria-hidden=\"true\" data-od-bg-video=\"1\"></video>",
                escape_html(&url),
            )
        }
    } else {
        String::new()
    };
    let overlay_html = if has_overlay {
        "<div class=\"od-section-overlay pointer-events-none absolute inset-0\" style=\"background-color:var(--od-sec-overlay,transparent);\"></div>"
    } else {
        ""
    };
    let mut style_parts = String::new();
    if has_min_h {
        style_parts.push_str("min-height:var(--od-sec-min-h,0px);");
    }
    if has_bg_color {
        style_parts.push_str("background-color:var(--od-sec-bg,transparent);");
    }
    if has_bg_img {
        style_parts.push_str("background-image:var(--od-sec-bg-img,none);background-size:cover;background-position:var(--od-sec-fx,50%) var(--od-sec-fy,50%);");
    }
    let style_attr = if style_parts.is_empty() {
        String::new()
    } else {
        format!(" style=\"{style_parts}\"")
    };
    format!(
        "<{tag} class=\"{}\"{mar_attr}{reveal_attr}{style_attr}>{video_html}{overlay_html}<div class=\"{}\"{pad_attr}>{child_nonce}</div></{tag}>",
        outer_cls.join(" "),
        inner_cls.join(" "),
    )
}
