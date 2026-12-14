use super::super::escape_html as esc;
use super::{BlockNode, BuilderRenderContext, prefix_url};

pub(super) fn render(state: &BuilderRenderContext, node: &BlockNode, vi: bool) -> String {
    let shop = esc(&super::storefront_url(
        state,
        opendash_core::commerce::StorefrontSlugRole::Shop,
    ));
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
        return format!("<nav data-od-active-filters><a href=\"{shop}\">{reset}</a></nav>");
    }
    let mut html = format!("<form data-od-facets action=\"{shop}\" method=\"get\">");
    if node.block_id == "core/product-sort" {
        html.push_str("<select name=\"sort\" aria-label=\"Sort\">");
        for (key, en, vn) in [
            ("newest", "Newest", "Mới nhất"),
            ("price_asc", "Price ↑", "Giá tăng"),
            ("price_desc", "Price ↓", "Giá giảm"),
            ("best_selling", "Best selling", "Bán chạy"),
        ] {
            html.push_str(&format!(
                "<option value=\"{key}\">{}</option>",
                if vi { vn } else { en }
            ));
        }
        html.push_str("</select>");
    } else {
        html.push_str(if vi {
            "<details open><summary>Bộ lọc</summary>"
        } else {
            "<details open><summary>Filters</summary>"
        });
        for group in &state.commerce.facets {
            let key = esc(group["key"].as_str().unwrap_or_default());
            let title = esc(group["label"].as_str().unwrap_or_default());
            let single = group["single"].as_bool() == Some(true);
            html.push_str(&format!("<fieldset><legend>{title}</legend>"));
            if single {
                html.push_str(&format!(
                    "<select name=\"{key}\"><option value=\"\">—</option>"
                ));
            }
            for item in group["options"].as_array().into_iter().flatten() {
                let value = esc(item["code"].as_str().unwrap_or_default());
                let label = esc(item["label"].as_str().unwrap_or_default());
                if single {
                    html.push_str(&format!("<option value=\"{value}\">{label}</option>"));
                } else {
                    html.push_str(&format!("<label><input type=\"checkbox\" name=\"{key}\" value=\"{value}\">{label} ({})</label>",item["count"].as_i64().unwrap_or_default()));
                }
            }
            if single {
                html.push_str("</select>");
            }
            html.push_str("</fieldset>");
        }
        html.push_str(
            "<label>★ <input name=\"stars\" type=\"number\" min=\"1\" max=\"5\"></label></details>",
        );
    }
    let submit = esc(text.unwrap_or(if vi { "Áp dụng" } else { "Apply" }));
    html.push_str(&format!("<button type=\"submit\">{submit}</button></form>"));
    html
}
