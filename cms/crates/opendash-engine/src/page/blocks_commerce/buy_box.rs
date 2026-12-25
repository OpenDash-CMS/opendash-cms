use opendash_core::builder::BlockNode;
use serde_json::json;

use super::super::blocks_layout_surface::{
    block_spacing_wrappers, box_surface_classes, wrap_margin_if_needed,
};
use super::super::{BuilderTemplateContext, escape_html};
use super::{
    bool_map_prop, commerce_props, resolve_target_product, safe_script_json, str_map_prop,
};
use crate::storage::{builder::BuilderRenderContext, commerce::ProductView};
use crate::template_sec::RenderBudget;

pub(super) struct BuyBoxOptions<'a> {
    pub button_label: &'a str,
    pub show_sku: bool,
    pub show_stock: bool,
    pub show_buy_now: bool,
    pub buy_now_label: &'a str,
    pub sticky_mobile: bool,
    pub show_wishlist: bool,
    pub show_compare: bool,
    pub show_sold_count: bool,
    pub extra_cls: &'a [String],
    pub has_bg: bool,
    pub pad_fb: bool,
    pub vi: bool,
}

const BUY_HEART_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M21 8.25c0-2.485-2.099-4.5-4.688-4.5-1.935 0-3.597 1.126-4.312 2.733-.715-1.607-2.377-2.733-4.313-2.733C5.1 3.75 3 5.765 3 8.25c0 7.22 9 12 9 12s9-4.78 9-12Z\"/></svg>";
const BUY_COMPARE_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M7.5 21 3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5\"/></svg>";

pub fn render_product_buy_box_html(
    product: &ProductView,
    button_label: &str,
    show_sku: bool,
    show_stock: bool,
    vi: bool,
) -> String {
    render_product_buy_box_with_opts(
        product,
        BuyBoxOptions {
            button_label,
            show_sku,
            show_stock,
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
        None,
    )
}

pub(super) fn render_product_buy_box_with_opts(
    product: &ProductView,
    opts: BuyBoxOptions<'_>,
    is_preview: bool,
    mut budget: Option<&mut RenderBudget>,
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

    let pct_val = def_var
        .and_then(|v| v.discount_percent)
        .or(product.discount_percent);
    let discount_badge = match pct_val {
        Some(pct) => {
            format!("<span class=\"od-status-badge od-badge-sale\" data-od-discount>-{pct}%</span>")
        }
        None => "<span class=\"od-status-badge od-badge-sale\" data-od-discount hidden></span>"
            .to_owned(),
    };

    let rating_html = if product.review_count > 0
        && let Some(avg) = product.rating_avg
    {
        let rev_word = if opts.vi {
            "đánh giá"
        } else if product.review_count == 1 {
            "review"
        } else {
            "reviews"
        };
        format!(
            "<a href=\"#od-reviews-section\" class=\"inline-flex items-center gap-1.5 text-sm text-od-muted hover:underline no-underline\">\
                <span class=\"text-amber-500\" aria-hidden=\"true\">★</span>\
                <span class=\"font-medium text-od-text\">{avg:.1}</span>\
                <span>({} {rev_word})</span>\
            </a>",
            product.review_count
        )
    } else {
        String::new()
    };

    let sku_html = if opts.show_sku {
        let sku = def_var.and_then(|v| v.sku.as_deref()).unwrap_or("-");
        format!(
            "<div class=\"text-xs opacity-75\">SKU: <span data-od-sku>{}</span></div>",
            escape_html(sku)
        )
    } else {
        String::new()
    };

    let (in_lbl, out_lbl, added_lbl, dec_lbl, inc_lbl, proc_lbl, unavail_lbl) = if opts.vi {
        (
            "Còn hàng",
            "Hết hàng",
            "Đã thêm vào giỏ",
            "Giảm số lượng",
            "Tăng số lượng",
            "Đang chuyển...",
            "Phân loại này tạm hết hàng",
        )
    } else {
        (
            "In stock",
            "Out of stock",
            "Added to cart",
            "Decrease quantity",
            "Increase quantity",
            "Redirecting...",
            "This combination is unavailable",
        )
    };
    let stock_html = if opts.show_stock {
        let in_st = def_var.map_or(product.in_stock, |v| v.in_stock);
        let text = if in_st { in_lbl } else { out_lbl };
        format!(
            "<div class=\"text-sm font-medium\" data-od-stock data-in-stock=\"{in_lbl}\" data-out-of-stock=\"{out_lbl}\" data-unavailable=\"{unavail_lbl}\">{text}</div>"
        )
    } else {
        String::new()
    };

    let mut opts_html = String::new();
    for opt in &product.options {
        opts_html.push_str(&format!(
            "<div class=\"space-y-1.5\"><div class=\"text-sm font-medium\">{}</div><div class=\"flex flex-wrap gap-2\">",
            escape_html(&opt.name)
        ));
        for val in &opt.values {
            opts_html.push_str(&format!(
                "<button type=\"button\" class=\"od-opt-pill px-3 py-1.5 text-sm border border-od-border rounded\" data-od-opt-idx=\"{}\" data-od-opt-val=\"{}\">{}</button>",
                opt.position, escape_html(val), escape_html(val)
            ));
        }
        opts_html.push_str("</div></div>");
    }

    let in_st = def_var.map_or(product.in_stock, |v| v.in_stock);
    let disabled = if in_st { "" } else { " disabled" };
    let sold_html = if opts.show_sold_count && product.sales_count > 0 {
        let sold_txt = if opts.vi {
            format!("Đã bán {}", product.sales_count)
        } else {
            format!("Sold {}", product.sales_count)
        };
        format!(
            "<span class=\"od-sold-count text-xs text-od-muted tabular-nums\" data-od-sold-count=\"{}\">{sold_txt}</span>",
            product.sales_count
        )
    } else {
        String::new()
    };

    let def_fs = def_var
        .and_then(|v| v.active_flash_sale.as_ref())
        .or(product.active_flash_sale.as_ref());
    let fs_strip_html = if let Some(fs) = def_fs {
        let ends = escape_html(&fs.ends_at);
        let reg = escape_html(&fs.regular_price_formatted);
        format!(
            "<div class=\"od-flash-sale-strip\" data-od-flash-sale-strip>\
                <span class=\"od-status-badge od-badge-flash\" data-od-flash-sale-name>{}</span>\
                <time class=\"od-flash-countdown text-xs font-medium tabular-nums\" datetime=\"{ends}\" data-od-countdown-end=\"{ends}\" data-regular-price=\"{reg}\"></time>\
                <span class=\"text-xs text-od-muted tabular-nums\" data-od-flash-sale-quota>{}/{}</span>\
            </div>",
            escape_html(&fs.campaign_name),
            fs.quota_remaining,
            fs.quota_total,
        )
    } else {
        "<div class=\"od-flash-sale-strip\" data-od-flash-sale-strip hidden><span class=\"od-status-badge od-badge-flash\" data-od-flash-sale-name></span><time class=\"od-flash-countdown text-xs font-medium tabular-nums\" data-od-countdown-end=\"\"></time><span class=\"text-xs text-od-muted tabular-nums\" data-od-flash-sale-quota></span></div>".to_owned()
    };

    let (wl_aria, cmp_aria) = if opts.vi {
        ("Thêm vào yêu thích", "So sánh sản phẩm")
    } else {
        ("Add to wishlist", "Compare product")
    };
    let wishlist_btn = if opts.show_wishlist {
        let def_vid_attr = def_var
            .map(|v| format!(" data-variant-id=\"{}\"", v.id))
            .unwrap_or_default();
        format!(
            "<button type=\"button\" class=\"od-wishlist-btn\" data-od-wishlist-toggle data-entry-id=\"{}\"{def_vid_attr} aria-pressed=\"false\" aria-label=\"{wl_aria}\">{BUY_HEART_SVG}</button>",
            product.entry_id
        )
    } else {
        String::new()
    };
    let compare_btn = if opts.show_compare {
        format!(
            "<button type=\"button\" class=\"od-compare-btn\" data-od-compare-toggle data-entry-id=\"{}\" aria-pressed=\"false\" aria-label=\"{cmp_aria}\">{BUY_COMPARE_SVG}</button>",
            product.entry_id
        )
    } else {
        String::new()
    };

    let buy_now_btn = if opts.show_buy_now {
        format!(
            "<button type=\"button\" class=\"px-5 py-2.5 rounded border border-od-primary text-od-text font-medium hover:bg-od-surface-alt\" data-od-buy-now data-processing-label=\"{proc_lbl}\"{disabled}>{}</button>",
            escape_html(opts.buy_now_label)
        )
    } else {
        String::new()
    };

    let sticky_bar = if opts.sticky_mobile {
        let sticky_buy_now = if opts.show_buy_now {
            format!(
                "<button type=\"button\" class=\"px-3 py-2 rounded border border-od-border text-sm font-medium\" data-od-sticky-buy-now{disabled}>{}</button>",
                escape_html(opts.buy_now_label)
            )
        } else {
            String::new()
        };
        format!(
            "<div class=\"od-sticky-buy-bar\" data-od-sticky-buy-bar data-entry-id=\"{}\">\
                <span class=\"font-bold text-sm tabular-nums truncate\" data-od-sticky-price>{}</span>\
                <div class=\"flex items-center gap-2 shrink-0\">\
                    <button type=\"button\" class=\"px-4 py-2 rounded bg-od-primary text-od-primary-text text-sm font-medium\" data-od-sticky-add{disabled}>{}</button>\
                    {sticky_buy_now}\
                </div>\
            </div>",
            product.entry_id,
            escape_html(price_str),
            escape_html(opts.button_label),
        )
    } else {
        String::new()
    };

    let payload_json =
        safe_script_json(&json!({ "currency": &product.currency, "variants": &product.variants }));
    let mut wrap_cls = vec!["od-buy-box".to_owned(), "space-y-4".to_owned()];
    wrap_cls.extend(opts.extra_cls.iter().cloned());
    let pad_attr = if opts.pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let bg_attr = if opts.has_bg {
        " style=\"background-color:var(--od-box-bg);\""
    } else {
        ""
    };
    let (slot_before, slot_after_price, slot_after_cart, slot_after_summary) = if !is_preview
        && let Some(ref mut b) = budget
        && b.enable_convention_slots
    {
        (
            b.hook_nonces
                .register_slot_once("product_before_summary", serde_json::Value::Null)
                .unwrap_or_default(),
            b.hook_nonces
                .register_slot_once("product_after_price", serde_json::Value::Null)
                .unwrap_or_default(),
            b.hook_nonces
                .register_slot_once("product_after_add_to_cart", serde_json::Value::Null)
                .unwrap_or_default(),
            b.hook_nonces
                .register_slot_once("product_after_summary", serde_json::Value::Null)
                .unwrap_or_default(),
        )
    } else {
        (String::new(), String::new(), String::new(), String::new())
    };
    format!(
        "{slot_before}<div class=\"{}\" data-od-buy-box data-entry-id=\"{}\"{pad_attr}{bg_attr}>\
            {rating_html}{sold_html}{fs_strip_html}\
            <div class=\"flex flex-wrap items-baseline gap-3\"><span class=\"text-2xl font-bold tabular-nums\" data-od-price>{}</span>{cmp_html}{discount_badge}</div>\
            {slot_after_price}{sku_html}{stock_html}{opts_html}\
            <div class=\"flex flex-wrap items-center gap-3 pt-2\">\
                <div class=\"inline-flex items-center border border-od-border rounded overflow-hidden\">\
                    <button type=\"button\" class=\"px-3 py-2 text-sm font-medium hover:bg-od-surface-alt\" data-od-qty-step=\"-1\" aria-label=\"{dec_lbl}\">-</button>\
                    <input type=\"number\" class=\"w-14 border-x border-od-border px-2 py-2 text-center tabular-nums\" data-od-qty min=\"1\" max=\"999\" value=\"1\">\
                    <button type=\"button\" class=\"px-3 py-2 text-sm font-medium hover:bg-od-surface-alt\" data-od-qty-step=\"1\" aria-label=\"{inc_lbl}\">+</button>\
                </div>\
                <button type=\"button\" class=\"px-5 py-2.5 rounded bg-od-primary text-od-primary-text font-medium hover:opacity-90\" data-od-add-to-cart data-added-text=\"{added_lbl}\"{disabled}>{}</button>\
                {buy_now_btn}{wishlist_btn}{compare_btn}\
            </div>\
            {slot_after_cart}<p class=\"text-sm\" data-od-buy-msg role=\"status\"></p>\
            <script type=\"application/json\" class=\"od-product-variants-json\">{payload_json}</script>\
            {sticky_bar}\
        </div>{slot_after_summary}",
        wrap_cls.join(" "),
        product.entry_id,
        escape_html(price_str),
        escape_html(opts.button_label),
    )
}

pub(super) fn render_product_buy_box_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    budget: &mut RenderBudget,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let raw_btn = str_map_prop(&props, "button_label");
    let button_label = if raw_btn.is_empty() {
        if vi {
            "Thêm vào giỏ"
        } else {
            "Add to cart"
        }
    } else {
        raw_btn
    };
    let raw_buy_now = str_map_prop(&props, "buy_now_label");
    let buy_now_label = if raw_buy_now.is_empty() {
        if vi { "Mua ngay" } else { "Buy now" }
    } else {
        raw_buy_now
    };
    let (mut extra_cls, has_bg) = box_surface_classes(&props, "none", "lg", false);
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    extra_cls.extend(pad_cls);
    match resolve_target_product(state, node, context) {
        Some(pv) => wrap_margin_if_needed(
            &mar_cls,
            mar_fb,
            render_product_buy_box_with_opts(
                &pv,
                BuyBoxOptions {
                    button_label,
                    show_sku: bool_map_prop(&props, "show_sku", true),
                    show_stock: bool_map_prop(&props, "show_stock", true),
                    show_buy_now: bool_map_prop(&props, "show_buy_now", true),
                    buy_now_label,
                    sticky_mobile: bool_map_prop(&props, "sticky_mobile", true),
                    show_wishlist: bool_map_prop(&props, "show_wishlist", false),
                    show_compare: bool_map_prop(&props, "show_compare", false),
                    show_sold_count: bool_map_prop(&props, "show_sold_count", false),
                    extra_cls: &extra_cls,
                    has_bg,
                    pad_fb,
                    vi,
                },
                is_preview,
                Some(budget),
            ),
        ),
        None if is_preview => format!(
            "<div class=\"od-buy-box border border-dashed p-6 opacity-70\">{}</div>",
            if vi {
                "Xem trước hộp mua hàng"
            } else {
                "Product Buy Box Preview"
            }
        ),
        None => String::new(),
    }
}
