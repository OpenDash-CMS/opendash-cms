use std::collections::BTreeMap;

use opendash_core::{
    builder::{BlockNode, valid_button_option_key},
    field_schema::{FieldSpec, valid_safe_url},
};
use serde_json::Value;

use super::{
    blocks_layout::{responsive_str_cascade, spacing_classes_or_attr},
    blocks_leaf::{link_props, link_rel, str_prop},
    blocks_leaf_content::LeafOptionEnv,
    html_helpers::render_icon_nonce_or_placeholder,
    render::escape_html,
};
use crate::{error::ApiError, error::ApiResult, template_sec::RenderBudget};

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
    fields: &[FieldSpec],
    leaf_opts: LeafOptionEnv<'_>,
    is_preview: bool,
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
        render_icon_nonce_or_placeholder(
            budget,
            icon_name,
            Some("od-btn-icon w-4 h-4 shrink-0"),
            is_preview,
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
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    let align_cascade = node
        .props
        .contains_key("align")
        .then(|| responsive_str_cascade(&node.props, "align", "inline"));
    let is_inline = match align_cascade {
        None => true,
        Some((_, d, t, m)) => d == "inline" && t == "inline" && m == "inline",
    };
    let mut link_cls: Vec<String> = cls.into_iter().map(str::to_owned).collect();
    if is_inline {
        link_cls.extend(mar_tw);
        return Ok(format!(
            "<a href=\"{}\"{target_attr} rel=\"{rel_attr}\" class=\"{}\"{mar_attr}>{inner}</a>",
            escape_html(url),
            link_cls.join(" "),
        ));
    }
    let link_html = format!(
        "<a href=\"{}\"{target_attr} rel=\"{rel_attr}\" class=\"{}\">{inner}</a>",
        escape_html(url),
        link_cls.join(" "),
    );
    let (al_resp, d, t, m) = align_cascade.expect("checked above");
    let map_justify = |s: &str| match s {
        "center" => "justify-center",
        "right" => "justify-end",
        _ => "justify-start",
    };
    let (mc, tc, dc) = (map_justify(m), map_justify(t), map_justify(d));
    let mut wrap_cls = vec![
        "od-btn-wrap".to_owned(),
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
    wrap_cls.extend(mar_tw);
    Ok(format!(
        "<div class=\"{}\"{mar_attr}>{link_html}</div>",
        wrap_cls.join(" ")
    ))
}

pub(super) fn render_badge(
    node: &BlockNode,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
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
        render_icon_nonce_or_placeholder(
            budget,
            icon_name,
            Some("od-badge-icon w-3.5 h-3.5 shrink-0"),
            is_preview,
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
