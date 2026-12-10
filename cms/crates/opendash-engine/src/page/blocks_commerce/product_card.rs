use std::fmt::Write as _;

use opendash_core::commerce::ProductKind;

use super::super::escape_html;
use super::{PRODUCT_PLACEHOLDER_SVG, aspect_ratio_class};
use crate::storage::commerce::ProductSummaryView;

#[derive(Clone, Copy)]
pub(super) struct ProductCardOptions<'a> {
    pub aspect_ratio: &'a str,
    pub card_surface: &'a str,
    pub show_quick_add: bool,
    pub show_badges: bool,
    pub show_rating: bool,
    pub show_category: bool,
    pub vi: bool,
    pub slide_item: bool,
}

pub(super) fn render_product_card(
    item: &ProductSummaryView,
    opts: ProductCardOptions<'_>,
) -> String {
    let href = item.url.as_deref().unwrap_or("#");
    let aspect_cls = aspect_ratio_class(opts.aspect_ratio);
    let img = item
        .thumbnail_url
        .as_deref()
        .map(|u| {
            format!(
                "<img class=\"w-full h-full object-cover transition-transform duration-300 group-hover:scale-105\" src=\"{}\" alt=\"{}\">",
                escape_html(u),
                escape_html(&item.title)
            )
        })
        .unwrap_or_else(|| PRODUCT_PLACEHOLDER_SVG.to_owned());

    let (sold_out_lbl, quick_add_lbl, select_opts_lbl) = if opts.vi {
        ("Hết hàng", "Thêm nhanh", "Chọn phân loại")
    } else {
        ("Sold out", "Quick add", "Select options")
    };

    let mut badges_html = String::new();
    if opts.show_badges {
        if !item.in_stock {
            let _ = write!(
                badges_html,
                "<span class=\"od-status-badge od-badge-soldout\">{sold_out_lbl}</span>"
            );
        } else if let Some(pct) = item.discount_percent {
            let _ = write!(
                badges_html,
                "<span class=\"od-status-badge od-badge-sale\">-{pct}%</span>"
            );
        }
    }
    let badge_layer = if badges_html.is_empty() {
        String::new()
    } else {
        format!("<div class=\"od-card-badges\">{badges_html}</div>")
    };

    let cat_html = if opts.show_category
        && let Some(ref cat) = item.primary_category
    {
        let cat_href = cat.url.as_deref().unwrap_or("#");
        format!(
            "<a href=\"{}\" class=\"text-xs text-od-muted hover:underline no-underline\">{}</a>",
            escape_html(cat_href),
            escape_html(&cat.name)
        )
    } else {
        String::new()
    };

    let rating_html = if opts.show_rating
        && item.review_count > 0
        && let Some(avg) = item.rating_avg
    {
        format!(
            "<div class=\"text-xs text-od-muted flex items-center gap-1\"><span class=\"text-amber-500\" aria-hidden=\"true\">★</span><span class=\"font-medium text-od-text\">{avg:.1}</span><span>({})</span></div>",
            item.review_count
        )
    } else {
        String::new()
    };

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

    let action_html = if !opts.show_quick_add {
        String::new()
    } else if !item.in_stock {
        format!(
            "<button type=\"button\" class=\"w-full px-3 py-2 rounded border border-od-border text-xs font-medium opacity-50 cursor-not-allowed\" disabled>{sold_out_lbl}</button>"
        )
    } else if item.product_kind == ProductKind::Simple
        && let Some(vid) = item.default_variant_id
    {
        format!(
            "<button type=\"button\" class=\"w-full px-3 py-2 rounded bg-od-primary text-od-primary-text text-xs font-medium hover:opacity-90\" data-od-quick-add=\"{vid}\">{quick_add_lbl}</button>"
        )
    } else {
        format!(
            "<a href=\"{}\" class=\"block w-full text-center px-3 py-2 rounded border border-od-border text-xs font-medium hover:bg-od-surface-alt no-underline\">{select_opts_lbl}</a>",
            escape_html(href)
        )
    };

    let slide_cls = if opts.slide_item {
        " od-product-slide shrink-0"
    } else {
        ""
    };
    let surface_cls = match opts.card_surface {
        "flat" => "bg-od-surface",
        "elevated" => "border border-od-border bg-od-surface shadow-sm",
        _ => "border border-od-border bg-od-surface",
    };
    format!(
        "<article class=\"od-product-card group {surface_cls} rounded-lg overflow-hidden flex flex-col{slide_cls}\">\
            <div class=\"relative {aspect_cls} overflow-hidden bg-od-surface-alt\">\
                <a href=\"{}\" class=\"block w-full h-full\">{img}</a>{badge_layer}\
            </div>\
            <div class=\"p-4 space-y-2 flex-1 flex flex-col justify-between\">\
                <div class=\"space-y-1\">\
                    {cat_html}\
                    <h3 class=\"font-semibold text-base leading-snug\"><a href=\"{}\" class=\"hover:underline\">{}</a></h3>\
                    {rating_html}\
                </div>\
                <div class=\"space-y-2.5 pt-1\">\
                    <div class=\"text-sm font-semibold tabular-nums\">{}{cmp}</div>\
                    {action_html}\
                </div>\
            </div>\
        </article>",
        escape_html(href),
        escape_html(href),
        escape_html(&item.title),
        escape_html(&item.price_formatted),
    )
}
