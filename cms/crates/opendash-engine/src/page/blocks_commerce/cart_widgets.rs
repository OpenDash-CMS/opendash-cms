use opendash_core::{builder::BlockNode, commerce::format_money};
use serde_json::Value;

use super::super::{BuilderTemplateContext, escape_html};
use super::{bool_prop, prefix_url, str_prop};
use crate::storage::builder::BuilderRenderContext;

const BAG_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4 shrink-0\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M15.75 10.5V6a3.75 3.75 0 1 0-7.5 0v4.5m11.356-1.993 1.263 12c.07.665-.45 1.243-1.119 1.243H4.25a1.125 1.125 0 0 1-1.12-1.243l1.264-12A1.125 1.125 0 0 1 5.513 7.5h12.974c.576 0 1.059.435 1.119 1.007Z\"/></svg>";

pub(super) fn render_cart_badge_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    vi: bool,
) -> String {
    let raw_label = str_prop(node, "label");
    let label = if raw_label.is_empty() {
        if vi { "Giỏ hàng" } else { "Cart" }
    } else {
        raw_label
    };
    let raw_href = str_prop(node, "href");
    let href = prefix_url(
        state,
        if raw_href.starts_with('/') {
            raw_href
        } else {
            "/cart"
        },
    );
    let show_icon = bool_prop(node, "show_icon", true);
    let open_drawer = bool_prop(node, "open_drawer", true);
    let show_subtotal = bool_prop(node, "show_subtotal", false);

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

    if open_drawer {
        format!(
            "<button type=\"button\" class=\"od-cart-badge inline-flex items-center gap-2 border border-od-border rounded-full px-3 py-1.5 text-sm font-medium hover:bg-od-surface-alt whitespace-nowrap\" data-od-cart-badge data-od-cart-trigger=\"drawer\" data-href=\"{}\">{inner}</button>",
            escape_html(&href),
        )
    } else {
        format!(
            "<a class=\"od-cart-badge inline-flex items-center gap-2 no-underline border border-od-border rounded-full px-3 py-1.5 text-sm font-medium hover:bg-od-surface-alt whitespace-nowrap\" href=\"{}\" data-od-cart-badge>{inner}</a>",
            escape_html(&href),
        )
    }
}

pub(super) fn render_mini_cart_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    vi: bool,
) -> String {
    let raw_heading = str_prop(node, "heading");
    let heading = if raw_heading.is_empty() {
        if vi {
            "Giỏ hàng của bạn"
        } else {
            "Your Cart"
        }
    } else {
        raw_heading
    };
    let raw_checkout = str_prop(node, "checkout_label");
    let checkout_lbl = if raw_checkout.is_empty() {
        if vi { "Thanh toán" } else { "Checkout" }
    } else {
        raw_checkout
    };
    let dropdown = str_prop(node, "display_mode") != "inline";
    let (empty_lbl, total_lbl, cart_lbl, remove_lbl) = if vi {
        ("Giỏ hàng trống", "Tổng", "Giỏ hàng", "Xóa")
    } else {
        ("Your cart is empty.", "Total", "Cart", "Remove")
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
                "<li class=\"flex items-center justify-between gap-2 text-sm py-2\">\
                    <div class=\"min-w-0\">\
                        <div class=\"truncate font-medium\">{}{variant_suffix}</div>\
                        <div class=\"inline-flex items-center gap-1 mt-1\">\
                            <button type=\"button\" class=\"px-1.5 py-0.5 border border-od-border rounded text-xs\" data-od-cart-action=\"dec\" data-variant-id=\"{vid}\">-</button>\
                            <span class=\"text-xs tabular-nums px-1\">{qty}</span>\
                            <button type=\"button\" class=\"px-1.5 py-0.5 border border-od-border rounded text-xs\" data-od-cart-action=\"inc\" data-variant-id=\"{vid}\">+</button>\
                            <button type=\"button\" class=\"text-xs text-od-muted underline ml-1\" data-od-cart-action=\"remove\" data-variant-id=\"{vid}\">{remove_lbl}</button>\
                        </div>\
                    </div>\
                    <span class=\"whitespace-nowrap tabular-nums font-medium\">{}</span>\
                </li>",
                escape_html(pt),
                escape_html(&format_money(lm, &cur))
            ));
        }
    }
    if items_html.is_empty() {
        items_html.push_str(&format!(
            "<li class=\"text-sm opacity-70 py-2\">{empty_lbl}</li>"
        ));
    }

    let cart_href = prefix_url(state, "/cart");
    let checkout_href = prefix_url(state, "/checkout");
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

    if dropdown {
        format!(
            "<div class=\"od-mini-cart od-mini-cart-dropdown relative\" data-od-mini-cart>\
                <button type=\"button\" class=\"inline-flex items-center gap-2 px-3 py-1.5 border border-od-border rounded-full text-sm font-medium hover:bg-od-surface-alt\" data-od-mini-cart-toggle aria-expanded=\"false\">\
                    {BAG_SVG}<span>{}</span><span class=\"rounded-full px-2 py-0.5 text-xs font-semibold bg-od-primary text-od-primary-text tabular-nums\" data-od-mini-count>{count}</span>\
                </button>\
                <div class=\"od-mini-cart-panel border border-od-border rounded-lg p-4 space-y-3 bg-od-surface shadow-lg\" data-od-mini-cart-panel hidden>{panel_body}</div>\
            </div>",
            escape_html(heading),
        )
    } else {
        format!(
            "<div class=\"od-mini-cart border border-od-border rounded-lg p-4 space-y-3\" data-od-mini-cart>{panel_body}</div>"
        )
    }
}
