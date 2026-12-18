use std::fmt::Write as _;

use opendash_core::builder::BlockNode;
use serde_json::Value;

use super::super::blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed};
use super::super::escape_html as esc;
use super::{bool_map_prop, commerce_props, str_map_prop};
use crate::storage::{
    builder::BuilderRenderContext,
    commerce::{ProductVariantView, ProductView, compute_discount_percent},
};

const CARD_HEART_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M21 8.25c0-2.485-2.099-4.5-4.688-4.5-1.935 0-3.597 1.126-4.312 2.733-.715-1.607-2.377-2.733-4.313-2.733C5.1 3.75 3 5.765 3 8.25c0 7.22 9 12 9 12s9-4.78 9-12Z\"/></svg>";
const CARD_COMPARE_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M7.5 21 3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5\"/></svg>";

fn wrap_ctrl_margin(state: &BuilderRenderContext, node: &BlockNode, inner: String) -> String {
    let props = commerce_props(state, node);
    let (_, _, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, props);
    wrap_margin_if_needed(&mar_cls, mar_fb, inner)
}

pub(super) fn render_price(
    state: &BuilderRenderContext,
    node: &BlockNode,
    p: &ProductView,
    variant: &ProductVariantView,
) -> String {
    let props = commerce_props(state, node);
    let lbl = str_map_prop(&props, "label");
    let show_cmp = bool_map_prop(&props, "show_compare_at", true);
    let show_disc = bool_map_prop(&props, "show_discount_badge", true);
    let show_fs = bool_map_prop(&props, "show_flash_sale", true);

    let mut out =
        String::from("<div class=\"od-card-price-row flex flex-wrap items-baseline gap-2\">");
    if !lbl.is_empty() {
        let _ = write!(
            out,
            "<span class=\"text-xs text-od-muted\">{}</span>",
            esc(lbl)
        );
    }
    let _ = write!(
        out,
        "<span class=\"font-bold text-base tabular-nums\" data-od-card-price>{}</span>",
        esc(&variant.price_formatted)
    );
    if show_cmp {
        let cmp_txt = variant.compare_at_formatted.as_deref().unwrap_or("");
        let hidden_attr = if cmp_txt.is_empty() { " hidden" } else { "" };
        let _ = write!(
            out,
            "<del class=\"text-xs opacity-60 tabular-nums\" data-od-card-compare{hidden_attr}>{}</del>",
            esc(cmp_txt)
        );
    }
    if show_disc {
        let pct = variant
            .discount_percent
            .or_else(|| compute_discount_percent(variant.price_minor, variant.compare_at_minor));
        if let Some(d) = pct {
            let _ = write!(
                out,
                "<span class=\"od-status-badge od-badge-sale\" data-od-card-discount>-{d}%</span>"
            );
        } else {
            out.push_str("<span class=\"od-status-badge od-badge-sale\" data-od-card-discount hidden></span>");
        }
    }
    if show_fs
        && let Some(fs) = variant
            .active_flash_sale
            .as_ref()
            .or(p.active_flash_sale.as_ref())
    {
        let _ = write!(
            out,
            "<span class=\"od-status-badge od-badge-flash\" data-od-flash-sale-badge>{}</span>\
            <time class=\"od-flash-countdown text-xs text-od-muted tabular-nums\" datetime=\"{}\" data-od-countdown-end=\"{}\"></time>",
            esc(&fs.campaign_name),
            esc(&fs.ends_at),
            esc(&fs.ends_at),
        );
    }
    out.push_str("</div>");
    wrap_ctrl_margin(state, node, out)
}

pub(super) fn render_stock(
    state: &BuilderRenderContext,
    node: &BlockNode,
    variant: &ProductVariantView,
    stock: [&str; 2],
) -> String {
    let props = commerce_props(state, node);
    let mut out = format!(
        "<div class=\"od-card-stock-row flex flex-wrap items-center gap-2 text-xs\">\
        <span class=\"od-status-badge border border-od-border bg-od-surface-alt text-od-text\" aria-live=\"polite\" data-od-card-stock data-off=\"{}\" data-on=\"{}\">{}</span>",
        stock[0], stock[1], stock[variant.in_stock as usize]
    );
    if bool_map_prop(&props, "show_sku", true) {
        let _ = write!(
            out,
            "<span class=\"text-od-muted tabular-nums\" data-od-card-sku>{}</span>",
            esc(variant.sku.as_deref().unwrap_or(""))
        );
    }
    out.push_str("</div>");
    wrap_ctrl_margin(state, node, out)
}

pub(super) fn render_rating(
    state: &BuilderRenderContext,
    node: &BlockNode,
    p: &ProductView,
) -> String {
    let props = commerce_props(state, node);
    let lbl = str_map_prop(&props, "label");
    let prefix = if lbl.is_empty() {
        String::new()
    } else {
        format!("<span class=\"text-od-muted\">{}</span>", esc(lbl))
    };
    let html = format!(
        "<div class=\"od-card-rating flex items-center gap-1 text-xs text-od-muted\">{prefix}<span class=\"text-amber-500\" aria-hidden=\"true\">★</span><span class=\"font-medium text-od-text\">{:.1}</span><span>({})</span></div>",
        p.rating_avg.unwrap_or_default(),
        p.review_count
    );
    wrap_ctrl_margin(state, node, html)
}

pub(super) fn render_attributes(
    state: &BuilderRenderContext,
    node: &BlockNode,
    p: &ProductView,
    preview: bool,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let max_rows = props
        .get("max_rows")
        .and_then(Value::as_i64)
        .unwrap_or(12)
        .clamp(1, 30) as usize;
    let hide_if_empty = bool_map_prop(&props, "hide_if_empty", true);
    let lbl = str_map_prop(&props, "label");

    let mut rows_html = String::new();
    if let Some(attr_rows) = state.commerce.product_attr_rows.get(&p.entry_id)
        && !attr_rows.is_empty()
    {
        for row in attr_rows.iter().take(max_rows) {
            let unit = row
                .unit
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(|u| format!(" ({})", esc(u)))
                .unwrap_or_default();
            let _ = write!(
                rows_html,
                "<div class=\"min-w-0\"><dt class=\"text-xs text-od-muted\">{}{unit}</dt><dd class=\"font-medium\">{}</dd></div>",
                esc(&row.name),
                esc(&row.values.join(", "))
            );
        }
    } else if !p.options.is_empty() {
        for opt in p.options.iter().take(max_rows) {
            let _ = write!(
                rows_html,
                "<div class=\"min-w-0\"><dt class=\"text-xs text-od-muted\">{}</dt><dd class=\"font-medium\">{}</dd></div>",
                esc(&opt.name),
                esc(&opt.values.join(", "))
            );
        }
    }

    if rows_html.is_empty() {
        if preview {
            let ph = if vi {
                "Thông số sản phẩm (trống)"
            } else {
                "Product Attributes (empty)"
            };
            return wrap_ctrl_margin(
                state,
                node,
                format!(
                    "<div class=\"od-tpl-placeholder rounded border border-dashed border-od-border px-2.5 py-1.5 text-xs text-od-muted\">{ph}</div>"
                ),
            );
        }
        return if hide_if_empty {
            String::new()
        } else {
            wrap_ctrl_margin(
                state,
                node,
                "<dl class=\"od-product-attrs text-sm\"></dl>".to_owned(),
            )
        };
    }

    let heading = if lbl.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"text-xs font-semibold text-od-muted mb-1\">{}</div>",
            esc(lbl)
        )
    };
    wrap_ctrl_margin(
        state,
        node,
        format!(
            "<div class=\"od-product-attrs-wrap\">{heading}<dl class=\"od-product-attrs grid grid-cols-2 gap-x-4 gap-y-1.5 text-sm\">{rows_html}</dl></div>"
        ),
    )
}

pub(super) fn render_variants(
    state: &BuilderRenderContext,
    node: &BlockNode,
    p: &ProductView,
    variant: &ProductVariantView,
    stock: [&str; 2],
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let custom_lbl = str_map_prop(&props, "label");
    let use_pills = str_map_prop(&props, "display_style") != "select" && !p.options.is_empty();
    let show_swatches = bool_map_prop(&props, "show_swatches", true);

    let select_cls = if use_pills {
        " class=\"sr-only\""
    } else {
        " class=\"w-full border border-od-border rounded-lg px-2.5 py-1.5 text-sm bg-od-surface\""
    };
    let mut select_html = format!("<select required name=\"variant_id\"{select_cls}>");
    for v in &p.variants {
        let name = [&v.option1, &v.option2, &v.option3]
            .into_iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join(" / ");
        let disc = v
            .discount_percent
            .or_else(|| compute_discount_percent(v.price_minor, v.compare_at_minor))
            .map(|d| format!("-{d}%"))
            .unwrap_or_default();
        let _ = write!(
            select_html,
            "<option value=\"{}\" data-opt1=\"{}\" data-opt2=\"{}\" data-opt3=\"{}\" data-sale=\"{}\" data-price=\"{}\" data-compare=\"{}\" data-discount=\"{}\" data-sku=\"{}\" data-image=\"{}\"{}{}>{} — {}{}</option>",
            v.id,
            esc(v.option1.as_deref().unwrap_or("")),
            esc(v.option2.as_deref().unwrap_or("")),
            esc(v.option3.as_deref().unwrap_or("")),
            v.compare_at_minor
                .is_some_and(|price| price > v.price_minor),
            esc(&v.price_formatted),
            esc(v.compare_at_formatted.as_deref().unwrap_or("")),
            esc(&disc),
            esc(v.sku.as_deref().unwrap_or("")),
            esc(v.image_url.as_deref().unwrap_or("")),
            if v.id == variant.id { " selected" } else { "" },
            if v.in_stock { "" } else { " disabled" },
            esc(if name.is_empty() { &v.title } else { &name }),
            esc(&v.price_formatted),
            if v.in_stock { "" } else { stock[0] }
        );
    }
    select_html.push_str("</select>");

    if !use_pills {
        let lbl = if custom_lbl.is_empty() {
            if vi { "Phân loại" } else { "Variant" }
        } else {
            custom_lbl
        };
        return wrap_ctrl_margin(
            state,
            node,
            format!(
                "<label class=\"od-card-variants flex flex-col gap-1 text-sm\"><span class=\"text-xs font-medium text-od-muted\">{}</span>{select_html}</label>",
                esc(lbl)
            ),
        );
    }

    let swatches = state.commerce.variant_swatches.get(&p.entry_id);
    let mut pills_html = String::new();
    let def_opts = [
        variant.option1.as_deref(),
        variant.option2.as_deref(),
        variant.option3.as_deref(),
    ];
    for (enum_idx, opt) in p.options.iter().enumerate() {
        let axis = usize::try_from(opt.position)
            .ok()
            .filter(|&pos| pos < 3)
            .unwrap_or_else(|| enum_idx.min(2));
        let _ = write!(
            pills_html,
            "<div class=\"od-card-opt-group space-y-1\"><div class=\"text-xs font-medium text-od-muted\">{}</div><div class=\"flex flex-wrap gap-1.5\">",
            esc(&opt.name)
        );
        for val in &opt.values {
            let active = def_opts[axis] == Some(val.as_str());
            let active_cls = if active { " od-opt-active" } else { "" };
            let dot = if show_swatches
                && let Some(hex) = swatches.and_then(|m| m.get(&val.trim().to_lowercase()))
            {
                format!(
                    "<span class=\"od-swatch-dot\" style=\"background-color:{}\" aria-hidden=\"true\"></span>",
                    esc(hex)
                )
            } else {
                String::new()
            };
            let _ = write!(
                pills_html,
                "<button type=\"button\" class=\"od-opt-pill inline-flex items-center gap-1.5 px-2.5 py-1 text-xs border border-od-border rounded{active_cls}\" data-od-card-opt-idx=\"{axis}\" data-od-card-opt-val=\"{}\" aria-pressed=\"{active}\">{dot}<span>{}</span></button>",
                esc(val),
                esc(val)
            );
        }
        pills_html.push_str("</div></div>");
    }
    let title = if custom_lbl.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"text-xs font-medium text-od-muted mb-1\">{}</div>",
            esc(custom_lbl)
        )
    };
    wrap_ctrl_margin(
        state,
        node,
        format!("<div class=\"od-card-variants space-y-2\">{title}{pills_html}{select_html}</div>"),
    )
}

pub(super) fn render_quantity(
    state: &BuilderRenderContext,
    node: &BlockNode,
    variant: &ProductVariantView,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let custom_lbl = str_map_prop(&props, "label");
    let (qty_lbl, dec_lbl, inc_lbl) = if vi {
        ("Số lượng", "Giảm số lượng", "Tăng số lượng")
    } else {
        ("Quantity", "Decrease quantity", "Increase quantity")
    };
    let aria_qty = esc(if custom_lbl.is_empty() {
        qty_lbl
    } else {
        custom_lbl
    });
    let max_qty = if variant.track_inventory {
        variant.available_qty.max(1)
    } else {
        999
    };
    let heading = if custom_lbl.is_empty() {
        String::new()
    } else {
        format!(
            "<span class=\"block text-xs font-medium text-od-muted mb-1\">{}</span>",
            esc(custom_lbl)
        )
    };
    wrap_ctrl_margin(
        state,
        node,
        format!(
            "<div class=\"od-card-qty\">{heading}<div class=\"inline-flex items-center border border-od-border rounded overflow-hidden\">\
                <button type=\"button\" class=\"od-card-qty-btn px-2.5 py-1.5 text-sm font-medium hover:bg-od-surface-alt\" data-od-qty-step=\"-1\" aria-label=\"{dec_lbl}\">-</button>\
                <input name=\"qty\" type=\"number\" min=\"1\" max=\"{max_qty}\" required value=\"1\" class=\"w-12 border-x border-od-border px-1.5 py-1.5 text-center text-sm bg-od-surface tabular-nums\" data-od-qty aria-label=\"{aria_qty}\">\
                <button type=\"button\" class=\"od-card-qty-btn px-2.5 py-1.5 text-sm font-medium hover:bg-od-surface-alt\" data-od-qty-step=\"1\" aria-label=\"{inc_lbl}\">+</button>\
            </div></div>"
        ),
    )
}

pub(super) fn render_add_to_cart(
    state: &BuilderRenderContext,
    node: &BlockNode,
    p: &ProductView,
    variant: &ProductVariantView,
    can_choose: bool,
    preview: bool,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let raw_lbl = str_map_prop(&props, "button_label");
    let label = if raw_lbl.is_empty() {
        if vi {
            "Thêm vào giỏ"
        } else {
            "Add to cart"
        }
    } else {
        raw_lbl
    };
    let sticky = if bool_map_prop(&props, "sticky_mobile", false) {
        " sticky bottom-0 md:static"
    } else {
        ""
    };
    let any_stock = p.variants.iter().any(|v| v.in_stock);
    let disabled = if preview || (!can_choose && p.variants.len() != 1) || !any_stock {
        " disabled"
    } else {
        ""
    };
    let mut actions = format!(
        "<button class=\"px-4 py-2 rounded bg-od-primary text-od-primary-text text-sm font-medium hover:opacity-90{sticky}\" type=\"submit\"{disabled}>{}</button>",
        esc(label)
    );
    if bool_map_prop(&props, "show_buy_now", false) {
        let raw_bn = str_map_prop(&props, "buy_now_label");
        let bn_lbl = if raw_bn.is_empty() {
            if vi { "Mua ngay" } else { "Buy now" }
        } else {
            raw_bn
        };
        let _ = write!(
            actions,
            "<button type=\"button\" class=\"px-3.5 py-2 rounded border border-od-primary text-od-text text-sm font-medium hover:bg-od-surface-alt\" data-od-buy-now{disabled}>{}</button>",
            esc(bn_lbl)
        );
    }
    let (wl_aria, cmp_aria, qv_lbl) = if vi {
        ("Thêm vào yêu thích", "So sánh sản phẩm", "Xem nhanh")
    } else {
        ("Add to wishlist", "Compare product", "Quick view")
    };
    if bool_map_prop(&props, "show_wishlist", false) {
        let _ = write!(
            actions,
            "<button type=\"button\" class=\"od-wishlist-btn\" data-od-wishlist-toggle data-entry-id=\"{}\" data-variant-id=\"{}\" aria-pressed=\"false\" aria-label=\"{wl_aria}\">{CARD_HEART_SVG}</button>",
            p.entry_id, variant.id
        );
    }
    if bool_map_prop(&props, "show_compare", false) {
        let _ = write!(
            actions,
            "<button type=\"button\" class=\"od-compare-btn\" data-od-compare-toggle data-entry-id=\"{}\" aria-pressed=\"false\" aria-label=\"{cmp_aria}\">{CARD_COMPARE_SVG}</button>",
            p.entry_id
        );
    }
    if bool_map_prop(&props, "show_quick_view", false) {
        let _ = write!(
            actions,
            "<button type=\"button\" class=\"od-quick-view-btn\" data-od-quick-view=\"{}\" aria-haspopup=\"dialog\">{qv_lbl}</button>",
            p.entry_id
        );
    }
    wrap_ctrl_margin(
        state,
        node,
        format!("<div class=\"od-card-cta-row flex flex-wrap items-center gap-2\">{actions}</div>"),
    )
}
