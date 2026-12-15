use opendash_core::{builder::BlockNode, commerce::format_money};
use serde_json::Value;

use super::super::blocks_layout_surface::{
    block_spacing_wrappers, box_surface_classes, wrap_margin_if_needed,
};
use super::super::{BuilderTemplateContext, escape_html};
use super::{bool_map_prop, commerce_props, prefix_url, str_map_prop};
use crate::storage::builder::BuilderRenderContext;

const BAG_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4 shrink-0\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M15.75 10.5V6a3.75 3.75 0 1 0-7.5 0v4.5m11.356-1.993 1.263 12c.07.665-.45 1.243-1.119 1.243H4.25a1.125 1.125 0 0 1-1.12-1.243l1.264-12A1.125 1.125 0 0 1 5.513 7.5h12.974c.576 0 1.059.435 1.119 1.007Z\"/></svg>";

pub(super) fn render_cart_badge_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let raw_label = str_map_prop(&props, "label");
    let label = if raw_label.is_empty() {
        if vi { "Giỏ hàng" } else { "Cart" }
    } else {
        raw_label
    };
    let raw_href = str_map_prop(&props, "href");
    let href = if raw_href.is_empty() || raw_href == "/cart" {
        super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Cart)
    } else if raw_href.starts_with('/') {
        prefix_url(state, raw_href)
    } else {
        super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Cart)
    };
    let show_icon = bool_map_prop(&props, "show_icon", true);
    let open_drawer = bool_map_prop(&props, "open_drawer", true);
    let show_subtotal = bool_map_prop(&props, "show_subtotal", false);
    let (_, _, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);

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

    let icon_html = if show_icon { BAG_SVG } else { "" };
    let subtotal_html = if show_subtotal {
        format!(
            "<span class=\"text-xs text-od-muted tabular-nums hidden sm:inline\" data-od-cart-badge-subtotal>{}</span>",
            escape_html(&total_fmt)
        )
    } else {
        String::new()
    };
    let inner = format!(
        "{icon_html}<span>{}</span>{subtotal_html}<span class=\"inline-flex items-center justify-center rounded-full px-2 py-0.5 text-xs font-semibold bg-od-primary text-od-primary-text tabular-nums\" data-od-cart-badge-count>{count}</span>",
        escape_html(label)
    );

    let badge_html = if open_drawer {
        format!(
            "<button type=\"button\" class=\"od-cart-badge inline-flex items-center gap-2 border border-od-border rounded-full px-3 py-1.5 text-sm font-medium hover:bg-od-surface-alt whitespace-nowrap\" data-od-cart-badge data-od-cart-trigger=\"drawer\" data-href=\"{}\">{inner}</button>",
            escape_html(&href),
        )
    } else {
        format!(
            "<a class=\"od-cart-badge inline-flex items-center gap-2 no-underline border border-od-border rounded-full px-3 py-1.5 text-sm font-medium hover:bg-od-surface-alt whitespace-nowrap\" href=\"{}\" data-od-cart-badge>{inner}</a>",
            escape_html(&href),
        )
    };
    wrap_margin_if_needed(&mar_cls, mar_fb, badge_html)
}

pub(super) fn render_mini_cart_node(
    scope: &str,
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let raw_heading = str_map_prop(&props, "heading");
    let heading = if raw_heading.is_empty() {
        if vi {
            "Giỏ hàng của bạn"
        } else {
            "Your Cart"
        }
    } else {
        raw_heading
    };
    let raw_checkout = str_map_prop(&props, "checkout_label");
    let checkout_lbl = if raw_checkout.is_empty() {
        if vi { "Thanh toán" } else { "Checkout" }
    } else {
        raw_checkout
    };
    let dropdown = str_map_prop(&props, "display_mode") != "inline";
    let (surf_cls, has_bg) = box_surface_classes(&props, "none", "lg", false);
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    let (empty_lbl, total_lbl, cart_lbl, remove_lbl, dec_lbl, inc_lbl, rem_item_lbl) = if vi {
        (
            "Giỏ hàng trống",
            "Tổng",
            "Giỏ hàng",
            "Xóa",
            "Giảm số lượng",
            "Tăng số lượng",
            "Xóa khỏi giỏ",
        )
    } else {
        (
            "Your cart is empty.",
            "Total",
            "Cart",
            "Remove",
            "Decrease quantity",
            "Increase quantity",
            "Remove from cart",
        )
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
            let vid = item.get("variant_id").and_then(Value::as_i64).unwrap_or(0);
            let pt = item
                .get("product_title")
                .and_then(Value::as_str)
                .unwrap_or("");
            let purl = item
                .get("product_url")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with('/') && !u.starts_with("//"));
            let vt = item
                .get("variant_title")
                .and_then(Value::as_str)
                .unwrap_or("");
            let qty = item.get("qty").and_then(Value::as_i64).unwrap_or(1);
            let lm = item
                .get("line_total_minor")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let escaped_title = escape_html(pt);
            let variant_suffix = if !vt.is_empty() && vt != "Default" {
                format!(" ({})", escape_html(vt))
            } else {
                String::new()
            };
            let title_html = match purl {
                Some(u) => format!(
                    "<a href=\"{}\" class=\"hover:underline\">{escaped_title}{variant_suffix}</a>",
                    escape_html(u)
                ),
                None => format!("{escaped_title}{variant_suffix}"),
            };
            let dec_aria = format!("{dec_lbl} {escaped_title}");
            let inc_aria = format!("{inc_lbl} {escaped_title}");
            let rem_aria = format!("{rem_item_lbl} {escaped_title}");
            items_html.push_str(&format!(
                "<li class=\"flex items-center justify-between gap-2 text-sm py-2\">\
                    <div class=\"min-w-0\">\
                        <div class=\"truncate font-medium\">{title_html}</div>\
                        <div class=\"inline-flex flex-wrap items-center gap-1 mt-1\">\
                            <button type=\"button\" class=\"od-cart-step-btn border border-od-border rounded text-xs\" aria-label=\"{dec_aria}\" data-od-cart-action=\"dec\" data-variant-id=\"{vid}\" data-qty=\"{qty}\">-</button>\
                            <span class=\"text-xs tabular-nums px-1\">{qty}</span>\
                            <button type=\"button\" class=\"od-cart-step-btn border border-od-border rounded text-xs\" aria-label=\"{inc_aria}\" data-od-cart-action=\"inc\" data-variant-id=\"{vid}\" data-qty=\"{qty}\">+</button>\
                            <button type=\"button\" class=\"od-cart-remove-btn text-xs text-od-muted underline ml-1\" aria-label=\"{rem_aria}\" data-od-cart-action=\"remove\" data-variant-id=\"{vid}\">{remove_lbl}</button>\
                        </div>\
                    </div>\
                    <span class=\"whitespace-nowrap tabular-nums font-medium\">{}</span>\
                </li>",
                escape_html(&format_money(lm, &cur))
            ));
        }
    }
    if items_html.is_empty() {
        items_html.push_str(&format!(
            "<li class=\"text-sm opacity-70 py-2\">{empty_lbl}</li>"
        ));
    }

    let cart_href = super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Cart);
    let checkout_href =
        super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Checkout);
    let panel_body = format!(
        "<div class=\"font-semibold\">{} (<span data-od-mini-count>{count}</span>)</div>\
        <ul class=\"divide-y divide-od-border max-h-64 overflow-y-auto\" data-od-mini-items data-empty-text=\"{empty_lbl}\">{items_html}</ul>\
        <div class=\"flex justify-between font-semibold pt-2 border-t border-od-border\"><span>{total_lbl}</span><span data-od-mini-total>{}</span></div>\
        <div class=\"flex gap-2\"><a href=\"{}\" class=\"px-3 py-1.5 border border-od-border rounded text-sm no-underline\">{cart_lbl}</a><a href=\"{}\" class=\"px-3 py-1.5 rounded bg-od-primary text-od-primary-text text-sm no-underline\">{}</a></div>",
        escape_html(heading),
        escape_html(&total_fmt),
        escape_html(&cart_href),
        escape_html(&checkout_href),
        escape_html(checkout_lbl),
    );

    let node_scope = super::super::scoped_css::loop_node_scope(scope, None, &node.id);
    let pad_attr = if pad_fb {
        format!(" data-od-spacing=\"padding\" data-od-spacing-owner=\"{node_scope}\"")
    } else {
        String::new()
    };
    let bg_attr = if has_bg {
        " style=\"background-color:var(--od-box-bg);\""
    } else {
        ""
    };
    let inline_surface = if surf_cls.is_empty() {
        "border border-od-border rounded-lg".to_owned()
    } else {
        surf_cls.join(" ")
    };
    let panel_surface = if surf_cls.is_empty() {
        "border border-od-border rounded-lg bg-od-surface shadow-lg".to_owned()
    } else {
        surf_cls.join(" ")
    };
    let pad_cls_str = if pad_cls.is_empty() && !pad_fb {
        "p-4".to_owned()
    } else {
        pad_cls.join(" ")
    };
    let html = if dropdown {
        format!(
            "<div class=\"od-mini-cart od-mini-cart-dropdown relative\" data-od-mini-cart>\
                <button type=\"button\" class=\"inline-flex items-center gap-2 px-3 py-1.5 border border-od-border rounded-full text-sm font-medium hover:bg-od-surface-alt\" data-od-mini-cart-toggle aria-expanded=\"false\">\
                    {BAG_SVG}<span>{}</span><span class=\"rounded-full px-2 py-0.5 text-xs font-semibold bg-od-primary text-od-primary-text tabular-nums\" data-od-mini-count>{count}</span>\
                </button>\
                <div class=\"od-mini-cart-panel {panel_surface} {pad_cls_str} space-y-3\" data-od-mini-cart-panel{pad_attr}{bg_attr} hidden>{panel_body}</div>\
            </div>",
            escape_html(heading),
        )
    } else {
        format!(
            "<div class=\"od-mini-cart {inline_surface} {pad_cls_str} space-y-3\" data-od-mini-cart{pad_attr}{bg_attr}>{panel_body}</div>"
        )
    };
    wrap_margin_if_needed(&mar_cls, mar_fb, html)
}
