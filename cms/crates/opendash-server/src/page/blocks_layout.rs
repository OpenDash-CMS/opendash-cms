use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{FieldSpec, SpacingValue, valid_color_value, valid_sha256_media_id},
};
use serde_json::Value;

use super::blocks_layout_grid::{
    column_span_classes, gap_classes_and_fallback_px, gap_classes_and_fallback_with_var,
    resolve_row_layout_mode, resolve_row_stack_below, responsive_i64_cascade_flags,
    row_grid_classes,
};
use super::blocks_layout_surface::{
    container_surface_classes, has_spacing_axis, section_border_classes, section_spacing_y_classes,
    section_surface_classes, stack_max_width_class,
};
use crate::{error::ApiResult, storage::page::RegisteredBlockDef, template_sec::RenderBudget};

#[derive(Debug, Clone, Copy)]
pub(super) struct NativeParentInfo<'a> {
    pub parent_node_scope: Option<&'a str>,
    pub layout_mode: Option<&'static str>,
    pub stack_below: &'static str,
    pub active_child_count: usize,
    pub child_index: usize,
    pub initial_active_index: usize,
    pub in_deferred_media: bool,
    pub in_popup: bool,
}

impl Default for NativeParentInfo<'_> {
    fn default() -> Self {
        Self {
            parent_node_scope: None,
            layout_mode: None,
            stack_below: "md",
            active_child_count: 0,
            child_index: 0,
            initial_active_index: 0,
            in_deferred_media: false,
            in_popup: false,
        }
    }
}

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

fn bool_prop(props: &BTreeMap<String, Value>, key: &str, default: bool) -> bool {
    props.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub(super) fn responsive_str_cascade<'a>(
    props: &'a BTreeMap<String, Value>,
    key: &str,
    default: &'a str,
) -> (bool, &'a str, &'a str, &'a str) {
    match props.get(key) {
        Some(Value::Object(obj)) => {
            let d = obj
                .get("desktop")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default);
            let t = obj
                .get("tablet")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(d);
            let m = obj
                .get("mobile")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(t);
            (true, d, t, m)
        }
        _ => {
            let v = str_prop(props, key, default);
            (false, v, v, v)
        }
    }
}

pub(super) fn responsive_i64_cascade(
    props: &BTreeMap<String, Value>,
    key: &str,
    default: i64,
) -> (bool, i64, i64, i64, bool) {
    let (is_resp, d, t, m, _has_t, has_m) = responsive_i64_cascade_flags(props, key, default);
    (is_resp, d, t, m, has_m)
}

pub(super) fn spacing_classes_or_attr(
    fields: &[FieldSpec],
    props: &BTreeMap<String, Value>,
    key: &str,
) -> (Vec<String>, bool) {
    let Some(spec) = fields.iter().find(|f| f.key == key) else {
        return (Vec::new(), false);
    };
    let default_sv = spec
        .default
        .as_ref()
        .and_then(|v| serde_json::from_value::<SpacingValue>(v.clone()).ok());
    let Some(classes) = crate::template_sec::spacing_field_tailwind_classes(
        props.get(key),
        default_sv,
        spec.responsive,
        spec.effective_unit(),
        spec.effective_spacing_property(),
    ) else {
        return (Vec::new(), true);
    };
    (classes, false)
}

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

fn render_section(node: &BlockNode, fields: &[FieldSpec], child_nonce: &str) -> String {
    let tag = match str_prop(&node.props, "tag", "section") {
        "header" => "header",
        "footer" => "footer",
        _ => "section",
    };
    let bleed = bool_prop(&node.props, "bleed", false);
    let narrow_px = !has_spacing_axis(&node.props, "padding", &["left", "right"]);
    let width_cls = if bleed {
        "max-w-none"
    } else {
        match str_prop(&node.props, "content_width", "boxed") {
            "narrow" if narrow_px => "max-w-3xl mx-auto px-4 sm:px-6",
            "narrow" => "max-w-3xl mx-auto",
            "full" => "max-w-none",
            "wide" => "max-w-screen-2xl mx-auto",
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
    if let Some(s) = scheme_cls {
        outer_cls.push(s.to_owned());
    }
    for s in section_surface_classes(surface, scheme_cls.is_none()) {
        outer_cls.push(s.to_owned());
    }
    for b in section_border_classes(str_prop(&node.props, "border", "none")) {
        outer_cls.push((*b).to_owned());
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
        "<{tag} class=\"{}\"{mar_attr}{style_attr}>{overlay_html}<div class=\"{}\"{pad_attr}>{child_nonce}</div></{tag}>",
        outer_cls.join(" "),
        inner_cls.join(" "),
    )
}

fn render_row(
    node: &BlockNode,
    fields: &[FieldSpec],
    active_children: &[(&BlockNode, &RegisteredBlockDef)],
    child_nonce: &str,
) -> String {
    let layout_mode = resolve_row_layout_mode(node, active_children);
    let stack_below = resolve_row_stack_below(node);
    let reverse_mobile = bool_prop(&node.props, "reverse_mobile", false);
    let mut grid_cls = row_grid_classes(node, layout_mode, stack_below, reverse_mobile);
    grid_cls.push(
        match str_prop(&node.props, "v_align", "stretch") {
            "start" => "items-start",
            "center" => "items-center",
            "end" => "items-end",
            _ => "items-stretch",
        }
        .to_owned(),
    );
    grid_cls.push(
        match str_prop(&node.props, "h_align", "start") {
            "center" => "justify-center",
            "end" => "justify-end",
            "between" => "justify-between",
            _ => "justify-start",
        }
        .to_owned(),
    );
    let (gap_cls, style_attr) =
        gap_classes_and_fallback_with_var(&node.props, "gap", 24, "--od-row-gap");
    grid_cls.extend(gap_cls);
    let (pad_tw, pad_fb) = spacing_classes_or_attr(fields, &node.props, "padding");
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    grid_cls.extend(pad_tw);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    if mar_fb {
        format!(
            "<div class=\"od-row builder-row\" data-od-spacing=\"margin\"><div class=\"{}\"{pad_attr}{style_attr}>{child_nonce}</div></div>",
            grid_cls.join(" "),
        )
    } else {
        let mut all_cls = vec!["od-row".to_owned(), "builder-row".to_owned()];
        all_cls.extend(grid_cls);
        all_cls.extend(mar_tw);
        format!(
            "<div class=\"{}\"{pad_attr}{style_attr}>{child_nonce}</div>",
            all_cls.join(" "),
        )
    }
}

fn render_column(
    node: &BlockNode,
    fields: &[FieldSpec],
    child_nonce: &str,
    parent: NativeParentInfo,
) -> String {
    let mut cls = vec![
        "od-column".to_owned(),
        "builder-column".to_owned(),
        "flex".to_owned(),
        "flex-col".to_owned(),
    ];
    if parent.layout_mode == Some("grid_12") {
        cls.extend(column_span_classes(node, parent));
    }
    if node.props.contains_key("text_align") {
        let (is_resp, d, t, m) = responsive_str_cascade(&node.props, "text_align", "start");
        let map_align = |s: &str| match s {
            "center" => "text-center",
            "end" => "text-right",
            "justify" => "text-justify",
            _ => "text-left",
        };
        let (mc, tc, dc) = (map_align(m), map_align(t), map_align(d));
        cls.push(mc.to_owned());
        if is_resp && tc != mc {
            cls.push(format!("md:{tc}"));
        }
        if is_resp && dc != tc {
            cls.push(format!("lg:{dc}"));
        }
    }
    cls.push(
        match str_prop(&node.props, "v_align", "start") {
            "center" => "justify-center",
            "end" => "justify-end",
            "stretch" => "justify-stretch",
            _ => "justify-start",
        }
        .to_owned(),
    );
    match str_prop(&node.props, "radius", "none") {
        "sm" => cls.push("rounded-sm".to_owned()),
        "md" => cls.push("rounded-md".to_owned()),
        "lg" => cls.push("rounded-lg".to_owned()),
        "xl" => cls.push("rounded-xl".to_owned()),
        "2xl" => cls.push("rounded-2xl".to_owned()),
        _ => {}
    }
    if bool_prop(&node.props, "sticky", false) {
        cls.extend(["sticky", "top-4", "self-start"].map(str::to_owned));
    }
    let has_bg = node
        .props
        .get("bg_color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let style_attr = if has_bg {
        " style=\"background-color:var(--od-col-bg);\""
    } else {
        ""
    };
    let (pad_tw, pad_fb) = spacing_classes_or_attr(fields, &node.props, "padding");
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    cls.extend(pad_tw);
    cls.extend(container_surface_classes(&node.props, "none", true));
    if mar_fb {
        cls.push("min-w-0".to_owned());
        let pad_attr = if pad_fb {
            " data-od-spacing=\"padding\""
        } else {
            ""
        };
        format!(
            "<div data-od-spacing=\"margin\"><div class=\"{}\"{pad_attr}{style_attr}>{child_nonce}</div></div>",
            cls.join(" "),
        )
    } else {
        cls.extend(mar_tw);
        cls.push("min-w-0".to_owned());
        let pad_attr = if pad_fb {
            " data-od-spacing=\"padding\""
        } else {
            ""
        };
        format!(
            "<div class=\"{}\"{pad_attr}{style_attr}>{child_nonce}</div>",
            cls.join(" "),
        )
    }
}

fn render_stack(node: &BlockNode, fields: &[FieldSpec], child_nonce: &str) -> String {
    let mut cls = vec!["od-stack".to_owned(), "flex".to_owned()];
    let (is_resp, d, t, m) = responsive_str_cascade(&node.props, "direction", "column");
    let map_dir = |s: &str| if s == "row" { "flex-row" } else { "flex-col" };
    let (mc, tc, dc) = (map_dir(m), map_dir(t), map_dir(d));
    cls.push(mc.to_owned());
    if is_resp && tc != mc {
        cls.push(format!("md:{tc}"));
    }
    if is_resp && dc != tc {
        cls.push(format!("lg:{dc}"));
    }
    if bool_prop(&node.props, "wrap", true) {
        cls.push("flex-wrap".to_owned());
    }
    cls.push(
        match str_prop(&node.props, "justify", "start") {
            "center" => "justify-center",
            "end" => "justify-end",
            "between" => "justify-between",
            _ => "justify-start",
        }
        .to_owned(),
    );
    cls.push(
        match str_prop(&node.props, "align", "stretch") {
            "start" => "items-start",
            "center" => "items-center",
            "end" => "items-end",
            _ => "items-stretch",
        }
        .to_owned(),
    );
    let (gap_cls, gap_fb) = gap_classes_and_fallback_px(&node.props, "gap", 16);
    cls.extend(gap_cls);
    cls.extend(container_surface_classes(&node.props, "theme", false));
    if let Some(mw) = stack_max_width_class(str_prop(&node.props, "max_width", "none")) {
        cls.push(mw.to_owned());
    }
    if bool_prop(&node.props, "center_box", false) {
        cls.extend(["mx-auto".to_owned(), "w-full".to_owned()]);
    }
    let (pad_tw, pad_fb) = spacing_classes_or_attr(fields, &node.props, "padding");
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    cls.extend(pad_tw);
    let style_attr = gap_fb
        .map(|px| format!(" style=\"gap:{px}px;\""))
        .unwrap_or_default();
    if mar_fb {
        let pad_attr = if pad_fb {
            " data-od-spacing=\"padding\""
        } else {
            ""
        };
        format!(
            "<div data-od-spacing=\"margin\"><div class=\"{}\"{pad_attr}{style_attr}>{child_nonce}</div></div>",
            cls.join(" "),
        )
    } else {
        cls.extend(mar_tw);
        let pad_attr = if pad_fb {
            " data-od-spacing=\"padding\""
        } else {
            ""
        };
        format!(
            "<div class=\"{}\"{pad_attr}{style_attr}>{child_nonce}</div>",
            cls.join(" "),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_native_container(
    node: &BlockNode,
    fields: &[FieldSpec],
    active_children: &[(&BlockNode, &RegisteredBlockDef)],
    child_nonce: &str,
    node_scope: &str,
    parent: NativeParentInfo<'_>,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> ApiResult<Option<String>> {
    match node.block_id.as_str() {
        "core/section" => Ok(Some(render_section(node, fields, child_nonce))),
        "core/row" => Ok(Some(render_row(node, fields, active_children, child_nonce))),
        "core/column" => Ok(Some(render_column(node, fields, child_nonce, parent))),
        "core/stack" => Ok(Some(render_stack(node, fields, child_nonce))),
        "core/tabs" => super::blocks_interactive::render_tabs(
            node,
            fields,
            active_children,
            child_nonce,
            node_scope,
            is_preview,
            budget,
        )
        .map(Some),
        "core/tab-panel" => Ok(Some(super::blocks_interactive::render_tab_panel(
            node,
            fields,
            child_nonce,
            parent,
        ))),
        "core/slider" => super::blocks_interactive::render_slider(
            node,
            fields,
            active_children,
            child_nonce,
            is_preview,
            budget,
        )
        .map(Some),
        "core/slide" => Ok(Some(super::blocks_interactive::render_slide(
            node,
            fields,
            child_nonce,
            parent,
            budget,
        ))),
        "core/popup" => super::blocks_popup::render_popup(
            node,
            fields,
            child_nonce,
            node_scope,
            parent,
            is_preview,
            budget,
        )
        .map(Some),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod responsive_gap_tests {
    use super::*;

    #[test]
    fn off_scale_row_gap_preserves_all_responsive_values() {
        let schema: Value =
            serde_json::from_str(include_str!("../builtin_blocks/row/block.json")).unwrap();
        let fields: Vec<FieldSpec> = serde_json::from_value(schema["fields"].clone()).unwrap();
        let node: BlockNode = serde_json::from_value(serde_json::json!({
            "id": "row", "block_id": "core/row", "props": {
                "gap": {"desktop": 32, "tablet": 20, "mobile": 14}
            }
        }))
        .unwrap();
        assert!(render_row(&node, &fields, &[], "child").contains("gap:var(--od-row-gap,32px)"));
        let (mut desktop, mut tablet, mut mobile) = (String::new(), String::new(), String::new());
        super::super::scoped_css::collect_scoped_css_for_fields(
            &fields,
            &node.props,
            None,
            "row",
            false,
            &Default::default(),
            &mut desktop,
            &mut tablet,
            &mut mobile,
            &mut String::new(),
            &mut String::new(),
            &mut String::new(),
        );
        assert!(desktop.contains("--od-row-gap:32px"));
        assert!(tablet.contains("--od-row-gap:20px"));
        assert!(mobile.contains("--od-row-gap:14px"));
    }
}
