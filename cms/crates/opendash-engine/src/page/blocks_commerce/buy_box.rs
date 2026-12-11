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

pub(super) struct BuyBoxOptions<'a> {
    pub button_label: &'a str,
    pub show_sku: bool,
    pub show_stock: bool,
    pub show_buy_now: bool,
    pub buy_now_label: &'a str,
    pub sticky_mobile: bool,
    pub extra_cls: &'a [String],
    pub has_bg: bool,
    pub pad_fb: bool,
    pub vi: bool,
}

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
            extra_cls: &[],
            has_bg: false,
            pad_fb: false,
            vi,
        },
    )
}

pub(super) fn render_product_buy_box_with_opts(
    product: &ProductView,
    opts: BuyBoxOptions<'_>,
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
    format!(
        "<div class=\"{}\" data-od-buy-box data-entry-id=\"{}\"{pad_attr}{bg_attr}>\
            {rating_html}\
            <div class=\"flex flex-wrap items-baseline gap-3\"><span class=\"text-2xl font-bold tabular-nums\" data-od-price>{}</span>{cmp_html}{discount_badge}</div>\
            {sku_html}{stock_html}{opts_html}\
            <div class=\"flex flex-wrap items-center gap-3 pt-2\">\
                <div class=\"inline-flex items-center border border-od-border rounded overflow-hidden\">\
                    <button type=\"button\" class=\"px-3 py-2 text-sm font-medium hover:bg-od-surface-alt\" data-od-qty-step=\"-1\" aria-label=\"{dec_lbl}\">-</button>\
                    <input type=\"number\" class=\"w-14 border-x border-od-border px-2 py-2 text-center tabular-nums\" data-od-qty min=\"1\" max=\"999\" value=\"1\">\
                    <button type=\"button\" class=\"px-3 py-2 text-sm font-medium hover:bg-od-surface-alt\" data-od-qty-step=\"1\" aria-label=\"{inc_lbl}\">+</button>\
                </div>\
                <button type=\"button\" class=\"px-5 py-2.5 rounded bg-od-primary text-od-primary-text font-medium hover:opacity-90\" data-od-add-to-cart data-added-text=\"{added_lbl}\"{disabled}>{}</button>\
                {buy_now_btn}\
            </div>\
            <p class=\"text-sm\" data-od-buy-msg role=\"status\"></p>\
            <script type=\"application/json\" class=\"od-product-variants-json\">{payload_json}</script>\
            {sticky_bar}\
        </div>",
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
                    extra_cls: &extra_cls,
                    has_bg,
                    pad_fb,
                    vi,
                },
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
