use super::*;

/// Canonical link: only currently resolved node IDs with valid nondefault pages
/// survive. Unknown query parameters, duplicates and invalid values are dropped.
pub(super) fn list_page_href(
    base_path: &str,
    lists: &ListResults,
    node_id: &str,
    target: i64,
) -> String {
    let mut pages = std::collections::BTreeMap::new();
    for (id, current) in lists {
        let ResolvedList::Page {
            page, out_of_range, ..
        } = current
        else {
            continue;
        };
        let effective = if id == node_id {
            target
        } else if *out_of_range {
            1
        } else {
            *page
        };
        if (2..=100).contains(&effective) {
            pages.insert(id.clone(), effective);
        }
    }
    CanonicalUrlBuilder::list_pages(base_path, &pages)
}

/// Registers a core or active theme custom icon if available; returns `None` silently on public
/// renders or `[? name]` indicator in preview if a valid custom icon is absent after theme switch.
pub(super) fn render_icon_nonce_or_placeholder(
    budget: &mut crate::template_sec::RenderBudget,
    name: &str,
    class: Option<&str>,
    is_preview: bool,
) -> Result<Option<String>, &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !budget.icon_nonces.has_icon(trimmed) {
        if is_preview {
            return Ok(Some(format!(
                "<span class=\"inline-flex items-center rounded border border-dashed border-od-border px-1.5 py-0.5 font-mono text-[11px] text-od-muted\">[? {}]</span>",
                render::escape_html(trimmed),
            )));
        }
        return Ok(None);
    }
    crate::template_sec::register_core_icon_in_budget(budget, trimmed, class)
}

fn parse_pos_int_or_str(val: Option<&serde_json::Value>) -> Option<i64> {
    let v = val?;
    v.as_i64()
        .or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite() && f.fract() == 0.0)
                .map(|f| f as i64)
        })
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

/// Resolves scalar or responsive `{desktop, tablet, mobile}` integer/string props with
/// desktop->tablet->mobile cascade clamped to `min..=max`.
pub(super) fn responsive_positive_int_or_str_cascade(
    props: &std::collections::BTreeMap<String, serde_json::Value>,
    key: &str,
    default_val: i64,
    min: i64,
    max: i64,
) -> (bool, i64, i64, i64) {
    match props.get(key) {
        Some(serde_json::Value::Object(obj)) => {
            let d = parse_pos_int_or_str(obj.get("desktop"))
                .unwrap_or(default_val)
                .clamp(min, max);
            let t = parse_pos_int_or_str(obj.get("tablet"))
                .unwrap_or(d)
                .clamp(min, max);
            let m = parse_pos_int_or_str(obj.get("mobile"))
                .unwrap_or(t)
                .clamp(min, max);
            (true, d, t, m)
        }
        scalar => {
            let v = parse_pos_int_or_str(scalar)
                .unwrap_or(default_val)
                .clamp(min, max);
            (false, v, v, v)
        }
    }
}

pub(super) fn clamp_max_lines_class(raw: &str) -> Option<&'static str> {
    match raw {
        "1" => Some("line-clamp-1"),
        "2" => Some("line-clamp-2"),
        "3" => Some("line-clamp-3"),
        "4" => Some("line-clamp-4"),
        _ => None,
    }
}

/// Computes shared Tailwind typography, responsive size/align, and line-clamp classes for heading blocks.
pub(super) fn heading_typography_classes(
    props: &std::collections::BTreeMap<String, serde_json::Value>,
    default_size: &str,
    always_emit_align: bool,
) -> (Vec<String>, bool) {
    let weight_cls = match super::blocks_leaf::str_prop(props, "weight", "bold") {
        "normal" => "font-normal",
        "medium" => "font-medium",
        "semibold" => "font-semibold",
        "extrabold" => "font-extrabold",
        _ => "font-bold",
    };
    let font_cls = match super::blocks_leaf::str_prop(props, "font_family", "heading") {
        "body" => "font-od-body",
        "mono" => "font-od-mono",
        _ => "font-od-heading",
    };
    let mut cls = vec![font_cls.to_owned(), weight_cls.to_owned()];

    let fallback_cls = match default_size {
        "3xl" => "text-3xl",
        _ => "text-2xl",
    };
    let map_size = |s: &str| match s {
        "xs" => "text-xs",
        "sm" => "text-sm",
        "base" | "md" => "text-base",
        "lg" => "text-lg",
        "xl" => "text-xl",
        "2xl" => "text-2xl",
        "3xl" => "text-3xl",
        "4xl" => "text-4xl",
        "5xl" => "text-5xl",
        "6xl" => "text-6xl",
        "display" => "od-text-display",
        _ => fallback_cls,
    };
    let (size_resp, ds, ts, ms) =
        super::blocks_layout::responsive_str_cascade(props, "size", default_size);
    let (sm_c, md_c, lg_c) = (map_size(ms), map_size(ts), map_size(ds));
    cls.push(sm_c.to_owned());
    if size_resp && md_c != sm_c && md_c != "od-text-display" {
        cls.push(format!("md:{md_c}"));
    }
    if size_resp && lg_c != md_c && lg_c != "od-text-display" {
        cls.push(format!("lg:{lg_c}"));
    }

    let mut is_center_align = false;
    if always_emit_align || props.contains_key("align") {
        let (al_resp, da, ta, ma) =
            super::blocks_layout::responsive_str_cascade(props, "align", "left");
        is_center_align = da == "center";
        let map_align = |s: &str| match s {
            "center" => "text-center",
            "right" => "text-right",
            "justify" => "text-justify",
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
    if let Some(lc) =
        clamp_max_lines_class(super::blocks_leaf::str_prop(props, "max_lines", "none"))
    {
        cls.push(lc.to_owned());
    }
    (cls, is_center_align)
}
