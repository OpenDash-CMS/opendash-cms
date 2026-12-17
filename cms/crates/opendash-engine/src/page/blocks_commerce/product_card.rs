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
    pub show_wishlist: bool,
    pub show_compare: bool,
    pub show_quick_view: bool,
    pub show_sold_count: bool,
    pub vi: bool,
    pub slide_item: bool,
}

const CARD_HEART_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M21 8.25c0-2.485-2.099-4.5-4.688-4.5-1.935 0-3.597 1.126-4.312 2.733-.715-1.607-2.377-2.733-4.313-2.733C5.1 3.75 3 5.765 3 8.25c0 7.22 9 12 9 12s9-4.78 9-12Z\"/></svg>";
const CARD_COMPARE_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M7.5 21 3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5\"/></svg>";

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
        } else {
            if let Some(ref fs) = item.active_flash_sale {
                let _ = write!(
                    badges_html,
                    "<span class=\"od-status-badge od-badge-flash\" data-od-flash-sale-badge>{}</span>",
                    escape_html(&fs.campaign_name)
                );
            }
            if let Some(pct) = item.discount_percent {
                let _ = write!(
                    badges_html,
                    "<span class=\"od-status-badge od-badge-sale\">-{pct}%</span>"
                );
            }
        }
    }
    let badge_layer = if badges_html.is_empty() {
        String::new()
    } else {
        format!("<div class=\"od-card-badges\">{badges_html}</div>")
    };

    let (wl_aria, cmp_aria, qv_lbl) = if opts.vi {
        ("Thêm vào yêu thích", "So sánh sản phẩm", "Xem nhanh")
    } else {
        ("Add to wishlist", "Compare product", "Quick view")
    };
    let mut top_actions = String::new();
    if opts.show_wishlist {
        let vid_attr = if item.product_kind == ProductKind::Simple
            && let Some(vid) = item.default_variant_id
        {
            format!(" data-variant-id=\"{vid}\"")
        } else {
            String::new()
        };
        let _ = write!(
            top_actions,
            "<button type=\"button\" class=\"od-wishlist-btn\" data-od-wishlist-toggle data-entry-id=\"{}\"{vid_attr} aria-pressed=\"false\" aria-label=\"{wl_aria}\">{CARD_HEART_SVG}</button>",
            item.entry_id
        );
    }
    if opts.show_compare {
        let _ = write!(
            top_actions,
            "<button type=\"button\" class=\"od-compare-btn\" data-od-compare-toggle data-entry-id=\"{}\" aria-pressed=\"false\" aria-label=\"{cmp_aria}\">{CARD_COMPARE_SVG}</button>",
            item.entry_id
        );
    }
    if opts.show_quick_view {
        let _ = write!(
            top_actions,
            "<button type=\"button\" class=\"od-quick-view-btn\" data-od-quick-view=\"{}\" aria-haspopup=\"dialog\">{qv_lbl}</button>",
            item.entry_id
        );
    }
    let actions_layer = if top_actions.is_empty() {
        String::new()
    } else {
        format!("<div class=\"od-card-actions\">{top_actions}</div>")
    };

    let countdown_html = if item.in_stock
        && let Some(ref fs) = item.active_flash_sale
    {
        let reg_fmt = item
            .regular_price_min_formatted
            .as_deref()
            .unwrap_or(&fs.regular_price_formatted);
        format!(
            "<time class=\"od-flash-countdown text-xs text-od-muted tabular-nums\" data-entry-id=\"{}\" datetime=\"{}\" data-od-countdown-end=\"{}\" data-regular-price=\"{}\"></time>",
            item.entry_id,
            escape_html(&fs.ends_at),
            escape_html(&fs.ends_at),
            escape_html(reg_fmt),
        )
    } else {
        String::new()
    };

    let sold_html = if opts.show_sold_count && item.sales_count > 0 {
        let sold_text = if opts.vi {
            format!("Đã bán {}", item.sales_count)
        } else {
            format!("Sold {}", item.sales_count)
        };
        format!(
            "<span class=\"od-sold-count text-xs text-od-muted tabular-nums\" data-od-sold-count=\"{}\">{sold_text}</span>",
            item.sales_count
        )
    } else {
        String::new()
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
                <a href=\"{}\" class=\"block w-full h-full\">{img}</a>{badge_layer}{actions_layer}\
            </div>\
            <div class=\"p-4 space-y-2 flex-1 flex flex-col justify-between\">\
                <div class=\"space-y-1\">\
                    {cat_html}\
                    <h3 class=\"font-semibold text-base leading-snug\"><a href=\"{}\" class=\"hover:underline\">{}</a></h3>\
                    {rating_html}{sold_html}{countdown_html}\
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
