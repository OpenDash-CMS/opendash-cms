use opendash_core::commerce::{PaymentStatus, format_money, validate_tracking_url};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::error::ApiResult;

use super::{OrderDetail, load_order_detail_in_conn};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderPrintKind {
    #[default]
    Invoice,
    PackingSlip,
}

#[derive(Debug, Deserialize)]
pub struct OrderPrintQuery {
    pub kind: Option<OrderPrintKind>,
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn format_addr(val: &serde_json::Value) -> String {
    let part = |k: &str| {
        val.get(k)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
    };
    [
        part("address_line1"),
        part("address_line2"),
        part("ward_or_district"),
        part("city_or_province"),
        part("country_code"),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

fn pay_method_label(m: &str, vi: bool) -> &str {
    match (m, vi) {
        ("cod", true) => "Thanh toán khi nhận hàng (COD)",
        ("cod", false) => "Cash on Delivery (COD)",
        ("bank_vietqr", true) => "Chuyển khoản ngân hàng (VietQR)",
        ("bank_vietqr", false) => "Bank Transfer (VietQR)",
        (other, _) => other,
    }
}

fn fmt_date_short(raw: &str) -> String {
    raw.get(..16)
        .map(|s| s.replace('T', " "))
        .unwrap_or_else(|| raw.to_owned())
}

fn build_print_document(detail: &OrderDetail, kind: OrderPrintKind, site_title: &str) -> String {
    let ord = &detail.order;
    let vi = ord.locale.trim().is_empty()
        || crate::routes::commerce::storefront_labels::is_vi_locale(&ord.locale);
    let pay_status_txt = crate::routes::commerce::storefront_labels::payment_status_label(
        ord.payment_status.as_str(),
        vi,
    );
    let ful_status_txt = crate::routes::commerce::storefront_labels::fulfillment_status_label(
        ord.fulfillment_status.as_str(),
        vi,
    );
    let is_invoice = kind == OrderPrintKind::Invoice;
    let doc_title = match (is_invoice, vi) {
        (true, true) => format!("Hóa đơn {}", ord.order_number),
        (true, false) => format!("Invoice {}", ord.order_number),
        (false, true) => format!("Phiếu giao hàng {}", ord.order_number),
        (false, false) => format!("Packing Slip {}", ord.order_number),
    };
    let mut rows_html = String::new();
    for item in &detail.items {
        let var = item
            .variant_title_snapshot
            .as_deref()
            .filter(|v| !v.trim().is_empty() && *v != "Default")
            .unwrap_or("");
        let sku = item.sku_snapshot.as_deref().unwrap_or("-");
        let price_cells = if is_invoice {
            format!(
                "<td class=\"num\">{}</td><td class=\"num\">{}</td>",
                esc(&format_money(item.unit_price_minor, &detail.currency)),
                esc(&format_money(item.line_total_minor, &detail.currency))
            )
        } else {
            String::new()
        };
        rows_html.push_str(&format!(
            "<tr><td><strong>{}</strong>{}</td><td>{}</td><td class=\"num\">{}</td>{price_cells}</tr>",
            esc(&item.product_title_snapshot),
            if var.is_empty() { String::new() } else { format!("<div class=\"muted\">{}</div>", esc(var)) },
            esc(sku),
            item.qty,
        ));
    }

    let totals_html = if is_invoice {
        let (lbl_sub, lbl_disc, lbl_ship, lbl_tot, lbl_ref, lbl_net, lbl_qr) = if vi {
            (
                "Tạm tính",
                "Giảm giá",
                "Vận chuyển",
                "Tổng cộng",
                "Đã hoàn tiền",
                "Thực thu",
                "Thanh toán VietQR",
            )
        } else {
            (
                "Subtotal",
                "Discount",
                "Shipping",
                "Total",
                "Refunded",
                "Net Paid",
                "VietQR Payment",
            )
        };
        let lbl_tax =
            crate::routes::commerce::storefront_labels::format_tax_heading(vi, &detail.tax_label);
        let refunded_row = if detail.refunded_minor > 0 {
            let net = (ord.total_minor - detail.refunded_minor).max(0);
            format!(
                "<tr><th>{lbl_ref}</th><td class=\"num\">-{}</td></tr>\
                 <tr><th>{lbl_net}</th><td class=\"num\">{}</td></tr>",
                esc(&format_money(detail.refunded_minor, &detail.currency)),
                esc(&format_money(net, &detail.currency))
            )
        } else {
            String::new()
        };
        let qr_block = if matches!(
            ord.payment_status,
            PaymentStatus::Unpaid | PaymentStatus::Pending
        ) && let Some(ref svg) = detail.vietqr_svg
        {
            format!("<div class=\"box\"><h3>{lbl_qr}</h3>{svg}</div>")
        } else {
            String::new()
        };
        format!(
            "<table class=\"totals\"><tr><th>{lbl_sub}</th><td class=\"num\">{}</td></tr><tr><th>{lbl_disc}</th><td class=\"num\">-{}</td></tr><tr><th>{lbl_ship}</th><td class=\"num\">{}</td></tr><tr><th>{}</th><td class=\"num\">{}</td></tr>{refunded_row}<tr class=\"grand\"><th>{lbl_tot}</th><td class=\"num\">{}</td></tr></table>{qr_block}",
            esc(&format_money(ord.subtotal_minor, &detail.currency)),
            esc(&format_money(ord.discount_minor, &detail.currency)),
            esc(&format_money(ord.shipping_minor, &detail.currency)),
            esc(&lbl_tax),
            esc(&format_money(ord.tax_minor, &detail.currency)),
            esc(&format_money(ord.total_minor, &detail.currency)),
        )
    } else {
        String::new()
    };

    let lbl_tracking = if vi { "Mã vận đơn" } else { "Tracking" };
    let tracking_html = match (
        ord.tracking_number.as_deref(),
        ord.tracking_url
            .as_deref()
            .and_then(|u| validate_tracking_url(u).ok()),
    ) {
        (Some(num), Some(safe_url)) => format!(
            "<p><strong>{lbl_tracking}:</strong> <a href=\"{}\" rel=\"noopener noreferrer\">{}</a></p>",
            esc(&safe_url),
            esc(num)
        ),
        (Some(num), None) => format!("<p><strong>{lbl_tracking}:</strong> {}</p>", esc(num)),
        _ => String::new(),
    };
    let price_headers = match (is_invoice, vi) {
        (true, true) => "<th class=\"num\">Đơn giá</th><th class=\"num\">Thành tiền</th>",
        (true, false) => "<th class=\"num\">Unit price</th><th class=\"num\">Line total</th>",
        (false, _) => "",
    };
    let lbl_cust_note = if vi {
        "Ghi chú khách hàng"
    } else {
        "Customer note"
    };
    let cust_note = ord
        .customer_note
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|n| format!("<p><strong>{lbl_cust_note}:</strong> {}</p>", esc(n)))
        .unwrap_or_default();
    let (lang, print_hint, h_rec, h_ord, l_pay, l_ful, th_prod, th_qty) = if vi {
        (
            "vi",
            "Nhấn <strong>Ctrl + P</strong> (Windows/Linux) hoặc <strong>Cmd + P</strong> (macOS) để in hoặc lưu file PDF.",
            "Người nhận",
            "Đơn hàng",
            "Thanh toán",
            "Giao vận",
            "Sản phẩm",
            "SL",
        )
    } else {
        (
            "en",
            "Press <strong>Ctrl + P</strong> (Windows/Linux) or <strong>Cmd + P</strong> (macOS) to print or save as PDF.",
            "Recipient",
            "Order",
            "Payment",
            "Fulfillment",
            "Product",
            "Qty",
        )
    };

    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{}</title><style>\
         body{{font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;color:#111827;margin:24px;line-height:1.45;font-size:13px}}\
         .head{{display:flex;justify-content:space-between;align-items:flex-start;border-bottom:2px solid #111827;padding-bottom:12px;margin-bottom:16px}}\
         h1{{margin:0;font-size:20px}}h2,h3{{margin:0 0 8px 0;font-size:14px}}\
         .grid{{display:grid;grid-template-columns:1fr 1fr;gap:16px;margin-bottom:16px}}\
         .box{{border:1px solid #d1d5db;border-radius:6px;padding:12px}}\
         table{{width:100%;border-collapse:collapse;margin-bottom:16px}}th,td{{border-bottom:1px solid #e5e7eb;padding:8px 6px;text-align:left}}\
         th.num,td.num{{text-align:right}}.muted{{color:#6b7280;font-size:12px}}\
         .totals{{width:320px;margin-left:auto}}.totals .grand th,.totals .grand td{{font-size:15px;font-weight:700;border-top:2px solid #111827}}\
         .no-print{{background:#f4f4f5;border:1px solid #e4e4e7;border-radius:6px;padding:10px 14px;margin-bottom:16px;font-size:12px;color:#3f3f46}}\
         @media print{{@page{{margin:14mm}}body{{margin:0}}.no-print{{display:none!important}}}}\
         </style></head><body>\
         <div class=\"no-print\">{print_hint}</div>\
         <header class=\"head\"><div><h1>{}</h1><div class=\"muted\">{}</div></div><div class=\"num\"><div><strong>{}</strong></div><div class=\"muted\">{}</div></div></header>\
         <section class=\"grid\"><div class=\"box\"><h2>{h_rec}</h2><p><strong>{}</strong> · {}</p><p>{}</p><p>{}</p></div>\
         <div class=\"box\"><h2>{h_ord}</h2><p><strong>{l_pay}:</strong> {} ({})</p><p><strong>{l_ful}:</strong> {}</p>{tracking_html}{cust_note}</div></section>\
         <table><thead><tr><th>{th_prod}</th><th>SKU</th><th class=\"num\">{th_qty}</th>{price_headers}</tr></thead><tbody>{rows_html}</tbody></table>\
         {totals_html}</body></html>",
        esc(&doc_title),
        esc(&doc_title),
        esc(site_title),
        esc(&ord.order_number),
        esc(&fmt_date_short(&ord.created_at)),
        esc(&ord.customer_name),
        esc(&ord.customer_phone),
        esc(ord.customer_email.as_deref().unwrap_or("")),
        esc(&format_addr(&ord.shipping_address)),
        esc(pay_method_label(&ord.payment_method, vi)),
        esc(pay_status_txt),
        esc(ful_status_txt),
    )
}

pub async fn render_order_print_html(
    db: &SqlitePool,
    order_id: i64,
    kind: OrderPrintKind,
) -> ApiResult<String> {
    let mut conn = db.acquire().await?;
    let detail = load_order_detail_in_conn(&mut conn, order_id).await?;
    let general = crate::storage::settings::get_general(db).await?;
    Ok(build_print_document(&detail, kind, &general.site_title))
}
