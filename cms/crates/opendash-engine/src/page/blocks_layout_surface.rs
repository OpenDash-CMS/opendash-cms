use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{CssUnit, FieldSpec, SpacingProperty, SpacingValue},
};
use serde_json::Value;

use super::blocks_layout::{spacing_classes_or_attr, str_prop};
use crate::{storage::builder::BuilderRenderContext, template_sec::RenderBudget};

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

pub(super) fn section_spacing_y_px(spacing_y: &str) -> Option<(f64, f64, f64)> {
    match spacing_y {
        "sm" => Some((48.0, 48.0, 32.0)),
        "md" => Some((64.0, 64.0, 48.0)),
        "lg" => Some((96.0, 96.0, 64.0)),
        "xl" => Some((128.0, 128.0, 96.0)),
        _ => None,
    }
}

/// Resolves per-edge responsive `padding` on `core/section` when `spacing_y != "none"` and
/// any `top`/`bottom` padding side is explicitly set, keeping omitted `left`/`right` unset.
pub(super) fn resolve_section_padding_breakpoints(
    props: &BTreeMap<String, Value>,
    fields: &[FieldSpec],
) -> Option<(SpacingValue, SpacingValue, SpacingValue)> {
    let (rd, rt, rm) = section_spacing_y_px(str_prop(props, "spacing_y", "none"))?;
    if !has_spacing_axis(props, "padding", &["top", "bottom"]) {
        return None;
    }
    let spec = fields.iter().find(|f| f.key == "padding");
    let fallback = spec
        .and_then(|f| f.default.as_ref())
        .and_then(|v| serde_json::from_value::<SpacingValue>(v.clone()).ok());
    let responsive = spec.map(|f| f.responsive).unwrap_or(true);
    let (d_raw, t_raw, m_raw) = crate::template_sec::extract_spacing_breakpoint_values(
        props.get("padding"),
        fallback,
        responsive,
    );
    let d_sv = d_raw.unwrap_or_default();
    let t_sv = t_raw.unwrap_or_default();
    let m_sv = m_raw.unwrap_or_default();

    let d_eff = SpacingValue {
        top: d_sv.top.or(Some(rd)),
        right: d_sv.right,
        bottom: d_sv.bottom.or(Some(rd)),
        left: d_sv.left,
    };
    let t_eff = SpacingValue {
        top: t_sv.top.or(d_sv.top).or(Some(rt)),
        right: t_sv.right.or(d_sv.right),
        bottom: t_sv.bottom.or(d_sv.bottom).or(Some(rt)),
        left: t_sv.left.or(d_sv.left),
    };
    let m_eff = SpacingValue {
        top: m_sv.top.or(t_sv.top).or(d_sv.top).or(Some(rm)),
        right: m_sv.right.or(t_sv.right).or(d_sv.right),
        bottom: m_sv.bottom.or(t_sv.bottom).or(d_sv.bottom).or(Some(rm)),
        left: m_sv.left.or(t_sv.left).or(d_sv.left),
    };
    Some((d_eff, t_eff, m_eff))
}

pub(super) fn section_padding_classes_or_attr(
    fields: &[FieldSpec],
    props: &BTreeMap<String, Value>,
) -> (Vec<String>, bool, bool) {
    if let Some((d_eff, t_eff, m_eff)) = resolve_section_padding_breakpoints(props, fields) {
        if let Some(classes) = crate::template_sec::spacing_breakpoints_to_tailwind(
            Some(d_eff),
            Some(t_eff),
            Some(m_eff),
            CssUnit::Px,
            SpacingProperty::Padding,
        ) {
            return (classes, false, true);
        }
        return (Vec::new(), true, true);
    }
    let (tw, fb) = spacing_classes_or_attr(fields, props, "padding");
    (tw, fb, false)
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

/// Resolves classes for `core/box_surface` (`surface`, `tone`, `radius`, `hover_effect`) and
/// reports whether `bg_color` is set for inline `--od-box-bg` binding.
pub(super) fn box_surface_classes(
    props: &BTreeMap<String, Value>,
    default_surface: &str,
    default_radius: &str,
    apply_default_radius: bool,
) -> (Vec<String>, bool) {
    let surface = str_prop(props, "surface", default_surface);
    let tone = str_prop(props, "tone", "default");
    let hover = str_prop(props, "hover_effect", "none");
    let has_bg = props
        .get("bg_color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());

    let mut cls = match surface {
        "flat" => vec!["bg-od-surface".to_owned(), "text-od-text".to_owned()],
        "subtle" => vec![
            "bg-od-surface-alt".to_owned(),
            "text-od-text".to_owned(),
            "border".to_owned(),
            "border-od-border".to_owned(),
        ],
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
        _ => Vec::new(),
    };

    if surface != "none" && tone != "default" {
        match tone {
            "muted" | "neutral" => cls.extend([
                "bg-od-surface-alt".to_owned(),
                "border-od-border".to_owned(),
                "text-od-text".to_owned(),
            ]),
            "accent" | "brand" | "info" => cls.extend([
                "bg-od-primary/10".to_owned(),
                "border-od-primary/30".to_owned(),
                "text-od-text".to_owned(),
            ]),
            "contrast" => cls.extend([
                "bg-od-contrast".to_owned(),
                "border-od-contrast".to_owned(),
                "text-od-contrast-text".to_owned(),
            ]),
            "success" => cls.extend([
                "bg-emerald-500/10".to_owned(),
                "border-emerald-500/30".to_owned(),
                "text-od-text".to_owned(),
            ]),
            "warning" => cls.extend([
                "bg-amber-500/10".to_owned(),
                "border-amber-500/30".to_owned(),
                "text-od-text".to_owned(),
            ]),
            _ => {}
        }
    }

    if surface != "none" || props.contains_key("radius") {
        let radius = str_prop(props, "radius", default_radius);
        if radius == "none" {
            if props.contains_key("radius") {
                cls.push("rounded-none".to_owned());
            }
        } else if (apply_default_radius || props.contains_key("radius"))
            && let Some(r_cls) = surface_radius_class(radius)
        {
            cls.push(r_cls.to_owned());
        }
    }

    match hover {
        "lift" => cls.extend([
            "transition".to_owned(),
            "duration-200".to_owned(),
            "hover:-translate-y-1".to_owned(),
            "hover:shadow-md".to_owned(),
        ]),
        "border" => cls.extend([
            "transition-colors".to_owned(),
            "duration-200".to_owned(),
            "hover:border-od-primary".to_owned(),
        ]),
        "glow" => cls.extend([
            "transition".to_owned(),
            "duration-200".to_owned(),
            "hover:border-od-primary".to_owned(),
            "hover:shadow-md".to_owned(),
        ]),
        _ => {}
    }

    (cls, has_bg)
}

/// Computes `padding` and `margin` Tailwind classes/fallback markers for `core/box_spacing`.
pub(super) fn block_spacing_wrappers(
    state: &BuilderRenderContext,
    block_id: &str,
    props: &BTreeMap<String, Value>,
) -> (Vec<String>, bool, Vec<String>, bool) {
    let fields = state
        .declared_blocks
        .get(block_id)
        .map(|d| d.schema.schema.fields.as_slice())
        .unwrap_or(&[]);
    let (pad_tw, pad_fb) = spacing_classes_or_attr(fields, props, "padding");
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, props, "margin");
    (pad_tw, pad_fb, mar_tw, mar_fb)
}

/// Wraps an already single-root block HTML element in an outer margin element when `margin` is set.
pub(super) fn wrap_margin_if_needed(mar_tw: &[String], mar_fb: bool, inner: String) -> String {
    if inner.is_empty() {
        return inner;
    }
    if mar_fb {
        format!("<div data-od-spacing=\"margin\">{inner}</div>")
    } else if !mar_tw.is_empty() {
        format!("<div class=\"{}\">{inner}</div>", mar_tw.join(" "))
    } else {
        inner
    }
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
) -> String {
    let anim = match str_prop(props, "reveal", "none") {
        a @ ("fade_up" | "fade_in" | "zoom_in") => a,
        _ => return String::new(),
    };
    if !is_preview {
        budget.needs_blocks_js = true;
    }
    let delay = match str_prop(props, "reveal_delay", "0") {
        d @ ("100" | "200" | "300") => format!(" data-od-reveal-delay=\"{d}\""),
        _ => String::new(),
    };
    format!(" data-od-reveal=\"{anim}\"{delay}")
}

pub(super) fn mark_declarative_reveal_js(
    block_id: &str,
    defaulted_props: &BTreeMap<String, Value>,
    is_preview: bool,
    budget: &mut RenderBudget,
) {
    if !is_preview
        && matches!(
            block_id,
            "core/card"
                | "core/banner"
                | "core/stats"
                | "core/testimonial"
                | "core/feature-list"
                | "core/pricing-card"
        )
        && matches!(
            defaulted_props.get("reveal").and_then(Value::as_str),
            Some("fade_up" | "fade_in" | "zoom_in")
        )
    {
        budget.needs_blocks_js = true;
    }
}
