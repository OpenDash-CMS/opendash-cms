use std::collections::BTreeMap;

use serde_json::Value;

use super::blocks_layout::str_prop;
use crate::template_sec::RenderBudget;

/// Returns `true` when any specified axis key holds an explicit numeric value,
/// checking both flat spacing maps and responsive `{ desktop, tablet, mobile }` maps.
pub(super) fn has_spacing_axis(
    props: &BTreeMap<String, Value>,
    field_key: &str,
    axes: &[&str],
) -> bool {
    let Some(Value::Object(obj)) = props.get(field_key) else {
        return false;
    };
    if axes
        .iter()
        .any(|axis| obj.get(*axis).is_some_and(Value::is_number))
    {
        return true;
    }
    ["desktop", "tablet", "mobile"].into_iter().any(|vp| {
        obj.get(vp).and_then(Value::as_object).is_some_and(|inner| {
            axes.iter()
                .any(|axis| inner.get(*axis).is_some_and(Value::is_number))
        })
    })
}

pub(super) fn section_surface_classes(surface: &str, auto_text: bool) -> Vec<&'static str> {
    match (surface, auto_text) {
        ("surface", true) => vec!["bg-od-surface", "text-od-text"],
        ("surface", false) => vec!["bg-od-surface"],
        ("alt", true) => vec!["bg-od-surface-alt", "text-od-text"],
        ("alt", false) => vec!["bg-od-surface-alt"],
        ("brand", true) => vec!["bg-od-primary", "text-od-primary-text"],
        ("brand", false) => vec!["bg-od-primary"],
        ("contrast", true) => vec!["bg-od-contrast", "text-od-contrast-text"],
        ("contrast", false) => vec!["bg-od-contrast"],
        ("glass", true) => vec!["backdrop-blur-md", "bg-od-surface/75", "text-od-text"],
        ("glass", false) => vec!["backdrop-blur-md", "bg-od-surface/75"],
        _ => Vec::new(),
    }
}

pub(super) fn section_spacing_y_classes(spacing_y: &str) -> &'static [&'static str] {
    match spacing_y {
        "sm" => &["py-8", "md:py-12"],
        "md" => &["py-12", "md:py-16"],
        "lg" => &["py-16", "md:py-24"],
        "xl" => &["py-24", "md:py-32"],
        _ => &[],
    }
}

pub(super) fn section_border_classes(border: &str) -> &'static [&'static str] {
    match border {
        "top" => &["border-t", "border-od-border"],
        "bottom" => &["border-b", "border-od-border"],
        "both" => &["border-y", "border-od-border"],
        _ => &[],
    }
}

pub(super) fn surface_radius_class(radius: &str) -> Option<&'static str> {
    match radius {
        "theme" => Some("rounded-od-card"),
        "sm" => Some("rounded-sm"),
        "md" => Some("rounded-md"),
        "lg" => Some("rounded-lg"),
        "xl" => Some("rounded-xl"),
        "2xl" => Some("rounded-2xl"),
        "full" => Some("rounded-full"),
        _ => None,
    }
}

/// Shared surface preset mapping for `core/column` and `core/stack`.
pub(super) fn container_surface_classes(
    props: &BTreeMap<String, Value>,
    default_radius: &str,
    skip_default_radius_if_set: bool,
) -> Vec<String> {
    let surface = str_prop(props, "surface", "none");
    let mut cls = match surface {
        "flat" => vec!["bg-od-surface".to_owned(), "text-od-text".to_owned()],
        "subtle" => vec!["bg-od-surface-alt".to_owned(), "text-od-text".to_owned()],
        "bordered" => vec![
            "bg-od-surface".to_owned(),
            "text-od-text".to_owned(),
            "border".to_owned(),
            "border-od-border".to_owned(),
        ],
        "elevated" => vec![
            "bg-od-surface".to_owned(),
            "text-od-text".to_owned(),
            "border".to_owned(),
            "border-od-border".to_owned(),
            "shadow-sm".to_owned(),
        ],
        "glass" => vec![
            "backdrop-blur-md".to_owned(),
            "bg-od-surface/75".to_owned(),
            "text-od-text".to_owned(),
            "border".to_owned(),
            "border-od-border/60".to_owned(),
            "shadow-sm".to_owned(),
        ],
        _ => return Vec::new(),
    };
    let explicit_radius = str_prop(props, "radius", default_radius);
    if skip_default_radius_if_set {
        if explicit_radius == "none" && !props.contains_key("radius") {
            cls.push("rounded-od-card".to_owned());
        }
    } else if let Some(r_cls) = surface_radius_class(explicit_radius) {
        cls.push(r_cls.to_owned());
    }
    if !has_spacing_axis(props, "padding", &["top", "right", "bottom", "left"]) {
        cls.push("p-6".to_owned());
    }
    cls
}

pub(super) fn stack_max_width_class(max_width: &str) -> Option<&'static str> {
    match max_width {
        "sm" => Some("max-w-xl"),
        "md" => Some("max-w-2xl"),
        "lg" => Some("max-w-3xl"),
        "xl" => Some("max-w-4xl"),
        _ => None,
    }
}

pub(super) fn bg_gradient_class(gradient: &str) -> Option<&'static str> {
    match gradient {
        "brand_soft" => Some("od-bg-grad-brand-soft"),
        "contrast_glow" => Some("od-bg-grad-contrast-glow"),
        "surface_fade" => Some("od-bg-grad-surface-fade"),
        "radial_spotlight" => Some("od-bg-grad-radial-spotlight"),
        _ => None,
    }
}

pub(super) fn z_index_class(props: &BTreeMap<String, Value>) -> Option<&'static str> {
    match str_prop(props, "z_index", "auto") {
        "10" => Some("z-10"),
        "20" => Some("z-20"),
        "30" => Some("z-30"),
        _ => None,
    }
}

pub(super) fn reveal_attr_and_mark_js(
    props: &BTreeMap<String, Value>,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> &'static str {
    match str_prop(props, "reveal", "none") {
        "fade_up" => {
            if !is_preview {
                budget.needs_blocks_js = true;
            }
            " data-od-reveal=\"fade_up\""
        }
        "fade_in" => {
            if !is_preview {
                budget.needs_blocks_js = true;
            }
            " data-od-reveal=\"fade_in\""
        }
        _ => "",
    }
}

pub(super) fn mark_declarative_reveal_js(
    block_id: &str,
    defaulted_props: &BTreeMap<String, Value>,
    is_preview: bool,
    budget: &mut RenderBudget,
) {
    if !is_preview
        && block_id == "core/card"
        && matches!(
            defaulted_props.get("reveal").and_then(Value::as_str),
            Some("fade_up" | "fade_in")
        )
    {
        budget.needs_blocks_js = true;
    }
}
