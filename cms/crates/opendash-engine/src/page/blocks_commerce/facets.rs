use super::super::escape_html as esc;
use super::{BlockNode, BuilderRenderContext};

pub(super) fn render(state: &BuilderRenderContext, node: &BlockNode, vi: bool) -> String {
    let rt = state.commerce.main_catalog_runtime.as_ref();
    let raw_base = rt
        .and_then(|r| r.catalog_base_url.as_deref())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Shop)
        });
    let base_href = esc(&raw_base);
    let locked_kind = rt.and_then(|r| r.locked_kind());
    let text = node
        .props
        .get("label")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    if node.block_id == "core/product-active-filters" {
        let reset = esc(text.unwrap_or(if vi {
            "Xóa bộ lọc"
        } else {
            "Clear filters"
        }));
        let chips = rt
            .filter(|r| r.has_active_filters())
            .map(|r| {
                r.active_chip_links(&raw_base)
                    .into_iter()
                    .map(|(lbl, url)| {
                        format!(
                            "<a class=\"od-active-filter-chip\" href=\"{}\">&times; {}</a>",
                            esc(&url),
                            esc(&lbl)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        return format!(
            "<nav class=\"od-active-filters flex flex-wrap items-center gap-2 text-xs\" data-od-active-filters><a class=\"underline\" href=\"{base_href}\">{reset}</a>{chips}</nav>"
        );
    }
    let mut html = format!(
        "<form class=\"od-commerce-facets\" data-od-facets action=\"{base_href}\" method=\"get\">"
    );
    if node.block_id == "core/product-sort" {
        let active_sort = rt.and_then(|r| r.sort.as_deref()).unwrap_or("");
        html.push_str("<select name=\"sort\" aria-label=\"Sort\" class=\"border border-od-border rounded-lg px-3 py-2 text-sm bg-od-surface\">");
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
        html.push_str("</select>");
    } else {
        html.push_str(if vi {
            "<details open class=\"space-y-3\"><summary class=\"font-semibold cursor-pointer\">Bộ lọc</summary>"
        } else {
            "<details open class=\"space-y-3\"><summary class=\"font-semibold cursor-pointer\">Filters</summary>"
        });
        if locked_kind != Some("product_cat") && !state.commerce.filter_categories.is_empty() {
            let active_cat = rt.and_then(|r| r.category.as_deref()).unwrap_or("");
            let cat_lbl = if vi { "Danh mục" } else { "Category" };
            html.push_str(&format!(
                "<fieldset class=\"mt-3\"><legend class=\"text-xs font-semibold uppercase tracking-wide text-od-muted mb-1\">{cat_lbl}</legend><select name=\"category\" class=\"w-full border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface\"><option value=\"\">—</option>"
            ));
            for cat in &state.commerce.filter_categories {
                let sel = if active_cat == cat.slug {
                    " selected"
                } else {
                    ""
                };
                html.push_str(&format!(
                    "<option value=\"{}\"{sel}>{}</option>",
                    esc(&cat.slug),
                    esc(&cat.name)
                ));
            }
            html.push_str("</select></fieldset>");
        }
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
            let key = esc(raw_key);
            let title = esc(group["label"].as_str().unwrap_or_default());
            let single = group["single"].as_bool() == Some(true);
            html.push_str(&format!("<fieldset class=\"mt-3\"><legend class=\"text-xs font-semibold uppercase tracking-wide text-od-muted mb-1\">{title}</legend>"));
            if single {
                html.push_str(&format!(
                    "<select name=\"{key}\" class=\"w-full border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface\"><option value=\"\">—</option>"
                ));
            }
            for item in group["options"].as_array().into_iter().flatten() {
                let value = esc(item["code"].as_str().unwrap_or_default());
                let label = esc(item["label"].as_str().unwrap_or_default());
                let is_sel = item["selected"].as_bool() == Some(true);
                if single {
                    let sel = if is_sel { " selected" } else { "" };
                    html.push_str(&format!("<option value=\"{value}\"{sel}>{label}</option>"));
                } else {
                    let chk = if is_sel { " checked" } else { "" };
                    html.push_str(&format!("<label class=\"flex items-center gap-2 text-sm py-0.5\"><input type=\"checkbox\" name=\"{key}\" value=\"{value}\"{chk}>{label} ({})</label>",item["count"].as_i64().unwrap_or_default()));
                }
            }
            if single {
                html.push_str("</select>");
            }
            html.push_str("</fieldset>");
        }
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
        let stars_val = rt
            .and_then(|r| r.selection.stars)
            .map(|s| s.to_string())
            .unwrap_or_default();
        html.push_str(&format!(
            "<div class=\"mt-3 space-y-1.5\"><label class=\"flex items-center gap-2 text-sm\"><input type=\"checkbox\" name=\"on_sale\" value=\"1\"{sale_chk}>{sale_lbl}</label><label class=\"flex items-center gap-2 text-sm\"><input type=\"checkbox\" name=\"in_stock\" value=\"1\"{stock_chk}>{stock_lbl}</label><label class=\"flex items-center gap-2 text-sm\">★ <input name=\"stars\" type=\"number\" min=\"1\" max=\"5\" value=\"{stars_val}\" class=\"w-20 border border-od-border rounded px-2 py-1 text-sm bg-od-surface\"></label></div></details>"
        ));
    }
    let submit = esc(text.unwrap_or(if vi { "Áp dụng" } else { "Apply" }));
    html.push_str(&format!("<button type=\"submit\" class=\"mt-3 px-3.5 py-2 rounded-lg bg-od-primary text-od-primary-text text-sm font-medium\">{submit}</button></form>"));
    html
}
