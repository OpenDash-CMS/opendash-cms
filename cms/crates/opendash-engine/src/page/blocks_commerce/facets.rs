use serde_json::Value;

use super::super::blocks_layout_surface::{
    block_spacing_wrappers, box_surface_classes, wrap_margin_if_needed,
};
use super::super::escape_html as esc;
use super::{BlockNode, BuilderRenderContext, bool_map_prop, commerce_props};

fn humanize_chip_label(raw_label: &str, state: &BuilderRenderContext, vi: bool) -> String {
    let Some((key, val)) = raw_label.split_once(": ") else {
        return raw_label.to_owned();
    };
    match key {
        "q" => format!("{}: {val}", if vi { "Từ khóa" } else { "Search" }),
        "category" => {
            let display = state
                .commerce
                .filter_categories
                .iter()
                .find(|c| c.slug == val)
                .map(|c| c.name.as_str())
                .unwrap_or(val);
            format!("{}: {display}", if vi { "Danh mục" } else { "Category" })
        }
        "tag" => format!("{}: {val}", if vi { "Thẻ" } else { "Tag" }),
        "min_price" => format!("{}: {val}", if vi { "Giá từ" } else { "Min price" }),
        "max_price" => format!("{}: {val}", if vi { "Giá đến" } else { "Max price" }),
        "in_stock" => (if vi { "Còn hàng" } else { "In stock" }).to_owned(),
        "on_sale" => (if vi { "Đang giảm giá" } else { "On sale" }).to_owned(),
        "stars" => format!("{val}★+"),
        other => {
            if let Some(group) = state
                .commerce
                .facets
                .iter()
                .find(|g| g["key"].as_str() == Some(other))
            {
                let g_lbl = group["label"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| other.strip_prefix("attr.").unwrap_or(other));
                let v_lbl = group["options"]
                    .as_array()
                    .and_then(|arr| arr.iter().find(|o| o["code"].as_str() == Some(val)))
                    .and_then(|o| o["label"].as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(val);
                return format!("{g_lbl}: {v_lbl}");
            }
            raw_label.to_owned()
        }
    }
}

fn render_active_filters(
    state: &BuilderRenderContext,
    raw_base: &str,
    text: Option<&str>,
    is_preview: bool,
    vi: bool,
    mar_cls: &[String],
    mar_fb: bool,
) -> String {
    let rt = state.commerce.main_catalog_runtime.as_ref();
    let chips_raw = rt
        .map(|r| r.active_chip_links(raw_base))
        .unwrap_or_default();
    if chips_raw.is_empty() {
        return if is_preview {
            let msg = if vi {
                "Bộ lọc đang áp dụng (ẩn khi trống)"
            } else {
                "Active Filters (hidden when empty)"
            };
            wrap_margin_if_needed(
                mar_cls,
                mar_fb,
                format!(
                    "<div class=\"od-tpl-placeholder rounded border border-dashed border-od-border px-3 py-2 text-xs text-od-muted\">{msg}</div>"
                ),
            )
        } else {
            String::new()
        };
    }
    let base_href = esc(raw_base);
    let reset = esc(text.unwrap_or(if vi {
        "Xóa bộ lọc"
    } else {
        "Clear filters"
    }));
    let chips = chips_raw
        .into_iter()
        .map(|(lbl, url)| {
            let human = humanize_chip_label(&lbl, state, vi);
            format!(
                "<a class=\"od-active-filter-chip\" href=\"{}\">&times; {}</a>",
                esc(&url),
                esc(&human)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    wrap_margin_if_needed(
        mar_cls,
        mar_fb,
        format!(
            "<nav class=\"od-active-filters flex flex-wrap items-center gap-2 text-xs\" data-od-active-filters data-od-ssr-chips=\"1\"><a class=\"od-active-filter-reset underline\" href=\"{base_href}\">{reset}</a>{chips}</nav>"
        ),
    )
}

fn render_facet_group_controls(group: &Value, html: &mut String) {
    let options: Vec<&Value> = group["options"].as_array().into_iter().flatten().collect();
    if options.is_empty() {
        return;
    }
    let key = esc(group["key"].as_str().unwrap_or_default());
    let title = esc(group["label"].as_str().unwrap_or_default());
    let single = group["single"].as_bool() == Some(true);
    let has_swatches = !single
        && options
            .iter()
            .any(|o| o["color"].as_str().is_some() || o["image_url"].as_str().is_some());
    html.push_str(&format!(
        "<fieldset class=\"mt-3\"><legend class=\"text-xs font-semibold uppercase tracking-wide text-od-muted mb-1.5\">{title}</legend>"
    ));
    if single {
        html.push_str(&format!(
            "<select name=\"{key}\" class=\"w-full border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface\"><option value=\"\">—</option>"
        ));
    } else if has_swatches {
        html.push_str("<div class=\"od-facet-swatches flex flex-wrap gap-1.5\">");
    }
    for item in options {
        let value = esc(item["code"].as_str().unwrap_or_default());
        let label = esc(item["label"].as_str().unwrap_or_default());
        let is_sel = item["selected"].as_bool() == Some(true);
        if single {
            let sel = if is_sel { " selected" } else { "" };
            html.push_str(&format!("<option value=\"{value}\"{sel}>{label}</option>"));
        } else if has_swatches {
            let chk = if is_sel { " checked" } else { "" };
            let count = item["count"].as_i64().unwrap_or_default();
            let indicator = if let Some(img_url) = item["image_url"].as_str() {
                format!(
                    "<img src=\"{}\" alt=\"\" aria-hidden=\"true\" class=\"od-swatch-img\">",
                    esc(img_url)
                )
            } else if let Some(color) = item["color"].as_str() {
                format!(
                    "<span class=\"od-swatch-dot\" style=\"background-color:{}\" aria-hidden=\"true\"></span>",
                    esc(color)
                )
            } else {
                String::new()
            };
            html.push_str(&format!(
                "<label class=\"od-swatch-chip\"><input type=\"checkbox\" class=\"sr-only\" name=\"{key}\" value=\"{value}\"{chk}>{indicator}<span>{label}</span><span class=\"text-xs opacity-70\">({count})</span></label>"
            ));
        } else {
            let chk = if is_sel { " checked" } else { "" };
            let count = item["count"].as_i64().unwrap_or_default();
            html.push_str(&format!(
                "<label class=\"flex items-center gap-2 text-sm py-0.5 cursor-pointer\"><input type=\"checkbox\" name=\"{key}\" value=\"{value}\"{chk}><span>{label}</span> <span class=\"text-xs text-od-muted\">({count})</span></label>"
            ));
        }
    }
    if single {
        html.push_str("</select>");
    } else if has_swatches {
        html.push_str("</div>");
    }
    html.push_str("</fieldset>");
}

pub(super) fn render(
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let rt = state.commerce.main_catalog_runtime.as_ref();
    let raw_base = rt
        .and_then(|r| r.catalog_base_url.as_deref())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Shop)
        });
    let base_href = esc(&raw_base);
    let locked_kind = rt.and_then(|r| r.locked_kind());
    let text = props
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, props);

    if node.block_id == "core/product-active-filters" {
        return render_active_filters(state, &raw_base, text, is_preview, vi, &mar_cls, mar_fb);
    }

    if node.block_id == "core/product-sort" {
        let auto_submit = bool_map_prop(props, "auto_submit", true);
        let auto_attr = if auto_submit {
            " data-od-auto-submit=\"1\""
        } else {
            ""
        };
        let active_sort = rt.and_then(|r| r.sort.as_deref()).unwrap_or("");
        let sort_aria = esc(text.unwrap_or(if vi { "Sắp xếp" } else { "Sort" }));
        let mut html = format!(
            "<form class=\"od-commerce-facets od-commerce-sort inline-flex flex-wrap items-center gap-2\" data-od-facets{auto_attr} action=\"{base_href}\" method=\"get\"><select name=\"sort\" aria-label=\"{sort_aria}\" class=\"border border-od-border rounded-lg px-3 py-2 text-sm bg-od-surface\">"
        );
        for (key, en, vn) in [
            ("newest", "Newest", "Mới nhất"),
            ("best_selling", "Best selling", "Bán chạy"),
            ("price_asc", "Price ↑", "Giá tăng"),
            ("price_desc", "Price ↓", "Giá giảm"),
            ("rating_desc", "Highest rated", "Đánh giá cao"),
            ("title_asc", "Title A–Z", "Tên A–Z"),
        ] {
            let sel = if active_sort == key { " selected" } else { "" };
            html.push_str(&format!(
                "<option value=\"{key}\"{sel}>{}</option>",
                if vi { vn } else { en }
            ));
        }
        let submit = esc(text.unwrap_or(if vi { "Áp dụng" } else { "Apply" }));
        let btn = format!(
            "<button type=\"submit\" class=\"px-3.5 py-2 rounded-lg bg-od-primary text-od-primary-text text-sm font-medium\">{submit}</button>"
        );
        html.push_str("</select>");
        if auto_submit {
            html.push_str(&format!("<noscript>{btn}</noscript>"));
        } else {
            html.push_str(&btn);
        }
        html.push_str("</form>");
        return wrap_margin_if_needed(&mar_cls, mar_fb, html);
    }

    let show_category = bool_map_prop(props, "show_category", true);
    let show_price_range = bool_map_prop(props, "show_price_range", true);
    let show_attributes = bool_map_prop(props, "show_attributes", true);
    let show_availability = bool_map_prop(props, "show_availability", true);
    let show_rating = bool_map_prop(props, "show_rating", true);
    let auto_submit = bool_map_prop(props, "auto_submit", false);
    let mobile_drawer = bool_map_prop(props, "mobile_drawer", true);
    let auto_attr = if auto_submit {
        " data-od-auto-submit=\"1\""
    } else {
        ""
    };
    let (mut surf_cls, has_bg) = box_surface_classes(props, "none", "theme", false);
    surf_cls.extend(pad_cls);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let bg_attr = if has_bg {
        " style=\"background-color:var(--od-box-bg);\""
    } else {
        ""
    };

    let mut form = format!(
        "<form class=\"od-commerce-facets space-y-3\" data-od-facets{auto_attr} action=\"{base_href}\" method=\"get\">"
    );
    let heading_lbl = esc(text.unwrap_or(if vi { "Bộ lọc" } else { "Filters" }));
    form.push_str(&format!(
        "<details open class=\"space-y-3\"><summary class=\"font-semibold cursor-pointer\">{heading_lbl}</summary>"
    ));
    if show_category
        && locked_kind != Some("product_cat")
        && !state.commerce.filter_categories.is_empty()
    {
        let active_cat = rt.and_then(|r| r.category.as_deref()).unwrap_or("");
        let cat_lbl = if vi { "Danh mục" } else { "Category" };
        form.push_str(&format!(
            "<fieldset class=\"mt-3\"><legend class=\"text-xs font-semibold uppercase tracking-wide text-od-muted mb-1\">{cat_lbl}</legend><select name=\"category\" class=\"w-full border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface\"><option value=\"\">—</option>"
        ));
        for cat in &state.commerce.filter_categories {
            let sel = if active_cat == cat.slug {
                " selected"
            } else {
                ""
            };
            form.push_str(&format!(
                "<option value=\"{}\"{sel}>{}</option>",
                esc(&cat.slug),
                esc(&cat.name)
            ));
        }
        form.push_str("</select></fieldset>");
    }
    if show_price_range {
        let price_lbl = if vi { "Khoảng giá" } else { "Price range" };
        let (min_ph, max_ph) = if vi {
            ("Giá từ", "Giá đến")
        } else {
            ("Min", "Max")
        };
        let min_v = esc(rt.and_then(|r| r.raw_min.as_deref()).unwrap_or(""));
        let max_v = esc(rt.and_then(|r| r.raw_max.as_deref()).unwrap_or(""));
        form.push_str(&format!(
            "<fieldset class=\"mt-3\"><legend class=\"text-xs font-semibold uppercase tracking-wide text-od-muted mb-1.5\">{price_lbl}</legend>\
            <div class=\"grid grid-cols-2 gap-2\">\
                <input type=\"number\" name=\"min_price\" min=\"0\" step=\"any\" value=\"{min_v}\" placeholder=\"{min_ph}\" aria-label=\"{min_ph}\" class=\"w-full min-w-0 border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface tabular-nums\">\
                <input type=\"number\" name=\"max_price\" min=\"0\" step=\"any\" value=\"{max_v}\" placeholder=\"{max_ph}\" aria-label=\"{max_ph}\" class=\"w-full min-w-0 border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface tabular-nums\">\
            </div></fieldset>"
        ));
    }
    if show_attributes {
        for group in &state.commerce.facets {
            let raw_key = group["key"].as_str().unwrap_or_default();
            if matches!(
                (locked_kind, raw_key),
                (Some("product_tag"), "tag" | "product_tag")
                    | (Some("product_brand"), "brand")
                    | (Some("product_collection"), "collection")
            ) {
                continue;
            }
            render_facet_group_controls(group, &mut form);
        }
    }
    if show_availability {
        let sale_chk = if rt.is_some_and(|r| r.on_sale) {
            " checked"
        } else {
            ""
        };
        let stock_chk = if rt.is_some_and(|r| r.in_stock) {
            " checked"
        } else {
            ""
        };
        let sale_lbl = if vi { "Đang giảm giá" } else { "On sale" };
        let stock_lbl = if vi { "Còn hàng" } else { "In stock" };
        form.push_str(&format!(
            "<div class=\"mt-3 space-y-1.5\"><label class=\"flex items-center gap-2 text-sm cursor-pointer\"><input type=\"checkbox\" name=\"on_sale\" value=\"1\"{sale_chk}><span>{sale_lbl}</span></label><label class=\"flex items-center gap-2 text-sm cursor-pointer\"><input type=\"checkbox\" name=\"in_stock\" value=\"1\"{stock_chk}><span>{stock_lbl}</span></label></div>"
        ));
    }
    if show_rating {
        let rating_lbl = if vi { "Đánh giá" } else { "Rating" };
        let any_lbl = if vi { "Tất cả" } else { "Any" };
        let active_stars = rt.and_then(|r| r.selection.stars);
        form.push_str(&format!(
            "<fieldset class=\"mt-3\"><legend class=\"text-xs font-semibold uppercase tracking-wide text-od-muted mb-1.5\">{rating_lbl}</legend><div class=\"od-star-pills flex flex-wrap gap-1.5\" role=\"radiogroup\" aria-label=\"{rating_lbl}\">"
        ));
        let any_chk = if active_stars.is_none() {
            " checked"
        } else {
            ""
        };
        form.push_str(&format!(
            "<label class=\"od-star-pill\"><input type=\"radio\" class=\"sr-only\" name=\"stars\" value=\"\"{any_chk}><span>{any_lbl}</span></label>"
        ));
        for s in [4_u8, 3, 2, 1] {
            let chk = if active_stars == Some(s) {
                " checked"
            } else {
                ""
            };
            form.push_str(&format!(
                "<label class=\"od-star-pill\"><input type=\"radio\" class=\"sr-only\" name=\"stars\" value=\"{s}\"{chk}><span>{s}★+</span></label>"
            ));
        }
        form.push_str("</div></fieldset>");
    }
    let apply_lbl = if vi { "Áp dụng" } else { "Apply" };
    form.push_str(&format!(
        "</details><div class=\"pt-1 flex flex-wrap items-center gap-2\"><button type=\"submit\" class=\"px-3.5 py-2 rounded-lg bg-od-primary text-od-primary-text text-sm font-medium\">{apply_lbl}</button></div></form>"
    ));

    let extra_cls = surf_cls.join(" ");
    let out = if mobile_drawer {
        let close_lbl = if vi { "Đóng" } else { "Close" };
        let drawer_lbl = esc(text.unwrap_or(if vi {
            "Bộ lọc sản phẩm"
        } else {
            "Filter products"
        }));
        format!(
            "<div class=\"od-filters-shell {extra_cls}\" data-od-filter-drawer{pad_attr}{bg_attr}>\
                <button type=\"button\" class=\"od-filter-drawer-trigger inline-flex items-center gap-2 rounded-lg border border-od-border bg-od-surface px-3.5 py-2 text-sm font-medium\" data-od-filter-drawer-open aria-haspopup=\"dialog\">\
                    <span>{heading_lbl}</span>\
                </button>\
                <div class=\"od-filter-drawer-desktop\" data-od-filter-drawer-slot>{form}</div>\
                <dialog class=\"od-filter-drawer-dialog\" data-od-filter-drawer-dialog aria-label=\"{drawer_lbl}\">\
                    <div class=\"od-drawer-header\">\
                        <span class=\"font-semibold text-base\">{drawer_lbl}</span>\
                        <button type=\"button\" class=\"px-2 py-1 text-lg leading-none\" data-od-dialog-close aria-label=\"{close_lbl}\">&times;</button>\
                    </div>\
                    <div class=\"od-drawer-body\" data-od-filter-drawer-body></div>\
                </dialog>\
            </div>"
        )
    } else if extra_cls.is_empty() && !pad_fb && !has_bg {
        form
    } else {
        format!("<div class=\"{extra_cls}\"{pad_attr}{bg_attr}>{form}</div>")
    };
    wrap_margin_if_needed(&mar_cls, mar_fb, out)
}
