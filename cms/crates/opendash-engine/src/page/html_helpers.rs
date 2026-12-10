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
