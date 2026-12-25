mod buy_box;
mod cart_widgets;
mod categories_search;
mod conversion_blocks;
mod facets;
mod gallery;
mod product_card;
mod product_context;
mod product_context_controls;
mod product_list;
mod wishlist_widgets;

use std::collections::BTreeMap;

use opendash_core::builder::BlockNode;
use serde_json::Value;

use super::{
    BuilderTemplateContext, RenderBudget, blocks_commerce_reviews::render_product_reviews_node,
    blocks_layout_grid::resolve_grid_vars,
};
use crate::{
    content_render::EntryView,
    error::ApiResult,
    storage::{
        builder::BuilderRenderContext,
        commerce::{ProductSummaryView, ProductView, PublicProductReviewsPage},
    },
};

pub use buy_box::render_product_buy_box_html;
pub use gallery::render_product_gallery_html;

pub(super) const PRODUCT_PLACEHOLDER_SVG: &str = "<div class=\"w-full h-full bg-od-surface-alt flex items-center justify-center text-od-muted/40\" aria-hidden=\"true\"><svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" class=\"h-12 w-12\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M15.75 10.5V6a3.75 3.75 0 1 0-7.5 0v4.5m11.356-1.993 1.263 12c.07.665-.45 1.243-1.119 1.243H4.25a1.125 1.125 0 0 1-1.12-1.243l1.264-12A1.125 1.125 0 0 1 5.513 7.5h12.974c.576 0 1.059.435 1.119 1.007Z\" /></svg></div>";

pub fn is_commerce_block_id(block_id: &str) -> bool {
    matches!(
        block_id,
        "core/product-list"
            | "core/product-filters"
            | "core/product-sort"
            | "core/product-active-filters"
            | "core/product-card"
            | "core/product-price"
            | "core/commerce-condition"
            | "core/product-field"
            | "core/product-rating"
            | "core/product-stock"
            | "core/product-variants"
            | "core/product-quantity"
            | "core/product-add-to-cart"
            | "core/product-attributes"
            | "core/product-categories"
            | "core/product-search"
            | "core/product-gallery"
            | "core/product-buy-box"
            | "core/cart-badge"
            | "core/wishlist-badge"
            | "core/mini-cart"
            | "core/related-products"
            | "core/product-reviews"
            | "core/recently-viewed-products"
            | "core/free-shipping-progress"
            | "core/flash-sale"
    )
}

pub(super) fn safe_script_json(val: &Value) -> String {
    serde_json::to_string(val)
        .unwrap_or_else(|_| "{}".to_owned())
        .replace('<', "\\u003c")
}

pub(super) fn str_map_prop<'a>(props: &'a BTreeMap<String, Value>, key: &str) -> &'a str {
    props
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

pub(super) fn bool_map_prop(props: &BTreeMap<String, Value>, key: &str, default: bool) -> bool {
    props.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub(super) fn commerce_props<'a>(
    _state: &BuilderRenderContext,
    node: &'a BlockNode,
) -> &'a BTreeMap<String, Value> {
    &node.props
}

pub(super) fn storefront_url(
    state: &BuilderRenderContext,
    role: opendash_core::commerce::StorefrontSlugRole,
) -> String {
    state.commerce.slugs.url_for(&state.locale_prefix, role)
}

pub(super) fn prefix_url(state: &BuilderRenderContext, path: &str) -> String {
    let clean = if path.starts_with('/') { path } else { "/cart" };
    if state.locale_prefix.is_empty() {
        clean.to_owned()
    } else if clean == state.locale_prefix
        || clean.starts_with(&format!("{}/", state.locale_prefix))
    {
        clean.to_owned()
    } else {
        format!("{}{clean}", state.locale_prefix)
    }
}

pub(super) fn aspect_ratio_class(aspect: &str) -> &'static str {
    match aspect {
        "3_4" | "portrait" => "aspect-[3/4]",
        "4_3" | "landscape" => "aspect-[4/3]",
        "4_5" => "aspect-[4/5]",
        "16_9" => "aspect-video",
        "3_2" => "aspect-[3/2]",
        "21_9" => "aspect-[21/9]",
        "auto" => "aspect-auto",
        _ => "aspect-square",
    }
}

pub(super) fn resolve_target_product(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
) -> Option<ProductView> {
    let props = commerce_props(state, node);
    let mode = str_map_prop(&props, "source_mode");
    if mode == "specific"
        && let Some(pid) = props.get("product_id").and_then(Value::as_i64)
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

pub fn render_default_single_product_section(
    view: &EntryView,
    related_products: &[ProductSummaryView],
    reviews: Option<&PublicProductReviewsPage>,
    locale: &str,
    shop_url: &str,
) -> String {
    let mut default_budget = RenderBudget::default();
    render_default_single_product_section_with_budget(
        view,
        related_products,
        reviews,
        locale,
        shop_url,
        &mut default_budget,
    )
}

pub fn render_default_single_product_section_with_budget(
    view: &EntryView,
    related_products: &[ProductSummaryView],
    reviews: Option<&PublicProductReviewsPage>,
    locale: &str,
    shop_url: &str,
    budget: &mut RenderBudget,
) -> String {
    let Some(ref pval) = view.product else {
        return String::new();
    };
    let Ok(pv) = serde_json::from_value::<ProductView>(pval.clone()) else {
        return String::new();
    };
    let vi = opendash_core::commerce::is_vi_locale(locale);
    let shop_href = if shop_url.starts_with('/') {
        shop_url.to_owned()
    } else {
        let prefix = view
            .url
            .as_deref()
            .and_then(|u| {
                let clean = locale.trim();
                if !clean.is_empty() && u.starts_with(&format!("/{clean}/")) {
                    Some(format!("/{clean}"))
                } else {
                    None
                }
            })
            .unwrap_or_default();
        format!("{prefix}/shop")
    };
    let gal = gallery::render_product_gallery_with_opts(
        &pv,
        true,
        true,
        "1_1",
        "rounded-lg",
        &[],
        false,
        vi,
        Some(None),
    );
    let buy = buy_box::render_product_buy_box_with_opts(
        &pv,
        buy_box::BuyBoxOptions {
            button_label: if vi {
                "Thêm vào giỏ"
            } else {
                "Add to cart"
            },
            show_sku: true,
            show_stock: true,
            show_buy_now: true,
            buy_now_label: if vi { "Mua ngay" } else { "Buy now" },
            sticky_mobile: true,
            show_wishlist: false,
            show_compare: false,
            show_sold_count: false,
            extra_cls: &[],
            has_bg: false,
            pad_fb: false,
            vi,
        },
        false,
        Some(budget),
    );
    let (shop_lbl, cart_lbl, related_lbl, rev_lbl) = if vi {
        (
            "Cửa hàng",
            "Giỏ hàng",
            "Sản phẩm liên quan",
            "Đánh giá sản phẩm",
        )
    } else {
        ("Shop", "Cart", "Related products", "Customer reviews")
    };
    let cat_crumb = pv
        .categories
        .first()
        .map(|cat| {
            let href = cat.url.as_deref().unwrap_or("#");
            format!(
                "<span aria-hidden=\"true\">/</span><a href=\"{}\" class=\"hover:underline\">{}</a>",
                super::escape_html(href),
                super::escape_html(&cat.name)
            )
        })
        .unwrap_or_default();
    let nav = format!(
        "<nav class=\"flex flex-wrap items-center justify-between gap-2 border-b border-od-border pb-3 mb-6 text-sm text-od-muted\">\
            <div class=\"flex flex-wrap items-center gap-2 min-w-0\">\
                <a href=\"{}\" class=\"hover:underline\">{shop_lbl}</a>\
                {cat_crumb}\
                <span aria-hidden=\"true\">/</span>\
                <span class=\"font-medium text-od-text truncate\">{}</span>\
            </div>\
            <button type=\"button\" class=\"inline-flex items-center gap-1.5 rounded-full border border-od-border px-3 py-1 text-xs font-medium text-od-text hover:bg-od-surface-alt\" data-od-cart-trigger=\"drawer\">{cart_lbl}</button>\
        </nav>",
        super::escape_html(&shop_href),
        super::escape_html(&view.title)
    );
    let mut out = format!(
        "{nav}<section class=\"grid grid-cols-1 md:grid-cols-2 gap-8 mb-10 items-start\">{gal}{buy}</section>"
    );
    if let Some(rp) = reviews {
        out.push_str(
            &super::blocks_commerce_reviews::render_product_reviews_block_html(
                pv.entry_id,
                rp,
                rev_lbl,
                10,
                true,
                vi,
            ),
        );
    }
    if !related_products.is_empty()
        && let Ok(rel_html) = product_list::render_product_collection(
            related_products,
            product_list::CollectionRenderOpts {
                heading: related_lbl,
                cols_d: 4,
                cols_t: 2,
                cols_m: 1,
                gap_px: [24; 3],
                ..Default::default()
            },
            product_card::ProductCardOptions {
                aspect_ratio: "1_1",
                card_surface: "bordered",
                show_quick_add: true,
                show_badges: true,
                show_rating: true,
                show_category: false,
                show_wishlist: false,
                show_compare: false,
                show_quick_view: false,
                show_sold_count: false,
                vi,
                slide_item: false,
            },
            &mut RenderBudget::default(),
        )
    {
        out.push_str(&rel_html);
    }
    out
}

pub(super) fn render_commerce_block(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    budget: &mut RenderBudget,
    scope: &str,
) -> ApiResult<Option<String>> {
    let vi = opendash_core::commerce::is_vi_locale(&state.locale);
    match node.block_id.as_str() {
        "core/product-filters" | "core/product-sort" | "core/product-active-filters" => {
            Ok(Some(facets::render(state, node, is_preview, vi)))
        }
        "core/product-card" => Ok(Some(
            match resolve_target_product(state, node, context).filter(|p| p.locale == state.locale)
            {
                Some(p) => {
                    product_context::render(state, scope, node, &p, vi, is_preview, false, budget)?
                }
                None if is_preview => "Product context required".into(),
                None => String::new(),
            },
        )),
        "core/product-list" => Ok(Some(product_list::render_product_list_node(
            scope, state, node, context, is_preview, budget, vi,
        )?)),
        "core/related-products" => Ok(Some(product_list::render_related_products_node(
            scope, state, node, is_preview, budget, vi,
        )?)),
        "core/product-gallery" => Ok(Some(gallery::render_product_gallery_node(
            state, node, context, is_preview, vi,
        ))),
        "core/product-buy-box" => Ok(Some(buy_box::render_product_buy_box_node(
            state, node, context, is_preview, budget, vi,
        ))),
        "core/product-reviews" => {
            let entry_ctx = context
                .and_then(|c| c.template_data)
                .and_then(|td| td.entry)
                .map(|e| (e.id, e.type_key == "product" || e.product.is_some()));
            Ok(Some(render_product_reviews_node(
                state, node, entry_ctx, is_preview, vi,
            )))
        }
        "core/cart-badge" => Ok(Some(cart_widgets::render_cart_badge_node(
            state, node, context, vi,
        ))),
        "core/wishlist-badge" => Ok(Some(wishlist_widgets::render_wishlist_badge_node(
            state, node, vi,
        ))),
        "core/mini-cart" => Ok(Some(cart_widgets::render_mini_cart_node(
            scope, state, node, context, vi,
        ))),
        "core/product-categories" => Ok(Some(categories_search::render_product_categories_node(
            state, node, is_preview, vi,
        ))),
        "core/product-search" => Ok(Some(categories_search::render_product_search_node(
            state, node, vi,
        ))),
        "core/recently-viewed-products" => Ok(Some(conversion_blocks::render_recently_viewed(
            state, node, is_preview, vi,
        ))),
        "core/free-shipping-progress" => Ok(Some(conversion_blocks::render_free_shipping(
            state, node, context, is_preview, vi,
        )?)),
        "core/flash-sale" => Ok(Some(conversion_blocks::render_flash_sale(
            scope, state, node, is_preview, budget, vi,
        )?)),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_product(in_stock: bool) -> ProductView {
        let qty = if in_stock { 5 } else { 0 };
        let raw = format!(
            r#"{{"entry_id":1,"locale":"en","title":"Starter Guide","slug":"starter-guide","url":"/product/starter-guide","excerpt":"","product_kind":"simple","currency":{{"code":"USD","symbol":"$","symbol_position":"before","decimal_digits":2,"thousand_sep":",","decimal_sep":"."}},"price_min_minor":1999,"price_max_minor":1999,"price_formatted":"$19.99","compare_at_min_minor":null,"compare_at_formatted":null,"in_stock":{in_stock},"total_stock":{qty},"gallery_urls":[],"thumbnail_url":null,"options":[],"variants":[{{"id":10,"sku":"SG-1","title":"Default","option1":null,"option2":null,"option3":null,"price_minor":1999,"price_formatted":"$19.99","compare_at_minor":null,"compare_at_formatted":null,"track_inventory":true,"in_stock":{in_stock},"available_qty":{qty},"image_media_id":null,"image_url":null,"is_default":true}}],"categories":[],"tags":[]}}"#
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

        let empty_opts = product_card::ProductCardOptions {
            aspect_ratio: "1_1",
            card_surface: "bordered",
            show_quick_add: true,
            show_badges: true,
            show_rating: true,
            show_category: false,
            show_wishlist: false,
            show_compare: false,
            show_quick_view: false,
            show_sold_count: false,
            vi: false,
            slide_item: false,
        };
        let en_empty = product_list::render_product_collection(
            &[],
            product_list::CollectionRenderOpts::default(),
            empty_opts,
            &mut RenderBudget::default(),
        )
        .unwrap();
        assert!(en_empty.contains("No products found."));
        let vi_opts = product_card::ProductCardOptions {
            vi: true,
            ..empty_opts
        };
        let vi_empty = product_list::render_product_collection(
            &[],
            product_list::CollectionRenderOpts::default(),
            vi_opts,
            &mut RenderBudget::default(),
        )
        .unwrap();
        assert!(vi_empty.contains("Chưa có sản phẩm nào."));
    }
}

fn grid_style(d: i64, t: i64, m: i64, [gd, gt, gm]: [i64; 3]) -> String {
    format!(
        "--od-cols-d:{d};--od-cols-t:{t};--od-cols-m:{m};--od-grid-gap:{gd}px;--od-grid-gap-d:{gd}px;--od-grid-gap-t:{gt}px;--od-grid-gap-m:{gm}px;"
    )
}

#[test]
fn responsive_track_inheritance() {
    use serde_json::json;
    for (columns, gap, expected) in [
        (json!(5), json!(17), (5, 2, 1, [17; 3])),
        (
            json!({"desktop":5,"tablet":3,"mobile":2}),
            json!({"desktop":24,"tablet":16,"mobile":12}),
            (5, 3, 2, [24, 16, 12]),
        ),
        (
            json!({"desktop":8}),
            json!({"desktop":90,"tablet":0}),
            (6, 6, 1, [64, 0, 0]),
        ),
        (
            json!({"desktop":4,"mobile":0}),
            json!({"mobile":-4}),
            (4, 4, 1, [24, 24, 0]),
        ),
    ] {
        let props = BTreeMap::from([("columns".into(), columns), ("gap".into(), gap)]);
        assert_eq!(resolve_grid_vars(&props, 3, 24), expected);
    }
}
