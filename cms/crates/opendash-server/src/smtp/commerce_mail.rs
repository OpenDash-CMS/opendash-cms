use opendash_core::commerce::format_money;
use serde::Deserialize;

use crate::{smtp::CommerceOrderEmailJob, storage::commerce::OrderDetail};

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
) -> CommerceOrderEmailJob {
    let ord = &detail.order;
    let mut item_lines = Vec::with_capacity(detail.items.len());
    for it in &detail.items {
        item_lines.push(format!(
            "- {} ({}) x{} = {}",
            it.product_title_snapshot,
            it.variant_title_snapshot.as_deref().unwrap_or("Mặc định"),
            it.qty,
            format_money(it.line_total_minor, &detail.currency),
        ));
    }

    let (subject, text_body) = match kind {
        ResendOrderEmailKind::Confirmation => (
            format!("Xác nhận đơn hàng {}", ord.order_number),
            format!(
                "Xin chào {},\n\nThông tin đơn hàng {} ({}):\n{}\n\nTổng cộng: {}\nTrạng thái thanh toán: {}",
                ord.customer_name,
                ord.order_number,
                ord.created_at,
                item_lines.join("\n"),
                format_money(ord.total_minor, &detail.currency),
                ord.payment_status.as_str(),
            ),
        ),
        ResendOrderEmailKind::Shipped => (
            format!("Cập nhật vận chuyển đơn hàng {}", ord.order_number),
            format!(
                "Đơn hàng {} của {} hiện ở trạng thái '{}'.\nMã vận đơn: {}\nLiên kết theo dõi: {}",
                ord.order_number,
                ord.customer_name,
                ord.fulfillment_status.as_str(),
                ord.tracking_number.as_deref().unwrap_or("(Chưa cập nhật)"),
                ord.tracking_url.as_deref().unwrap_or("-"),
            ),
        ),
        ResendOrderEmailKind::DigitalDelivery => {
            let mut body = format!(
                "Xin chào {},\n\nLiên kết tải sản phẩm số mới cho đơn hàng {}:",
                ord.customer_name, ord.order_number
            );
            for (gid, title, tok) in digital_links {
                body.push_str(&format!(
                    "\n- {title}: /downloads/claim?grant={gid}&token={tok}"
                ));
            }
            (
                format!("Liên kết tải sản phẩm số — Đơn hàng {}", ord.order_number),
                body,
            )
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
