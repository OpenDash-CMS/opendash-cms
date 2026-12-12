use super::super::escape_html as esc;
use super::{ProductView, render_product_gallery_html};
use opendash_core::builder::BlockNode;

pub(super) fn render(card: &BlockNode, p: &ProductView, vi: bool, preview: bool) -> String {
    let Some(variant) = p
        .variants
        .iter()
        .find(|v| v.is_default)
        .or_else(|| p.variants.first())
    else {
        return String::new();
    };
    let mut html = String::from(
        "<article class=\"od-product-card\" data-od-product-context><form method=\"post\" action=\"/api/public/commerce/cart/items\">",
    );
    let mut has_picker = false;
    let mut has_qty = false;
    let stock = if vi {
        ["Hết hàng", "Còn hàng"]
    } else {
        ["Out of stock", "In stock"]
    };
    fn flatten<'a>(nodes: &'a [BlockNode], out: &mut Vec<(&'a BlockNode, bool)>) {
        for n in nodes {
            out.push((n, false));
            flatten(&n.children, out);
            if matches!(
                n.block_id.as_str(),
                "core/row" | "core/stack" | "core/column"
            ) {
                out.push((n, true));
            }
        }
    }
    let mut nodes = vec![];
    flatten(&card.children, &mut nodes);
    let can_choose = nodes
        .iter()
        .any(|(n, _)| n.block_id == "core/product-variants");
    for (n, closing) in nodes {
        if closing {
            html.push_str("</div>");
            continue;
        }
        let text = |key: &str| esc(n.props.get(key).and_then(|x| x.as_str()).unwrap_or(""));
        let label = text("label");
        if !label.is_empty() {
            html.push_str(&format!("<span>{label}</span>"));
        }
        match n.block_id.as_str() {
            "core/row" => html.push_str("<div class=\"grid grid-cols-1 md:grid-cols-2 gap-4\">"),
            "core/stack" | "core/column" => {
                html.push_str("<div class=\"flex flex-col gap-3 min-w-0\">")
            }
            "core/entry-title" => html.push_str(&format!(
                "<h3><a href=\"{}\">{}</a></h3>",
                esc(p.url.as_deref().unwrap_or("#")),
                esc(&p.title)
            )),
            "core/entry-featured-image" => {
                if let Some(url) = &p.thumbnail_url {
                    html.push_str(&format!(
                        "<img data-od-card-image src=\"{}\" alt=\"{}\">",
                        esc(url),
                        esc(&p.title)
                    ));
                }
            }
            "core/product-gallery" => html.push_str(&render_product_gallery_html(p, true)),
            "core/product-price" => html.push_str(&format!(
                "<span data-od-card-price>{}</span> <del data-od-card-compare>{}</del>",
                esc(&variant.price_formatted),
                esc(variant.compare_at_formatted.as_deref().unwrap_or(""))
            )),
            "core/product-stock" => {
                html.push_str(&format!("<span aria-live=\"polite\" data-od-card-stock data-off=\"{}\" data-on=\"{}\">{}</span>",stock[0],stock[1],stock[variant.in_stock as usize]));
                if n.props
                    .get("show_sku")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true)
                {
                    html.push_str(&format!(
                        " <span data-od-card-sku>{}</span>",
                        esc(variant.sku.as_deref().unwrap_or(""))
                    ));
                }
            }
            "core/product-rating" => html.push_str(&format!(
                "<span>★ {:.1} ({})</span>",
                p.rating_avg.unwrap_or_default(),
                p.review_count
            )),
            "core/product-attributes" => {
                for o in &p.options {
                    html.push_str(&format!(
                        "<p>{}: {}</p>",
                        esc(&o.name),
                        esc(&o.values.join(", "))
                    ));
                }
            }
            "core/product-variants" => {
                has_picker = true;
                html.push_str(if vi {
                    "<label>Phân loại "
                } else {
                    "<label>Variant "
                });
                html.push_str("<select required name=\"variant_id\">");
                for v in &p.variants {
                    let name = [&v.option1, &v.option2, &v.option3]
                        .into_iter()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" / ");
                    html.push_str(&format!("<option value=\"{}\" data-price=\"{}\" data-compare=\"{}\" data-sku=\"{}\" data-image=\"{}\" {} {}>{} — {} {}</option>",v.id,esc(&v.price_formatted),esc(v.compare_at_formatted.as_deref().unwrap_or("")),esc(v.sku.as_deref().unwrap_or("")),esc(v.image_url.as_deref().unwrap_or("")),if v.id==variant.id{"selected"}else{""},if v.in_stock{""}else{"disabled"},esc(if name.is_empty(){&v.title}else{&name}),esc(&v.price_formatted),if v.in_stock{""}else{stock[0]}));
                }
                html.push_str("</select></label>");
            }
            "core/product-quantity" => {
                has_qty = true;
                html.push_str(if vi {
                    "<label>Số lượng "
                } else {
                    "<label>Quantity "
                });
                html.push_str(
                    "<input name=\"qty\" type=\"number\" min=\"1\" required value=\"1\"></label>",
                );
            }
            "core/product-add-to-cart" => {
                let mut label = text("button_label");
                if label.is_empty() {
                    label = if vi {
                        "Thêm vào giỏ"
                    } else {
                        "Add to cart"
                    }
                    .to_owned();
                }
                let sticky = if n.props.get("sticky_mobile").and_then(|v| v.as_bool()) == Some(true)
                {
                    "sticky bottom-0 md:static"
                } else {
                    ""
                };
                html.push_str(&format!(
                    "<button class=\"{sticky}\" type=\"submit\" {}>{label}</button>",
                    if preview
                        || (!can_choose && p.variants.len() != 1)
                        || !p.variants.iter().any(|v| v.in_stock)
                    {
                        "disabled"
                    } else {
                        ""
                    }
                ));
            }
            "core/badge" => html.push_str(&text("text")),
            _ => {}
        }
    }
    if !has_picker {
        if p.variants.len() == 1 && variant.in_stock {
            html.push_str(&format!(
                "<input type=\"hidden\" name=\"variant_id\" value=\"{}\">",
                variant.id
            ));
        } else {
            html.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                esc(p.url.as_deref().unwrap_or("#")),
                esc(&p.title)
            ));
        }
    }
    if !has_qty {
        html.push_str("<input type=\"hidden\" name=\"qty\" value=\"1\">");
    }
    html.push_str("<output aria-live=\"polite\"></output></form></article>");
    html
}
