use std::collections::BTreeMap;

use opendash_core::builder::{BlockNode, gap_px_to_tw_step};
use serde_json::Value;

use super::blocks_layout::{NativeParentInfo, responsive_str_cascade};
use crate::storage::page::RegisteredBlockDef;

/// Returns `(is_responsive, desktop, tablet, mobile, has_tablet, has_mobile)`.
pub(super) fn responsive_i64_cascade_flags(
    props: &BTreeMap<String, Value>,
    key: &str,
    default: i64,
) -> (bool, i64, i64, i64, bool, bool) {
    match props.get(key) {
        Some(Value::Object(obj)) => {
            let d = obj
                .get("desktop")
                .and_then(Value::as_i64)
                .unwrap_or(default);
            let has_t = obj.get("tablet").and_then(Value::as_i64).is_some();
            let t = obj.get("tablet").and_then(Value::as_i64).unwrap_or(d);
            let has_m = obj.get("mobile").and_then(Value::as_i64).is_some();
            let m = obj.get("mobile").and_then(Value::as_i64).unwrap_or(t);
            (true, d, t, m, has_t, has_m)
        }
        Some(val) => {
            let v = val.as_i64().unwrap_or(default);
            (false, v, v, v, false, false)
        }
        None => (false, default, default, default, false, false),
    }
}

/// Resolves `(desktop, tablet, mobile, gap_px)` for archive and Commerce tracks.
pub(super) fn resolve_grid_vars(
    props: &BTreeMap<String, Value>,
    default_cols: i64,
    default_gap: i64,
) -> (i64, i64, i64, [i64; 3]) {
    let (is_resp, d_r, t_r, m_r, has_t, has_m) =
        responsive_i64_cascade_flags(props, "columns", default_cols);
    let d = d_r.clamp(1, 6);
    let (t, m) = if !is_resp {
        (d.min(2), 1)
    } else {
        let m_eff = if has_m { m_r.clamp(1, 6) } else { 1 };
        let t_eff = if has_t { t_r.clamp(1, 6) } else { d };
        (t_eff, m_eff)
    };
    let (_, gap_d, gap_t, gap_m, _, _) = responsive_i64_cascade_flags(props, "gap", default_gap);
    (d, t, m, [gap_d, gap_t, gap_m].map(|gap| gap.clamp(0, 64)))
}

#[test]
fn archive_grid_breakpoints() {
    use serde_json::json;
    for (value, expected) in [
        (json!({}), (3, 2, 1, [24; 3])),
        (json!({"columns":1, "gap":0}), (1, 1, 1, [0; 3])),
        (json!({"columns":5,"gap":16}), (5, 2, 1, [16; 3])),
        (
            json!({"columns":{"tablet":4},"gap":{"tablet":12}}),
            (3, 4, 1, [24, 12, 12]),
        ),
        (
            json!({"columns":{"desktop":6,"tablet":3,"mobile":2},"gap":{"desktop":64,"tablet":8,"mobile":0}}),
            (6, 3, 2, [64, 8, 0]),
        ),
        (
            json!({"columns":{"desktop":9,"mobile":-1},"gap":100}),
            (6, 6, 1, [64; 3]),
        ),
    ] {
        assert_eq!(
            resolve_grid_vars(&serde_json::from_value(value).unwrap(), 3, 24),
            expected
        );
    }
}

pub(super) fn gap_classes_and_fallback_px(
    props: &BTreeMap<String, Value>,
    key: &str,
    default_px: i64,
) -> (Vec<String>, Option<i64>) {
    let (_, d_px, t_px, m_px, _, _) = responsive_i64_cascade_flags(props, key, default_px);
    let to_step = |px: i64| u8::try_from(px).ok().and_then(gap_px_to_tw_step);
    if let (Some(gm), Some(gt), Some(gd)) = (to_step(m_px), to_step(t_px), to_step(d_px)) {
        let mut out = vec![format!("gap-{gm}")];
        if gt != gm {
            out.push(format!("md:gap-{gt}"));
        }
        if gd != gt {
            out.push(format!("lg:gap-{gd}"));
        }
        (out, None)
    } else {
        (Vec::new(), Some(d_px.max(0)))
    }
}

pub(super) fn gap_classes_and_fallback_with_var(
    props: &BTreeMap<String, Value>,
    key: &str,
    default_px: i64,
    css_var: &str,
) -> (Vec<String>, String) {
    let (cls, fallback_px) = gap_classes_and_fallback_px(props, key, default_px);
    let style_attr = fallback_px
        .map(|px| format!(" style=\"gap:var({css_var},{px}px);\""))
        .unwrap_or_default();
    (cls, style_attr)
}

/// Resolves `"grid_12"` vs `"equal"` on `core/row` without disturbing legacy starter
/// header/footer templates that specify `columns` alongside `core/column` `span` props.
pub(super) fn resolve_row_layout_mode(
    row_node: &BlockNode,
    active_children: &[(&BlockNode, &RegisteredBlockDef)],
) -> &'static str {
    if let Some(explicit) = row_node.props.get("layout_mode").and_then(Value::as_str) {
        return match explicit.trim() {
            "grid_12" => "grid_12",
            _ => "equal",
        };
    }
    if row_node.props.contains_key("columns") {
        return "equal";
    }
    if active_children
        .iter()
        .any(|(child, _)| child.block_id == "core/column" && child.props.contains_key("span"))
    {
        return "grid_12";
    }
    "equal"
}

pub(super) fn resolve_row_stack_below(row_node: &BlockNode) -> &'static str {
    match row_node
        .props
        .get("stack_below")
        .and_then(Value::as_str)
        .map(str::trim)
    {
        Some("lg") => "lg",
        Some("none") => "none",
        _ => "md",
    }
}

pub(super) fn equal_grid_cols_classes(
    props: &BTreeMap<String, Value>,
    default_cols: i64,
    max_cols: i64,
    stack_below: &str,
    reverse_mobile: bool,
) -> Vec<String> {
    let (is_resp, d_raw, t_raw, m_raw, has_t, has_m) =
        responsive_i64_cascade_flags(props, "columns", default_cols);
    let (d, t, m) = (
        d_raw.clamp(1, max_cols),
        t_raw.clamp(1, max_cols),
        m_raw.clamp(1, max_cols),
    );
    let mut cls = Vec::new();
    match stack_below {
        "none" => {
            let m_eff = if !is_resp {
                d
            } else if has_m {
                m
            } else if has_t {
                t
            } else {
                d
            };
            if !reverse_mobile {
                cls.push(format!("grid-cols-{m_eff}"));
            }
            if is_resp && has_t && t != m_eff {
                cls.push(format!("md:grid-cols-{t}"));
            }
            if is_resp && d != t {
                cls.push(format!("lg:grid-cols-{d}"));
            }
        }
        "lg" => {
            let m_eff = if is_resp && has_m { m } else { 1 };
            if !reverse_mobile {
                cls.push(format!("grid-cols-{m_eff}"));
            }
            if is_resp && has_t && (t != m_eff || reverse_mobile) {
                cls.push(format!("md:grid-cols-{t}"));
            }
            let prev = if is_resp && has_t { t } else { m_eff };
            if d != prev || (reverse_mobile && !has_t) {
                cls.push(format!("lg:grid-cols-{d}"));
            }
        }
        _ => {
            if !is_resp {
                if reverse_mobile {
                    cls.push(format!("md:grid-cols-{d}"));
                } else if d > 1 {
                    cls.push("grid-cols-1".to_owned());
                    cls.push(format!("md:grid-cols-{d}"));
                } else {
                    cls.push("grid-cols-1".to_owned());
                }
            } else {
                let m_eff = if has_m { m } else { 1 };
                if !reverse_mobile {
                    cls.push(format!("grid-cols-{m_eff}"));
                }
                if t != m_eff || reverse_mobile {
                    cls.push(format!("md:grid-cols-{t}"));
                }
                if d != t {
                    cls.push(format!("lg:grid-cols-{d}"));
                }
            }
        }
    }
    cls
}

fn grid_12_child_subspan_flags(
    active_children: &[(&BlockNode, &RegisteredBlockDef)],
) -> (bool, bool) {
    let mut has_mobile_subspan = false;
    let mut has_tablet_subspan = false;
    for (child, _) in active_children {
        if child.block_id != "core/column" {
            continue;
        }
        if let Some(Value::Object(obj)) = child.props.get("span") {
            if obj
                .get("mobile")
                .and_then(Value::as_i64)
                .is_some_and(|v| v.clamp(1, 12) < 12)
            {
                has_mobile_subspan = true;
            }
            if obj
                .get("tablet")
                .and_then(Value::as_i64)
                .is_some_and(|v| v.clamp(1, 12) < 12)
            {
                has_tablet_subspan = true;
            }
        }
    }
    (has_mobile_subspan, has_tablet_subspan)
}

fn format_col_span(prefix: &str, span: i64) -> String {
    if span >= 12 {
        format!("{prefix}col-span-full")
    } else {
        format!("{prefix}col-span-{span}")
    }
}

pub(super) fn row_grid_classes(
    node: &BlockNode,
    active_children: &[(&BlockNode, &RegisteredBlockDef)],
    layout_mode: &str,
    stack_below: &str,
    reverse_mobile: bool,
) -> Vec<String> {
    let container_cls = match (reverse_mobile, stack_below) {
        (true, "lg") => "flex flex-col-reverse lg:grid",
        (true, "none") => "grid",
        (true, _) => "flex flex-col-reverse md:grid",
        (false, _) => "grid",
    };
    let mut grid_cls = vec![container_cls.to_owned()];
    if layout_mode == "grid_12" {
        let (has_mobile_subspan, has_tablet_subspan) = grid_12_child_subspan_flags(active_children);
        match (reverse_mobile, stack_below) {
            (_, "none") => grid_cls.push("grid-cols-12".to_owned()),
            (true, "lg") => grid_cls.push("lg:grid-cols-12".to_owned()),
            (false, "lg") => {
                if has_mobile_subspan {
                    grid_cls.push("grid-cols-12".to_owned());
                } else if has_tablet_subspan {
                    grid_cls.push("grid-cols-1".to_owned());
                    grid_cls.push("md:grid-cols-12".to_owned());
                } else {
                    grid_cls.push("grid-cols-1".to_owned());
                    grid_cls.push("lg:grid-cols-12".to_owned());
                }
            }
            (true, _) => grid_cls.push("md:grid-cols-12".to_owned()),
            (false, _) => {
                if has_mobile_subspan {
                    grid_cls.push("grid-cols-12".to_owned());
                } else {
                    grid_cls.push("grid-cols-1".to_owned());
                    grid_cls.push("md:grid-cols-12".to_owned());
                }
            }
        }
    } else {
        grid_cls.extend(equal_grid_cols_classes(
            &node.props,
            2,
            6,
            stack_below,
            reverse_mobile,
        ));
    }
    grid_cls
}

pub(super) fn column_span_classes(node: &BlockNode, parent: NativeParentInfo<'_>) -> Vec<String> {
    let mut cls = Vec::new();
    let def_span = if parent.active_child_count > 0 && 12 % parent.active_child_count == 0 {
        12 / parent.active_child_count as i64
    } else {
        6
    };
    let (is_resp, d_r, t_r, m_r, has_t, has_m) =
        responsive_i64_cascade_flags(&node.props, "span", def_span);
    let (d, t, m) = (d_r.clamp(1, 12), t_r.clamp(1, 12), m_r.clamp(1, 12));
    match parent.stack_below {
        "none" => {
            if !is_resp {
                cls.push(format_col_span("", d));
            } else {
                let m_eff = if has_m {
                    m
                } else if has_t {
                    t
                } else {
                    d
                };
                cls.push(format_col_span("", m_eff));
                if has_t && t != m_eff {
                    cls.push(format_col_span("md:", t));
                }
                if d != t {
                    cls.push(format_col_span("lg:", d));
                }
            }
        }
        "lg" => {
            let m_eff = if is_resp && has_m { m } else { 12 };
            cls.push(format_col_span("", m_eff));
            if is_resp && has_t && t != m_eff {
                cls.push(format_col_span("md:", t));
            }
            let prev = if is_resp && has_t { t } else { m_eff };
            if d != prev {
                cls.push(format_col_span("lg:", d));
            }
        }
        _ => {
            if !is_resp {
                if d < 12 {
                    cls.push(format_col_span("", 12));
                    cls.push(format_col_span("md:", d));
                } else {
                    cls.push(format_col_span("", 12));
                }
            } else {
                let m_eff = if has_m { m } else { 12 };
                cls.push(format_col_span("", m_eff));
                if t != m_eff {
                    cls.push(format_col_span("md:", t));
                }
                if d != t {
                    cls.push(format_col_span("lg:", d));
                }
            }
        }
    }
    cls
}

pub(super) fn column_row_span_classes(
    node: &BlockNode,
    parent: NativeParentInfo<'_>,
) -> Vec<String> {
    let (is_resp, d_r, t_r, m_r, has_t, has_m) =
        responsive_i64_cascade_flags(&node.props, "row_span", 1);
    let (d, t, m) = (d_r.clamp(1, 4), t_r.clamp(1, 4), m_r.clamp(1, 4));
    if d == 1 && t == 1 && m == 1 {
        return Vec::new();
    }
    let mut cls = Vec::new();
    match parent.stack_below {
        "none" => {
            if !is_resp {
                cls.push(format!("row-span-{d}"));
            } else {
                let m_eff = if has_m {
                    m
                } else if has_t {
                    t
                } else {
                    d
                };
                cls.push(format!("row-span-{m_eff}"));
                if has_t && t != m_eff {
                    cls.push(format!("md:row-span-{t}"));
                }
                if d != t {
                    cls.push(format!("lg:row-span-{d}"));
                }
            }
        }
        "lg" => {
            let m_eff = if is_resp && has_m { m } else { 1 };
            cls.push(format!("row-span-{m_eff}"));
            if is_resp && has_t && t != m_eff {
                cls.push(format!("md:row-span-{t}"));
            }
            let prev = if is_resp && has_t { t } else { m_eff };
            if d != prev {
                cls.push(format!("lg:row-span-{d}"));
            }
        }
        _ => {
            if !is_resp {
                cls.push("row-span-1".to_owned());
                cls.push(format!("md:row-span-{d}"));
            } else {
                let m_eff = if has_m { m } else { 1 };
                cls.push(format!("row-span-{m_eff}"));
                if t != m_eff {
                    cls.push(format!("md:row-span-{t}"));
                }
                if d != t {
                    cls.push(format!("lg:row-span-{d}"));
                }
            }
        }
    }
    cls
}

pub(super) fn column_order_classes(node: &BlockNode) -> Vec<String> {
    if !node.props.contains_key("order") {
        return Vec::new();
    }
    let (is_resp, d, t, m) = responsive_str_cascade(&node.props, "order", "default");
    if d == "default" && t == "default" && m == "default" {
        return Vec::new();
    }
    let map_ord = |s: &str| match s {
        "first" => "order-first",
        "last" => "order-last",
        _ => "order-none",
    };
    let (mc, tc, dc) = (map_ord(m), map_ord(t), map_ord(d));
    let mut cls = vec![mc.to_owned()];
    if is_resp && tc != mc {
        cls.push(format!("md:{tc}"));
    }
    if is_resp && dc != tc {
        cls.push(format!("lg:{dc}"));
    }
    cls
}

pub(super) fn resolve_loop_child_parent<'a>(
    node: &BlockNode,
    active: &[(&'a BlockNode, &'a RegisteredBlockDef)],
) -> NativeParentInfo<'a> {
    if node.block_id == "core/row" {
        let mode = resolve_row_layout_mode(node, active);
        let stack_below = resolve_row_stack_below(node);
        NativeParentInfo {
            layout_mode: Some(mode),
            stack_below,
            active_child_count: active.len(),
            ..Default::default()
        }
    } else {
        NativeParentInfo {
            active_child_count: active.len(),
            ..Default::default()
        }
    }
}
