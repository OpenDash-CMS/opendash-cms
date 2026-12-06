use opendash_core::{builder::BlockNode, commerce::format_money};
use serde_json::{Value, json};

use super::{
    BuilderTemplateContext, RenderBudget,
    blocks_commerce_reviews::{render_product_reviews_block_html, render_product_reviews_node},
    escape_html,
};
use crate::{
    content_render::EntryView,
    storage::{
        builder::BuilderRenderContext,
        commerce::{ProductSummaryView, ProductView, PublicProductReviewsPage},
    },
};

pub fn is_commerce_block_id(block_id: &str) -> bool {
    matches!(
        block_id,
        "core/product-grid"
            | "core/product-gallery"
            | "core/product-buy-box"
            | "core/cart-badge"
            | "core/mini-cart"
            | "core/related-products"
            | "core/product-reviews"
    )
}

fn safe_script_json(val: &Value) -> String {
    serde_json::to_string(val)
        .unwrap_or_else(|_| "{}".to_owned())
        .replace('<', "\\u003c")
}

const PRODUCT_PLACEHOLDER_SVG: &str = "<div class=\"aspect-square bg-od-surface-alt flex items-center justify-center text-od-muted/40 rounded-lg\" aria-hidden=\"true\"><svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" class=\"h-12 w-12\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M15.75 10.5V6a3.75 3.75 0 1 0-7.5 0v4.5m11.356-1.993 1.263 12c.07.665-.45 1.243-1.119 1.243H4.25a1.125 1.125 0 0 1-1.12-1.243l1.264-12A1.125 1.125 0 0 1 5.513 7.5h12.974c.576 0 1.059.435 1.119 1.007Z\" /></svg></div>";

pub fn render_product_gallery_html(product: &ProductView, show_thumbs: bool) -> String {
    let first = product
        .gallery_urls
        .first()
        .or(product.thumbnail_url.as_ref())
        .cloned()
        .unwrap_or_default();
    let main_img = if first.is_empty() {
        PRODUCT_PLACEHOLDER_SVG.to_owned()
    } else {
        format!(
            "<img class=\"w-full aspect-square object-cover rounded-lg border border-od-border\" src=\"{}\" alt=\"{}\" data-od-gallery-main>",
            escape_html(&first),
            escape_html(&product.title)
        )
    };
    let thumbs = if show_thumbs && product.gallery_urls.len() > 1 {
        let mut btns = String::from("<div class=\"flex gap-2 mt-3 overflow-x-auto\">");
        for url in &product.gallery_urls {
            btns.push_str(&format!(
                "<button type=\"button\" class=\"w-16 h-16 shrink-0 rounded border border-od-border overflow-hidden\" data-od-gallery-thumb data-src=\"{}\"><img class=\"w-full h-full object-cover\" src=\"{}\" alt=\"\"></button>",
                escape_html(url),
                escape_html(url)
            ));
        }
        btns.push_str("</div>");
        btns
    } else {
        String::new()
    };
    format!(
        "<div class=\"od-product-gallery\" data-od-product-gallery data-entry-id=\"{}\">{main_img}{thumbs}</div>",
        product.entry_id
    )
}

pub fn render_product_buy_box_html(
    product: &ProductView,
    button_label: &str,
    show_sku: bool,
    show_stock: bool,
    vi: bool,
) -> String {
    let def_var = product
        .variants
        .iter()
        .find(|v| v.is_default)
        .or_else(|| product.variants.first());
    let price_str = def_var
        .map(|v| v.price_formatted.as_str())
        .unwrap_or(product.price_formatted.as_str());
    let cmp_html = def_var
        .and_then(|v| v.compare_at_formatted.as_deref())
        .map(|c| {
            format!(
                "<del class=\"text-sm opacity-60\" data-od-compare-at>{}</del>",
                escape_html(c)
            )
        })
        .unwrap_or_else(|| {
            "<del class=\"text-sm opacity-60\" data-od-compare-at hidden></del>".to_owned()
        });

    let sku_html = if show_sku {
        let sku = def_var.and_then(|v| v.sku.as_deref()).unwrap_or("-");
        format!(
            "<div class=\"text-xs opacity-75\">SKU: <span data-od-sku>{}</span></div>",
            escape_html(sku)
        )
    } else {
        String::new()
    };

    let (in_lbl, out_lbl, added_lbl) = if vi {
        ("Còn hàng", "Hết hàng", "Đã thêm vào giỏ")
    } else {
        ("In stock", "Out of stock", "Added to cart")
    };
    let stock_html = if show_stock {
        let in_st = def_var.map_or(product.in_stock, |v| v.in_stock);
        let text = if in_st { in_lbl } else { out_lbl };
        format!(
            "<div class=\"text-sm font-medium\" data-od-stock data-in-stock=\"{in_lbl}\" data-out-of-stock=\"{out_lbl}\">{text}</div>"
        )
    } else {
        String::new()
    };

    let mut opts_html = String::new();
    for opt in &product.options {
        opts_html.push_str(&format!(
            "<div class=\"space-y-1\"><div class=\"text-sm font-medium\">{}</div><div class=\"flex flex-wrap gap-2\">",
            escape_html(&opt.name)
        ));
        for val in &opt.values {
            opts_html.push_str(&format!(
                "<button type=\"button\" class=\"px-3 py-1.5 text-sm border border-od-border rounded\" data-od-opt-idx=\"{}\" data-od-opt-val=\"{}\">{}</button>",
                opt.position,
                escape_html(val),
                escape_html(val)
            ));
        }
        opts_html.push_str("</div></div>");
    }

    let disabled = if def_var.map_or(product.in_stock, |v| v.in_stock) {
        ""
    } else {
        " disabled"
    };
    let payload_json = safe_script_json(&json!({
        "currency": &product.currency,
        "variants": &product.variants,
    }));

    format!(
        "<div class=\"od-buy-box space-y-4\" data-od-buy-box data-entry-id=\"{}\">\
            <div class=\"flex items-baseline gap-3\"><span class=\"text-2xl font-bold\" data-od-price>{}</span>{cmp_html}</div>\
            {sku_html}{stock_html}{opts_html}\
            <div class=\"flex items-center gap-3 pt-2\">\
                <input type=\"number\" class=\"w-20 border border-od-border rounded px-2 py-2 text-center\" data-od-qty min=\"1\" max=\"999\" value=\"1\">\
                <button type=\"button\" class=\"px-5 py-2.5 rounded bg-od-primary text-white font-medium\" data-od-add-to-cart data-added-text=\"{added_lbl}\"{disabled}>{}</button>\
            </div>\
            <p class=\"text-sm\" data-od-buy-msg role=\"status\"></p>\
            <script type=\"application/json\" class=\"od-product-variants-json\">{payload_json}</script>\
        </div>",
        product.entry_id,
        escape_html(price_str),
        escape_html(button_label),
    )
}

pub fn render_default_single_product_section(
    view: &EntryView,
    related_products: &[ProductSummaryView],
    reviews: Option<&PublicProductReviewsPage>,
    locale: &str,
) -> String {
    let Some(ref pval) = view.product else {
        return String::new();
    };
    let Ok(pv) = serde_json::from_value::<ProductView>(pval.clone()) else {
        return String::new();
    };
    let vi = locale.trim().to_ascii_lowercase().starts_with("vi");
    let gal = render_product_gallery_html(&pv, true);
    let buy = render_product_buy_box_html(
        &pv,
        if vi {
            "Thêm vào giỏ"
        } else {
            "Add to cart"
        },
        true,
        true,
        vi,
    );
    let shop_lbl = if vi { "Cửa hàng" } else { "Shop" };
    let cart_lbl = if vi { "Giỏ hàng" } else { "Cart" };
    let related_lbl = if vi {
        "Sản phẩm liên quan"
    } else {
        "Related products"
    };
    let nav = format!(
        "<nav class=\"flex flex-wrap items-center justify-between gap-2 border-b border-od-border pb-3 mb-6 text-sm\">\
            <div class=\"flex items-center gap-2\"><a href=\"/shop\" class=\"underline\">{shop_lbl}</a><span aria-hidden=\"true\">/</span><span>{}</span></div>\
            <a href=\"/cart\" class=\"underline\">{cart_lbl}</a>\
        </nav>",
        escape_html(&view.title)
    );
    let mut out = format!(
        "{nav}<section class=\"grid grid-cols-1 md:grid-cols-2 gap-8 mb-8\">{gal}{buy}</section>"
    );
    if let Some(rp) = reviews {
        let rev_lbl = if vi {
            "Đánh giá sản phẩm"
        } else {
            "Customer reviews"
        };
        out.push_str(&render_product_reviews_block_html(
            pv.entry_id,
            rp,
            rev_lbl,
            10,
            true,
            vi,
        ));
    }
    if !related_products.is_empty() {
        out.push_str(&render_product_grid_cards(
            related_products,
            "4",
            related_lbl,
            vi,
        ));
    }
    out
}

fn render_product_grid_cards(
    items: &[ProductSummaryView],
    cols: &str,
    heading: &str,
    vi: bool,
) -> String {
    let grid_cols = match cols {
        "2" => "grid-cols-1 sm:grid-cols-2",
        "4" => "grid-cols-1 sm:grid-cols-2 lg:grid-cols-4",
        _ => "grid-cols-1 sm:grid-cols-2 lg:grid-cols-3",
    };
    let title_html = if heading.is_empty() {
        String::new()
    } else {
        format!(
            "<h2 class=\"text-2xl font-bold mb-6\">{}</h2>",
            escape_html(heading)
        )
    };
    let mut cards = String::new();
    for item in items {
        let href = item.url.as_deref().unwrap_or("#");
        let img = item
            .thumbnail_url
            .as_deref()
            .map(|u| {
                format!(
                    "<img class=\"w-full aspect-square object-cover\" src=\"{}\" alt=\"{}\">",
                    escape_html(u),
                    escape_html(&item.title)
                )
            })
            .unwrap_or_else(|| PRODUCT_PLACEHOLDER_SVG.to_owned());
        let cmp = item
            .compare_at_formatted
            .as_deref()
            .map(|c| {
                format!(
                    " <del class=\"text-xs opacity-60\">{}</del>",
                    escape_html(c)
                )
            })
            .unwrap_or_default();
        cards.push_str(&format!(
            "<article class=\"border border-od-border rounded-lg overflow-hidden flex flex-col\">\
                <a href=\"{}\">{img}</a>\
                <div class=\"p-4 space-y-2 flex-1 flex flex-col justify-between\">\
                    <h3 class=\"font-semibold\"><a href=\"{}\">{}</a></h3>\
                    <div class=\"text-sm font-medium\">{}{cmp}</div>\
                </div>\
            </article>",
            escape_html(href),
            escape_html(href),
            escape_html(&item.title),
            escape_html(&item.price_formatted),
        ));
    }
    if items.is_empty() {
        let empty_msg = if vi {
            "Chưa có sản phẩm nào."
        } else {
            "No products found."
        };
        cards.push_str(&format!("<p class=\"opacity-70\">{empty_msg}</p>"));
    }
    format!(
        "<section class=\"od-product-grid\">{title_html}<div class=\"grid {grid_cols} gap-6\">{cards}</div></section>"
    )
}

fn resolve_target_product(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
) -> Option<ProductView> {
    if let Some(pid) = node.props.get("product_id").and_then(Value::as_i64)
        && pid > 0
        && let Some(p) = state.commerce.products_by_id.get(&pid)
    {
        return Some(p.clone());
    }
    context
        .and_then(|c| c.template_data)
        .and_then(|td| td.entry)
        .and_then(|e| e.product.as_ref())
        .and_then(|v| serde_json::from_value::<ProductView>(v.clone()).ok())
}

pub(super) fn render_commerce_block(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    _budget: &mut RenderBudget,
) -> Option<String> {
    let vi = opendash_core::commerce::is_vi_locale(&state.locale);
    match node.block_id.as_str() {
        "core/product-grid" => {
            let heading = node
                .props
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let cols = node
                .props
                .get("columns")
                .and_then(Value::as_str)
                .unwrap_or("3");
            let items = state
                .commerce
                .grids
                .get(&node.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            Some(render_product_grid_cards(items, cols, heading, vi))
        }
        "core/related-products" => {
            let heading = node
                .props
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if vi {
                    "Sản phẩm liên quan"
                } else {
                    "Related products"
                })
                .trim();
            let cols = node
                .props
                .get("columns")
                .and_then(Value::as_str)
                .unwrap_or("4");
            let items = state
                .commerce
                .related_products
                .get(&node.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if items.is_empty() && !is_preview {
                Some(String::new())
            } else {
                Some(render_product_grid_cards(items, cols, heading, vi))
            }
        }
        "core/product-gallery" => {
            let show_thumbs = node
                .props
                .get("show_thumbnails")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match resolve_target_product(state, node, context) {
                Some(pv) => Some(render_product_gallery_html(&pv, show_thumbs)),
                None if is_preview => Some(format!(
                    "<div class=\"od-product-gallery border border-dashed p-6 text-center opacity-70\">{}</div>",
                    if vi {
                        "Xem trước thư viện ảnh sản phẩm"
                    } else {
                        "Product Gallery Preview"
                    }
                )),
                None => Some(String::new()),
            }
        }
        "core/product-buy-box" => {
            let btn_lbl = node
                .props
                .get("button_label")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if vi {
                    "Thêm vào giỏ"
                } else {
                    "Add to cart"
                });
            let show_sku = node
                .props
                .get("show_sku")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let show_stock = node
                .props
                .get("show_stock")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match resolve_target_product(state, node, context) {
                Some(pv) => Some(render_product_buy_box_html(
                    &pv, btn_lbl, show_sku, show_stock, vi,
                )),
                None if is_preview => Some(format!(
                    "<div class=\"od-buy-box border border-dashed p-6 opacity-70\">{}</div>",
                    if vi {
                        "Xem trước hộp mua hàng"
                    } else {
                        "Product Buy Box Preview"
                    }
                )),
                None => Some(String::new()),
            }
        }
        "core/product-reviews" => {
            let entry_ctx = context
                .and_then(|c| c.template_data)
                .and_then(|td| td.entry)
                .map(|e| (e.id, e.type_key == "product" || e.product.is_some()));
            Some(render_product_reviews_node(
                state, node, entry_ctx, is_preview, vi,
            ))
        }
        "core/cart-badge" => {
            let label = node
                .props
                .get("label")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if vi { "Giỏ hàng" } else { "Cart" });
            let href = node
                .props
                .get("href")
                .and_then(Value::as_str)
                .filter(|s| s.starts_with('/'))
                .unwrap_or("/cart");
            let cart = context
                .and_then(|c| c.query_bridge.as_ref())
                .and_then(|qb| qb.load_commerce_cart_json());
            let count = cart
                .as_ref()
                .and_then(|c| c.get("item_count").and_then(Value::as_i64))
                .unwrap_or(0);
            Some(format!(
                "<a class=\"od-cart-badge inline-flex items-center gap-2 no-underline\" href=\"{}\" data-od-cart-badge><span>{}</span><span class=\"inline-flex items-center justify-center rounded-full px-2 py-0.5 text-xs font-semibold border\" data-od-cart-badge-count>{count}</span></a>",
                escape_html(href),
                escape_html(label),
            ))
        }
        "core/mini-cart" => {
            let heading = node
                .props
                .get("heading")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if vi {
                    "Giỏ hàng của bạn"
                } else {
                    "Your Cart"
                });
            let checkout_lbl = node
                .props
                .get("checkout_label")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if vi { "Thanh toán" } else { "Checkout" });
            let (empty_lbl, total_lbl, cart_lbl) = if vi {
                ("Giỏ hàng trống", "Tổng", "Giỏ hàng")
            } else {
                ("Your cart is empty.", "Total", "Cart")
            };
            let cart = context
                .and_then(|c| c.query_bridge.as_ref())
                .and_then(|qb| qb.load_commerce_cart_json());
            let count = cart
                .as_ref()
                .and_then(|c| c.get("item_count").and_then(Value::as_i64))
                .unwrap_or(0);
            let total_minor = cart
                .as_ref()
                .and_then(|c| c.get("total_minor").and_then(Value::as_i64))
                .unwrap_or(0);
            let cur = cart
                .as_ref()
                .and_then(|c| c.get("currency"))
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let total_fmt = format_money(total_minor, &cur);
            let mut items_html = String::new();
            if let Some(arr) = cart
                .as_ref()
                .and_then(|c| c.get("items").and_then(Value::as_array))
            {
                for item in arr {
                    let pt = item
                        .get("product_title")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let vt = item
                        .get("variant_title")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let qty = item.get("qty").and_then(Value::as_i64).unwrap_or(1);
                    let lm = item
                        .get("line_total_minor")
                        .and_then(Value::as_i64)
                        .unwrap_or(0);
                    let variant_suffix = if !vt.is_empty() && vt != "Default" {
                        format!(" ({})", escape_html(vt))
                    } else {
                        String::new()
                    };
                    items_html.push_str(&format!(
                        "<li class=\"flex items-center justify-between gap-2 text-sm py-1\"><span>{}{variant_suffix} × {}</span><span class=\"whitespace-nowrap tabular-nums\">{}</span></li>",
                        escape_html(pt), qty, escape_html(&format_money(lm, &cur))
                    ));
                }
            }
            if items_html.is_empty() {
                items_html.push_str(&format!(
                    "<li class=\"text-sm opacity-70\">{empty_lbl}</li>"
                ));
            }
            Some(format!(
                "<div class=\"od-mini-cart border border-od-border rounded-lg p-4 space-y-3\" data-od-mini-cart>\
                    <div class=\"font-semibold\">{} (<span data-od-mini-count>{count}</span>)</div>\
                    <ul class=\"divide-y\" data-od-mini-items data-empty-text=\"{empty_lbl}\">{items_html}</ul>\
                    <div class=\"flex justify-between font-semibold pt-2 border-t\"><span>{total_lbl}</span><span data-od-mini-total>{}</span></div>\
                    <div class=\"flex gap-2\"><a href=\"/cart\" class=\"px-3 py-1.5 border border-od-border rounded text-sm no-underline\">{cart_lbl}</a><a href=\"/checkout\" class=\"px-3 py-1.5 rounded bg-od-primary text-white text-sm no-underline\">{}</a></div>\
                </div>",
                escape_html(heading),
                escape_html(&total_fmt),
                escape_html(checkout_lbl),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_product(in_stock: bool) -> ProductView {
        let qty = if in_stock { 5 } else { 0 };
        let raw = format!(
            r#"{{"entry_id":1,"locale":"en","title":"Starter Guide","slug":"starter-guide","url":"/products/starter-guide","excerpt":"","product_kind":"simple","currency":{{"code":"USD","symbol":"$","symbol_position":"before","decimal_digits":2,"thousand_sep":",","decimal_sep":"."}},"price_min_minor":1999,"price_max_minor":1999,"price_formatted":"$19.99","compare_at_min_minor":null,"compare_at_formatted":null,"in_stock":{in_stock},"total_stock":{qty},"gallery_urls":[],"thumbnail_url":null,"options":[],"variants":[{{"id":10,"sku":"SG-1","title":"Default","option1":null,"option2":null,"option3":null,"price_minor":1999,"price_formatted":"$19.99","compare_at_minor":null,"compare_at_formatted":null,"track_inventory":true,"in_stock":{in_stock},"available_qty":{qty},"image_media_id":null,"image_url":null,"is_default":true}}],"categories":[],"tags":[]}}"#
        );
        serde_json::from_str(&raw).unwrap()
    }

    #[test]
    fn bilingual_studio_blocks_have_no_mixed_locale_copy() {
        let pv = sample_product(true);
        let en_box = render_product_buy_box_html(&pv, "Add to cart", true, true, false);
        assert!(en_box.contains("In stock") && en_box.contains("Added to cart"));
        assert!(!en_box.contains("Còn hàng") && !en_box.contains("Đã thêm vào giỏ"));

        let vi_box = render_product_buy_box_html(&pv, "Thêm vào giỏ", true, true, true);
        assert!(vi_box.contains("Còn hàng") && vi_box.contains("Đã thêm vào giỏ"));

        let en_empty = render_product_grid_cards(&[], "3", "", false);
        assert!(en_empty.contains("No products found."));
        let vi_empty = render_product_grid_cards(&[], "3", "", true);
        assert!(vi_empty.contains("Chưa có sản phẩm nào."));
    }
}
