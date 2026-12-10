use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{FieldSpec, valid_color_value},
};
use serde_json::Value;

use super::{
    blocks_layout::{responsive_str_cascade, spacing_classes_or_attr},
    blocks_leaf::{link_props, link_rel, str_prop},
    html_helpers::render_icon_nonce_or_placeholder,
    render::escape_html,
};
use crate::{error::ApiError, error::ApiResult, template_sec::RenderBudget};

#[derive(Clone, Copy)]
pub(super) struct LeafOptionEnv<'a> {
    pub options: &'a BTreeMap<String, Value>,
    pub site_options: &'a BTreeMap<String, Value>,
}

pub(super) fn render_heading(node: &BlockNode, fields: &[FieldSpec]) -> String {
    let level = match str_prop(&node.props, "level", "h2") {
        s @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => s,
        _ => "h2",
    };
    let text = node
        .props
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("Heading");
    let weight_cls = match str_prop(&node.props, "weight", "bold") {
        "normal" => "font-normal",
        "medium" => "font-medium",
        "semibold" => "font-semibold",
        "extrabold" => "font-extrabold",
        _ => "font-bold",
    };
    let font_cls = match str_prop(&node.props, "font_family", "heading") {
        "body" => "font-od-body",
        "mono" => "font-od-mono",
        _ => "font-od-heading",
    };
    let tracking_cls = match str_prop(&node.props, "tracking", "tight") {
        "normal" => "tracking-normal",
        "wide" => "tracking-wide",
        "widest" => "tracking-widest",
        _ => "tracking-tight",
    };
    let mut cls = vec![
        "od-heading".to_owned(),
        font_cls.to_owned(),
        weight_cls.to_owned(),
        tracking_cls.to_owned(),
    ];
    let (size_resp, ds, ts, ms) = responsive_str_cascade(&node.props, "size", "2xl");
    let map_size = |s: &str| match s {
        "xs" => "text-xs",
        "sm" => "text-sm",
        "md" => "text-base",
        "lg" => "text-lg",
        "xl" => "text-xl",
        "3xl" => "text-3xl",
        "4xl" => "text-4xl",
        "5xl" => "text-5xl",
        "6xl" => "text-6xl",
        "display" => "od-text-display",
        _ => "text-2xl",
    };
    let (sm_c, md_c, lg_c) = (map_size(ms), map_size(ts), map_size(ds));
    cls.push(sm_c.to_owned());
    if size_resp && md_c != sm_c && md_c != "od-text-display" {
        cls.push(format!("md:{md_c}"));
    }
    if size_resp && lg_c != md_c && lg_c != "od-text-display" {
        cls.push(format!("lg:{lg_c}"));
    }
    let mut is_center_align = false;
    if node.props.contains_key("align") {
        let (al_resp, da, ta, ma) = responsive_str_cascade(&node.props, "align", "left");
        is_center_align = da == "center";
        let map_align = |s: &str| match s {
            "center" => "text-center",
            "right" => "text-right",
            _ => "text-left",
        };
        let (ac_m, ac_t, ac_d) = (map_align(ma), map_align(ta), map_align(da));
        cls.push(ac_m.to_owned());
        if al_resp && ac_t != ac_m {
            cls.push(format!("md:{ac_t}"));
        }
        if al_resp && ac_d != ac_t {
            cls.push(format!("lg:{ac_d}"));
        }
    }
    let max_width = match str_prop(&node.props, "max_width", "none") {
        "narrow" => Some("max-w-xl"),
        "medium" => Some("max-w-2xl"),
        "wide" => Some("max-w-4xl"),
        _ => None,
    };
    if let Some(mw) = max_width {
        cls.push(mw.to_owned());
        if is_center_align {
            cls.push("mx-auto".to_owned());
        }
    }
    match str_prop(&node.props, "decoration", "none") {
        "underline" => cls.extend(["underline", "underline-offset-4"].map(str::to_owned)),
        "line_side" => cls.extend(
            [
                "od-heading-line-side",
                "border-l-4",
                "border-od-primary",
                "pl-3",
            ]
            .map(str::to_owned),
        ),
        _ => {}
    }
    match str_prop(&node.props, "line_height", "default") {
        "none" => cls.push("leading-none".to_owned()),
        "tight" => cls.push("leading-tight".to_owned()),
        "snug" => cls.push("leading-snug".to_owned()),
        "relaxed" => cls.push("leading-relaxed".to_owned()),
        _ => {}
    }
    if node
        .props
        .get("italic")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        cls.push("italic".to_owned());
    }
    if node
        .props
        .get("uppercase")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        cls.push("uppercase".to_owned());
    }
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    cls.extend(mar_tw);
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    let style_attr = node
        .props
        .get("color")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|_| " style=\"color:var(--od-heading-color);\"")
        .unwrap_or("");
    let escaped_text = escape_html(text);
    let inner = match link_props(&node.props, "link") {
        Some((url, _, new_tab, nofollow)) => {
            let target = if new_tab { " target=\"_blank\"" } else { "" };
            let rel = link_rel(new_tab, nofollow);
            format!(
                "<a href=\"{}\"{target} rel=\"{rel}\" class=\"hover:underline\">{escaped_text}</a>",
                escape_html(url),
            )
        }
        None => escaped_text,
    };
    format!(
        "<{level} class=\"{}\"{mar_attr}{style_attr}>{inner}</{level}>",
        cls.join(" ")
    )
}

pub(super) fn render_text(
    node: &BlockNode,
    hydration_media: &BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    is_preview: bool,
    allow_unfiltered_html: bool,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    let raw = node
        .props
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("<p>Enter text content...</p>");
    let clean = if allow_unfiltered_html {
        opendash_core::richtext::validate_unfiltered_html(
            raw,
            opendash_core::richtext::MAX_RICHTEXT_OUTPUT_BYTES,
            false,
        )
        .map(|()| raw.to_owned())
        .map(|clean| {
            crate::field_hydrate::render_richtext_media(clean, hydration_media, is_preview)
        })
        .unwrap_or_else(|_| escape_html(raw))
    } else {
        opendash_core::richtext::sanitize_richtext(raw)
            .map(|clean| {
                crate::field_hydrate::render_richtext_media(clean, hydration_media, is_preview)
            })
            .unwrap_or_else(|_| escape_html(raw))
    };
    let clean = if allow_unfiltered_html {
        budget
            .richtext_nonces
            .register_sanitized(clean)
            .map_err(ApiError::bad_request)?
    } else {
        clean
    };
    let mut cls = vec!["od-rich-text".to_owned(), "od-prose".to_owned()];
    let tone = str_prop(&node.props, "tone", "default");
    if tone == "lead" && !node.props.contains_key("font_size") {
        cls.extend(
            ["text-lg", "md:text-xl", "text-od-muted", "leading-relaxed"].map(str::to_owned),
        );
    } else {
        let (sz_resp, ds, ts, ms) = responsive_str_cascade(&node.props, "font_size", "base");
        let map_sz = |s: &str| match s {
            "sm" => "text-sm",
            "lg" => "text-lg",
            "xl" => "text-xl",
            _ => "text-base",
        };
        let (sm_c, md_c, lg_c) = (map_sz(ms), map_sz(ts), map_sz(ds));
        cls.push(sm_c.to_owned());
        if sz_resp && md_c != sm_c {
            cls.push(format!("md:{md_c}"));
        }
        if sz_resp && lg_c != md_c {
            cls.push(format!("lg:{lg_c}"));
        }
        if tone == "muted" {
            cls.push("text-od-muted".to_owned());
        } else if tone == "lead" {
            cls.extend(["text-od-muted", "leading-relaxed"].map(str::to_owned));
        }
    }
    if node.props.contains_key("align") {
        let (al_resp, da, ta, ma) = responsive_str_cascade(&node.props, "align", "left");
        let map_al = |s: &str| match s {
            "center" => "text-center",
            "right" => "text-right",
            "justify" => "text-justify",
            _ => "text-left",
        };
        let (ac_m, ac_t, ac_d) = (map_al(ma), map_al(ta), map_al(da));
        cls.push(ac_m.to_owned());
        if al_resp && ac_t != ac_m {
            cls.push(format!("md:{ac_t}"));
        }
        if al_resp && ac_d != ac_t {
            cls.push(format!("lg:{ac_d}"));
        }
    }
    match str_prop(&node.props, "max_width", "none") {
        "prose" => cls.push("max-w-prose".to_owned()),
        "2xl" => cls.push("max-w-2xl".to_owned()),
        "4xl" => cls.push("max-w-4xl".to_owned()),
        _ => {}
    }
    let style_attr = node
        .props
        .get("color")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|_| " style=\"color:var(--od-text-color);\"")
        .unwrap_or("");
    Ok(format!(
        "<div class=\"{}\"{style_attr}>{clean}</div>",
        cls.join(" ")
    ))
}

pub(super) fn render_divider(node: &BlockNode, fields: &[FieldSpec]) -> String {
    let align_cls = match str_prop(&node.props, "align", "center") {
        "left" => "justify-start",
        "right" => "justify-end",
        _ => "justify-center",
    };
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    let mut cls = vec![
        "od-divider".to_owned(),
        "flex".to_owned(),
        "w-full".to_owned(),
        align_cls.to_owned(),
    ];
    cls.extend(mar_tw);
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    format!(
        "<div role=\"separator\" class=\"{}\"{mar_attr}><hr class=\"od-divider-line border-0\" style=\"width:var(--od-divider-w,100%);border-top-width:var(--od-divider-t,1px);border-top-style:var(--od-divider-style,solid);border-top-color:var(--od-divider-c,var(--od-token-color-border,#e2e8f0));\"></div>",
        cls.join(" "),
    )
}

pub(super) fn render_icon(
    node: &BlockNode,
    fields: &[FieldSpec],
    is_preview: bool,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    let icon_name = match node.props.get("icon") {
        Some(v) => v.as_str().unwrap_or("").trim(),
        None => "star",
    };
    if icon_name.is_empty() {
        return Ok(if is_preview {
            "<span class=\"inline-flex items-center rounded border border-dashed border-od-border px-2 py-0.5 text-xs text-od-muted\">[empty icon]</span>".to_owned()
        } else {
            String::new()
        });
    }
    let size_cls = match str_prop(&node.props, "size", "md") {
        "xs" => "w-4 h-4",
        "sm" => "w-5 h-5",
        "lg" => "w-8 h-8",
        "xl" => "w-10 h-10",
        _ => "w-6 h-6",
    };
    let Some(icon_markup) =
        render_icon_nonce_or_placeholder(budget, icon_name, Some(size_cls), is_preview)
            .map_err(ApiError::bad_request)?
    else {
        return Ok(String::new());
    };

    let style_variant = str_prop(&node.props, "style", "plain");
    let box_cls = match style_variant {
        "soft" => {
            "od-icon-box inline-flex items-center justify-center rounded-lg p-2.5 bg-od-primary/10 text-od-primary"
        }
        "solid" => {
            "od-icon-box inline-flex items-center justify-center rounded-lg p-2.5 bg-od-primary text-od-primary-text"
        }
        "bordered" => {
            "od-icon-box inline-flex items-center justify-center rounded-lg p-2.5 border border-od-border text-od-primary"
        }
        _ => "od-icon-box inline-flex items-center justify-center text-od-primary",
    };
    let mut style_parts = String::new();
    if node
        .props
        .get("color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|c| !c.is_empty() && valid_color_value(c))
    {
        style_parts.push_str("color:var(--od-icon-color);");
    }
    if style_variant != "plain"
        && node
            .props
            .get("bg_color")
            .and_then(Value::as_str)
            .map(str::trim)
            .is_some_and(|c| !c.is_empty() && valid_color_value(c))
    {
        style_parts.push_str("background-color:var(--od-icon-bg);");
    }
    let style_attr = if style_parts.is_empty() {
        String::new()
    } else {
        format!(" style=\"{style_parts}\"")
    };

    let label = node
        .props
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let inner_html = if let Some((url, link_lbl, new_tab, nofollow)) =
        link_props(&node.props, "link")
    {
        let target_attr = if new_tab { " target=\"_blank\"" } else { "" };
        let rel_attr = link_rel(new_tab, nofollow);
        let aria = if !link_lbl.trim().is_empty() {
            Some(link_lbl.trim())
        } else {
            label
        };
        let aria_attr = aria
            .map(|l| format!(" aria-label=\"{}\"", escape_html(l)))
            .unwrap_or_default();
        format!(
            "<a href=\"{}\"{target_attr} rel=\"{rel_attr}\" class=\"{box_cls} transition hover:opacity-85\"{style_attr}{aria_attr}>{icon_markup}</a>",
            escape_html(url),
        )
    } else {
        let role_attr = label
            .map(|l| format!(" role=\"img\" aria-label=\"{}\"", escape_html(l)))
            .unwrap_or_default();
        format!("<span class=\"{box_cls}\"{style_attr}{role_attr}>{icon_markup}</span>")
    };

    let (al_resp, d, t, m) = responsive_str_cascade(&node.props, "align", "left");
    let map_justify = |s: &str| match s {
        "center" => "justify-center",
        "right" => "justify-end",
        _ => "justify-start",
    };
    let (mc, tc, dc) = (map_justify(m), map_justify(t), map_justify(d));
    let mut wrap_cls = vec![
        "od-block-icon".to_owned(),
        "flex".to_owned(),
        "w-full".to_owned(),
        mc.to_owned(),
    ];
    if al_resp && tc != mc {
        wrap_cls.push(format!("md:{tc}"));
    }
    if al_resp && dc != tc {
        wrap_cls.push(format!("lg:{dc}"));
    }
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    wrap_cls.extend(mar_tw);
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    Ok(format!(
        "<div class=\"{}\"{mar_attr}>{inner_html}</div>",
        wrap_cls.join(" "),
    ))
}
