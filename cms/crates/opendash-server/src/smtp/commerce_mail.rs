use opendash_core::commerce::format_money;
use serde::Deserialize;

use crate::{
    routes::commerce::storefront_labels::{
        fulfillment_status_label, is_vi_locale, payment_status_label,
    },
    smtp::CommerceOrderEmailJob,
    storage::commerce::OrderDetail,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResendOrderEmailKind {
    Confirmation,
    Shipped,
    DigitalDelivery,
}

pub fn build_commerce_resend_email(
    detail: &OrderDetail,
    to_email: &str,
    kind: ResendOrderEmailKind,
    digital_links: &[(i64, String, String)],
    public_origin: &str,
) -> CommerceOrderEmailJob {
    let ord = &detail.order;
    let vi = ord.locale.trim().is_empty() || is_vi_locale(&ord.locale);
    let mut item_lines = Vec::with_capacity(detail.items.len());
    for it in &detail.items {
        let var_suffix = match it.variant_title_snapshot.as_deref() {
            Some(v) if !v.trim().is_empty() && v != "Default" => format!(" ({})", v.trim()),
            _ => String::new(),
        };
        item_lines.push(format!(
            "- {}{} × {} = {}",
            it.product_title_snapshot,
            var_suffix,
            it.qty,
            format_money(it.line_total_minor, &detail.currency),
        ));
    }

    let pay_label = payment_status_label(ord.payment_status.as_str(), vi);
    let ful_label = fulfillment_status_label(ord.fulfillment_status.as_str(), vi);
    let origin_base = public_origin.trim_end_matches('/');

    let (subject, text_body) = match kind {
        ResendOrderEmailKind::Confirmation => {
            if vi {
                (
                    format!("Xác nhận đơn hàng {}", ord.order_number),
                    format!(
                        "Xin chào {},\n\nThông tin đơn hàng {} ({}):\n{}\n\nTổng cộng: {}\nTrạng thái thanh toán: {}",
                        ord.customer_name,
                        ord.order_number,
                        ord.created_at,
                        item_lines.join("\n"),
                        format_money(ord.total_minor, &detail.currency),
                        pay_label,
                    ),
                )
            } else {
                (
                    format!("Order confirmation {}", ord.order_number),
                    format!(
                        "Hello {},\n\nOrder details for {} ({}):\n{}\n\nTotal: {}\nPayment status: {}",
                        ord.customer_name,
                        ord.order_number,
                        ord.created_at,
                        item_lines.join("\n"),
                        format_money(ord.total_minor, &detail.currency),
                        pay_label,
                    ),
                )
            }
        }
        ResendOrderEmailKind::Shipped => {
            if vi {
                (
                    format!("Cập nhật vận chuyển đơn hàng {}", ord.order_number),
                    format!(
                        "Đơn hàng {} của {} hiện ở trạng thái '{}'.\nMã vận đơn: {}\nLiên kết theo dõi: {}",
                        ord.order_number,
                        ord.customer_name,
                        ful_label,
                        ord.tracking_number.as_deref().unwrap_or("(Chưa cập nhật)"),
                        ord.tracking_url.as_deref().unwrap_or("-"),
                    ),
                )
            } else {
                (
                    format!("Shipping update for order {}", ord.order_number),
                    format!(
                        "Hi {}, order {} is currently '{}'.\nTracking number: {}\nTracking URL: {}",
                        ord.customer_name,
                        ord.order_number,
                        ful_label,
                        ord.tracking_number.as_deref().unwrap_or("(Pending)"),
                        ord.tracking_url.as_deref().unwrap_or("-"),
                    ),
                )
            }
        }
        ResendOrderEmailKind::DigitalDelivery => {
            let mut body = if vi {
                format!(
                    "Xin chào {},\n\nLiên kết tải sản phẩm số mới cho đơn hàng {}:",
                    ord.customer_name, ord.order_number
                )
            } else {
                format!(
                    "Hello {},\n\nUpdated digital download links for order {}:",
                    ord.customer_name, ord.order_number
                )
            };
            for (gid, title, tok) in digital_links {
                body.push_str(&format!(
                    "\n- {title}: {origin_base}/downloads/claim?grant={gid}&token={tok}"
                ));
            }
            let subj = if vi {
                format!("Liên kết tải sản phẩm số — Đơn hàng {}", ord.order_number)
            } else {
                format!("Digital downloads — Order {}", ord.order_number)
            };
            (subj, body)
        }
    };

    CommerceOrderEmailJob {
        order_id: ord.id,
        to_email: to_email.to_owned(),
        subject,
        text_body,
        html_body: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::commerce::{OrderDto, OrderItemDto};
    use opendash_core::commerce::{CurrencyConfig, FulfillmentStatus, PaymentStatus};
    use serde_json::json;

    fn sample_detail(locale: &str) -> OrderDetail {
        OrderDetail {
            order: OrderDto {
                id: 7,
                order_number: "OD-2026-000007".into(),
                locale: locale.into(),
                customer_id: None,
                customer_email: Some("buyer@example.com".into()),
                customer_phone: "0901234567".into(),
                customer_name: "Alice".into(),
                shipping_address: json!({}),
                billing_address: None,
                currency_code: "VND".into(),
                subtotal_minor: 100_000,
                discount_minor: 0,
                shipping_minor: 0,
                tax_minor: 0,
                total_minor: 100_000,
                coupon_code: None,
                shipping_method_label: "Digital".into(),
                payment_method: "bank_vietqr".into(),
                payment_status: PaymentStatus::Paid,
                fulfillment_status: FulfillmentStatus::Delivered,
                tracking_number: None,
                tracking_url: None,
                customer_note: None,
                internal_note: None,
                version: 1,
                created_at: "2026-12-06T00:00:00Z".into(),
                updated_at: "2026-12-06T00:00:00Z".into(),
            },
            items: vec![OrderItemDto {
                id: 1,
                entry_id: Some(1),
                variant_id: Some(1),
                product_title_snapshot: "E-Book".into(),
                variant_title_snapshot: Some("Default".into()),
                sku_snapshot: Some("EB-1".into()),
                image_media_id_snapshot: None,
                image_url: None,
                qty: 1,
                unit_price_minor: 100_000,
                line_discount_minor: 0,
                line_tax_minor: 0,
                line_total_minor: 100_000,
                requires_shipping_snapshot: false,
                restocked_qty: 0,
            }],
            events: Vec::new(),
            payments: Vec::new(),
            refunded_minor: 0,
            digital_grants: Vec::new(),
            currency: CurrencyConfig::default(),
            tax_label: "VAT".into(),
            vietqr_svg: None,
            bank_transfer: None,
        }
    }

    #[test]
    fn resend_email_includes_origin_omits_default_variant_and_localizes() {
        let en = sample_detail("en");
        let en_conf = build_commerce_resend_email(
            &en,
            "buyer@example.com",
            ResendOrderEmailKind::Confirmation,
            &[],
            "https://shop.example.com",
        );
        assert!(en_conf.subject.starts_with("Order confirmation"));
        assert!(!en_conf.text_body.contains("(Default)"));
        assert!(en_conf.text_body.contains("Paid"));

        let vi = sample_detail("vi");
        let vi_dl = build_commerce_resend_email(
            &vi,
            "buyer@example.com",
            ResendOrderEmailKind::DigitalDelivery,
            &[(9, "E-Book".into(), "tok9".into())],
            "https://shop.example.com/",
        );
        assert!(
            vi_dl
                .text_body
                .contains("https://shop.example.com/downloads/claim?grant=9&token=tok9")
        );
    }
}
