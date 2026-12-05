use std::collections::BTreeMap;

use opendash_core::{
    builder::{BlockNode, valid_button_option_key},
    field_schema::{FieldSpec, valid_safe_url},
};
use serde_json::Value;

use super::{
    blocks_layout::{NativeParentInfo, responsive_str_cascade, spacing_classes_or_attr},
    blocks_leaf::{link_props, link_rel, str_prop},
    render::escape_html,
};
use crate::{error::ApiError, error::ApiResult, template_sec::RenderBudget};

#[derive(Clone, Copy)]
pub(super) struct LeafOptionEnv<'a> {
    pub options: &'a BTreeMap<String, Value>,
    pub site_options: &'a BTreeMap<String, Value>,
}

pub(super) fn render_heading(node: &BlockNode) -> String {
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
    let mut cls = vec![
        "od-heading".to_owned(),
        "font-od-heading".to_owned(),
        weight_cls.to_owned(),
        "tracking-tight".to_owned(),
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
        "<{level} class=\"{}\"{style_attr}>{inner}</{level}>",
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

fn resolve_option_cta<'a>(
    props: &'a BTreeMap<String, Value>,
    leaf_opts: LeafOptionEnv<'a>,
) -> Option<(&'a str, &'a str, bool, bool)> {
    let key = props
        .get("option_key")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|k| valid_button_option_key(k))?;
    let val = leaf_opts
        .options
        .get(key)
        .or_else(|| leaf_opts.site_options.get(key))?;
    let (url, fallback_label, val_new_tab, nofollow) = match val {
        Value::String(s) => (s.trim(), "", false, false),
        Value::Object(obj) => {
            let url = obj.get("url").and_then(Value::as_str).map(str::trim)?;
            let fallback = obj
                .get("label")
                .or_else(|| obj.get("title"))
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let new_tab = obj.get("new_tab").and_then(Value::as_bool).unwrap_or(false);
            let nofollow = obj
                .get("nofollow")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            (url, fallback, new_tab, nofollow)
        }
        _ => return None,
    };
    if !valid_safe_url(url) {
        return None;
    }
    let label = props
        .get("option_label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_label);
    if label.is_empty() {
        return None;
    }
    let new_tab = val_new_tab
        || props
            .get("open_in_new_tab")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    Some((url, label, new_tab, nofollow))
}

pub(super) fn render_button(
    node: &BlockNode,
    leaf_opts: LeafOptionEnv<'_>,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    let resolved = if str_prop(&node.props, "link_source", "custom") == "option" {
        resolve_option_cta(&node.props, leaf_opts)
    } else {
        link_props(&node.props, "cta")
    };
    let Some((url, label, new_tab, nofollow)) = resolved else {
        return Ok(String::new());
    };
    if label.is_empty() {
        return Ok(String::new());
    }
    let variant = str_prop(&node.props, "variant", "primary");
    let mut cls = vec![
        "od-btn",
        "inline-flex",
        "items-center",
        "justify-center",
        "gap-2",
        "font-medium",
        "transition",
    ];
    let radius_cls = match str_prop(&node.props, "radius", "theme") {
        "none" => "rounded-none",
        "md" => "rounded-md",
        "lg" => "rounded-lg",
        "full" => "rounded-full",
        _ => "rounded-od-btn",
    };
    if variant != "link" {
        cls.push(radius_cls);
    }
    match variant {
        "secondary" => cls.extend(["bg-od-surface-alt", "text-od-text", "hover:opacity-90"]),
        "outline" => cls.extend([
            "border",
            "border-od-border",
            "text-od-text",
            "bg-transparent",
            "hover:bg-od-surface-alt",
        ]),
        "ghost" => cls.extend(["text-od-text", "bg-transparent", "hover:bg-od-surface-alt"]),
        "contrast" => cls.extend([
            "bg-od-contrast",
            "text-od-contrast-text",
            "hover:opacity-90",
        ]),
        "link" => cls.extend([
            "text-od-primary",
            "underline-offset-4",
            "hover:underline",
            "px-0",
            "py-0",
        ]),
        _ => cls.extend(["bg-od-primary", "text-od-primary-text", "hover:opacity-90"]),
    }
    if variant == "link" {
        cls.push(match str_prop(&node.props, "size", "md") {
            "xs" => "text-xs",
            "lg" => "text-base",
            "xl" => "text-lg",
            _ => "text-sm",
        });
    } else {
        match str_prop(&node.props, "size", "md") {
            "xs" => cls.extend(["px-3", "py-1.5", "text-xs"]),
            "sm" => cls.extend(["px-3", "py-1.5", "text-sm"]),
            "lg" => cls.extend(["px-6", "py-3", "text-base"]),
            "xl" => cls.extend(["px-8", "py-4", "text-lg"]),
            _ => cls.extend(["px-4", "py-2", "text-sm"]),
        }
    }
    if node
        .props
        .get("full_width")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        cls.push("w-full");
    }
    let icon_nonce = if let Some(icon_name) = node
        .props
        .get("icon")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        crate::template_sec::register_core_icon_in_budget(
            budget,
            icon_name,
            Some("od-btn-icon w-4 h-4 shrink-0"),
        )
        .map_err(ApiError::bad_request)?
    } else {
        None
    };
    let icon_right = str_prop(&node.props, "icon_pos", "left") == "right";
    let text_html = escape_html(label);
    let inner = match icon_nonce {
        Some(nonce) if icon_right => format!("{text_html}{nonce}"),
        Some(nonce) => format!("{nonce}{text_html}"),
        None => text_html,
    };
    let target_attr = if new_tab { " target=\"_blank\"" } else { "" };
    let rel_attr = link_rel(new_tab, nofollow);
    Ok(format!(
        "<a href=\"{}\"{target_attr} rel=\"{rel_attr}\" class=\"{}\">{inner}</a>",
        escape_html(url),
        cls.join(" "),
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

pub(super) fn render_badge(node: &BlockNode, budget: &mut RenderBudget) -> ApiResult<String> {
    let text = node
        .props
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Featured");
    let variant = str_prop(&node.props, "variant", "subtle");
    let tone = str_prop(&node.props, "tone", "primary");
    let size = str_prop(&node.props, "size", "md");

    let mut cls = vec![
        "od-badge",
        "inline-flex",
        "items-center",
        "gap-1.5",
        "font-semibold",
    ];
    if variant == "eyebrow" {
        cls.extend(["text-xs", "uppercase", "tracking-wider", "rounded-none"]);
        cls.push(match tone {
            "neutral" => "text-od-muted",
            "contrast" => "text-od-contrast",
            "success" => "text-od-text",
            "warning" => "text-od-text",
            _ => "text-od-primary",
        });
    } else {
        cls.push("rounded-full");
        cls.push(if size == "sm" {
            "px-2.5 py-0.5 text-xs"
        } else {
            "px-3 py-1 text-xs"
        });
        match (variant, tone) {
            ("solid", "neutral") => cls.extend([
                "bg-od-surface-alt",
                "text-od-text",
                "border",
                "border-od-border",
            ]),
            ("solid", "contrast") => cls.extend(["bg-od-contrast", "text-od-contrast-text"]),
            ("solid", "success") => cls.extend([
                "bg-emerald-500/10",
                "text-od-text",
                "border",
                "border-emerald-500/30",
            ]),
            ("solid", "warning") => cls.extend([
                "bg-amber-500/10",
                "text-od-text",
                "border",
                "border-amber-500/30",
            ]),
            ("solid", _) => cls.extend(["bg-od-primary", "text-od-primary-text"]),
            ("outline", "contrast") => cls.extend(["border", "border-od-contrast", "text-od-text"]),
            ("outline", "neutral") => cls.extend(["border", "border-od-border", "text-od-muted"]),
            ("outline", "success") => {
                cls.extend(["border", "border-emerald-500/30", "text-od-text"])
            }
            ("outline", "warning") => cls.extend(["border", "border-amber-500/30", "text-od-text"]),
            ("outline", _) => cls.extend(["border", "border-od-primary/30", "text-od-primary"]),
            (_, "neutral") => cls.extend(["bg-od-surface-alt", "text-od-muted"]),
            (_, "contrast") => cls.extend(["bg-od-contrast", "text-od-contrast-text"]),
            (_, "success") => cls.extend([
                "bg-emerald-500/10",
                "text-od-text",
                "border",
                "border-emerald-500/30",
            ]),
            (_, "warning") => cls.extend([
                "bg-amber-500/10",
                "text-od-text",
                "border",
                "border-amber-500/30",
            ]),
            _ => cls.extend(["bg-od-primary/10", "text-od-primary"]),
        }
    }

    let icon_nonce = if let Some(icon_name) = node
        .props
        .get("icon")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        crate::template_sec::register_core_icon_in_budget(
            budget,
            icon_name,
            Some("od-badge-icon w-3.5 h-3.5 shrink-0"),
        )
        .map_err(ApiError::bad_request)?
    } else {
        None
    };
    let text_html = escape_html(text);
    let inner = match icon_nonce {
        Some(nonce) => format!("{nonce}<span>{text_html}</span>"),
        None => format!("<span>{text_html}</span>"),
    };
    let safe_href = node
        .props
        .get("link")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty() && valid_safe_url(u));
    if let Some(url) = safe_href {
        cls.push("hover:opacity-90 transition-opacity");
        Ok(format!(
            "<a href=\"{}\" class=\"{}\">{inner}</a>",
            escape_html(url),
            cls.join(" "),
        ))
    } else {
        Ok(format!("<span class=\"{}\">{inner}</span>", cls.join(" ")))
    }
}
