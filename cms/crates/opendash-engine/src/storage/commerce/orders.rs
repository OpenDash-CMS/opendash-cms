use opendash_core::commerce::{
    FulfillmentStatus, PaymentStatus, can_restock_on_transition, format_money,
    validate_fulfillment_transition, validate_payment_transition, validate_tracking_url,
};
use serde_json::json;
use sqlx::{Row, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    smtp::CommerceOrderEmailJob,
};

use super::{
    FulfillmentTransitionInput, OrderDetail, OrderNoteInput, OrderTransitionOutcome, PaymentAction,
    PaymentTransitionInput, issue_digital_grants_and_deliver_in_tx, load_order_detail_in_conn,
    restock_order_items_in_tx, revoke_order_download_grants_in_tx,
};

pub async fn append_order_event(
    db: &SqlitePool,
    order_id: i64,
    actor_kind: &str,
    actor_label: &str,
    event_type: &str,
    message: &str,
    meta_json: Option<&str>,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(order_id)
    .bind(actor_kind)
    .bind(actor_label)
    .bind(event_type)
    .bind(message)
    .bind(meta_json)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn transition_order_fulfillment(
    db: &SqlitePool,
    actor: &SessionContext,
    order_id: i64,
    expected_version: i64,
    input: FulfillmentTransitionInput,
) -> ApiResult<OrderTransitionOutcome> {
    let tracking_number = input
        .tracking_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if tracking_number
        .as_ref()
        .is_some_and(|t| t.chars().count() > 120)
    {
        return Err(ApiError::unprocessable("Mã vận đơn tối đa 120 ký tự."));
    }
    let tracking_url = match input
        .tracking_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(u) => Some(validate_tracking_url(u).map_err(ApiError::unprocessable)?),
        None => None,
    };

    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let row = sqlx::query("SELECT fulfillment_status, version FROM commerce_orders WHERE id = ?")
        .bind(order_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy đơn hàng."))?;
    let curr_ver: i64 = row.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản đơn hàng đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let from_raw: String = row.try_get("fulfillment_status")?;
    let from = FulfillmentStatus::from_db(&from_raw).map_err(ApiError::internal)?;
    validate_fulfillment_transition(from, input.status).map_err(ApiError::conflict)?;

    let mut restocked = false;
    if input.restock == Some(true) {
        let reason = can_restock_on_transition(from, input.status).ok_or_else(|| {
            ApiError::conflict(
                "invalid_order_transition: Không thể hoàn kho ở bước chuyển trạng thái này.",
            )
        })?;
        restocked =
            restock_order_items_in_tx(&mut tx, order_id, reason, &actor.user.username, None)
                .await?;
    }
    if matches!(
        input.status,
        FulfillmentStatus::Cancelled | FulfillmentStatus::Returned
    ) {
        revoke_order_download_grants_in_tx(&mut tx, order_id).await?;
        super::release_order_flash_sale_allocations_in_tx(&mut tx, order_id).await?;
    }

    sqlx::query(
        "UPDATE commerce_orders
            SET fulfillment_status = ?,
                tracking_number = COALESCE(?, tracking_number),
                tracking_url = COALESCE(?, tracking_url),
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(input.status.as_str())
    .bind(&tracking_number)
    .bind(&tracking_url)
    .bind(order_id)
    .execute(&mut *tx)
    .await?;

    super::sync_order_sales_count_in_tx(&mut tx, order_id).await?;

    let msg = format!(
        "Trạng thái xử lý đơn chuyển từ '{}' sang '{}'{}",
        from.as_str(),
        input.status.as_str(),
        if restocked { " (đã hoàn kho)" } else { "" }
    );
    sqlx::query(
        "INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'admin', ?, 'fulfillment_changed', ?, ?)",
    )
    .bind(order_id)
    .bind(&actor.user.username)
    .bind(&msg)
    .bind(json!({ "from": from.as_str(), "to": input.status.as_str(), "restocked": restocked }).to_string())
    .execute(&mut *tx)
    .await?;

    let detail = load_order_detail_in_conn(&mut tx, order_id).await?;
    tx.commit().await?;

    let hook_event = match input.status {
        FulfillmentStatus::Shipped | FulfillmentStatus::Delivered => {
            Some("commerce/order_fulfilled")
        }
        FulfillmentStatus::Cancelled => Some("commerce/order_cancelled"),
        _ => None,
    };
    let email_job = if input.status == FulfillmentStatus::Shipped {
        detail
            .order
            .customer_email
            .as_ref()
            .map(|email| CommerceOrderEmailJob {
                order_id: detail.order.id,
                to_email: email.clone(),
                subject: format!(
                    "Đơn hàng {} đã được giao cho đơn vị vận chuyển",
                    detail.order.order_number
                ),
                text_body: format!(
                    "Đơn hàng {} của bạn đang được giao.\nMã vận đơn: {}",
                    detail.order.order_number,
                    detail
                        .order
                        .tracking_number
                        .as_deref()
                        .unwrap_or("(Chưa cập nhật)")
                ),
                html_body: None,
            })
    } else {
        None
    };

    Ok(OrderTransitionOutcome {
        hook_payload: json!({
            "order_id": detail.order.id,
            "order_number": &detail.order.order_number,
            "payment_status": detail.order.payment_status,
            "fulfillment_status": detail.order.fulfillment_status,
            "tracking_number": &detail.order.tracking_number,
            "tracking_url": &detail.order.tracking_url,
            "restocked": restocked,
        }),
        detail,
        hook_event,
        email_job,
    })
}

pub async fn transition_order_payment(
    db: &SqlitePool,
    actor: &SessionContext,
    order_id: i64,
    expected_version: i64,
    input: PaymentTransitionInput,
    public_origin: &str,
) -> ApiResult<OrderTransitionOutcome> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let row = sqlx::query(
        "SELECT payment_status, fulfillment_status, payment_method, total_minor, version FROM commerce_orders WHERE id = ?",
    )
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy đơn hàng."))?;

    let curr_ver: i64 = row.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản đơn hàng đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let from = PaymentStatus::from_db(&row.try_get::<String, _>("payment_status")?)
        .map_err(ApiError::internal)?;
    let ful_raw: String = row.try_get("fulfillment_status")?;
    let total_minor: i64 = row.try_get("total_minor")?;
    let payment_method: String = row.try_get("payment_method")?;
    let (to, pay_row_status, rec_amount, prev_refunded) = match input.action {
        PaymentAction::MarkPaid => {
            if matches!(ful_raw.as_str(), "cancelled" | "returned") {
                return Err(ApiError::conflict(
                    "invalid_payment_transition: Chuyển trạng thái thanh toán không hợp lệ.",
                ));
            }
            let amt = input.amount_minor.unwrap_or(total_minor).max(0);
            validate_payment_transition(from, PaymentStatus::Paid).map_err(ApiError::conflict)?;
            (PaymentStatus::Paid, "succeeded", amt, 0)
        }
        PaymentAction::MarkFailed => {
            if matches!(ful_raw.as_str(), "cancelled" | "returned") {
                return Err(ApiError::conflict(
                    "invalid_payment_transition: Chuyển trạng thái thanh toán không hợp lệ.",
                ));
            }
            let amt = input.amount_minor.unwrap_or(total_minor).max(0);
            validate_payment_transition(from, PaymentStatus::Failed).map_err(ApiError::conflict)?;
            (PaymentStatus::Failed, "failed", amt, 0)
        }
        PaymentAction::MarkRefunded => {
            if !matches!(from, PaymentStatus::Paid | PaymentStatus::PartiallyRefunded) {
                validate_payment_transition(from, PaymentStatus::Refunded)
                    .map_err(ApiError::conflict)?;
            }
            let already_refunded: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(amount_minor), 0) FROM commerce_payments WHERE order_id = ? AND status = 'refunded'",
            )
            .bind(order_id)
            .fetch_one(&mut *tx)
            .await?;
            let rec_amount = input
                .amount_minor
                .unwrap_or_else(|| total_minor.saturating_sub(already_refunded).max(0));
            if rec_amount <= 0 || already_refunded.saturating_add(rec_amount) > total_minor {
                return Err(ApiError::unprocessable(
                    "refund_exceeds_total: Số tiền hoàn phải lớn hơn 0 và không vượt quá tổng còn lại của đơn hàng.",
                ));
            }
            let next_status = if already_refunded.saturating_add(rec_amount) == total_minor {
                PaymentStatus::Refunded
            } else {
                PaymentStatus::PartiallyRefunded
            };
            validate_payment_transition(from, next_status).map_err(ApiError::conflict)?;
            (next_status, "refunded", rec_amount, already_refunded)
        }
    };

    sqlx::query(
        "UPDATE commerce_orders
            SET payment_status = ?, version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(to.as_str())
    .bind(order_id)
    .execute(&mut *tx)
    .await?;

    let note_meta = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| json!({ "note": n }).to_string());
    sqlx::query(
        "INSERT INTO commerce_payments (order_id, gateway_id, external_tx_id, amount_minor, status, raw_meta_json)
         VALUES (?, ?, NULL, ?, ?, ?)",
    )
    .bind(order_id)
    .bind(&payment_method)
    .bind(rec_amount)
    .bind(pay_row_status)
    .bind(&note_meta)
    .execute(&mut *tx)
    .await?;

    let msg = format!(
        "Trạng thái thanh toán chuyển từ '{}' sang '{}'",
        from.as_str(),
        to.as_str()
    );
    sqlx::query(
        "INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'admin', ?, 'payment_changed', ?, ?)",
    )
    .bind(order_id)
    .bind(&actor.user.username)
    .bind(&msg)
    .bind(note_meta)
    .execute(&mut *tx)
    .await?;

    let restocked = if matches!(
        to,
        PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded
    ) && let Some(ref items) = input.restock_items
        && !items.is_empty()
    {
        restock_order_items_in_tx(
            &mut tx,
            order_id,
            "return_restock",
            &actor.user.username,
            Some(items),
        )
        .await?
    } else {
        false
    };

    let mut issued_grants = Vec::new();
    if to == PaymentStatus::Paid {
        let (_, grants) = issue_digital_grants_and_deliver_in_tx(&mut tx, order_id).await?;
        issued_grants = grants;
    } else if to == PaymentStatus::Refunded {
        revoke_order_download_grants_in_tx(&mut tx, order_id).await?;
        super::release_order_flash_sale_allocations_in_tx(&mut tx, order_id).await?;
    }

    super::sync_order_sales_count_in_tx(&mut tx, order_id).await?;

    let detail = load_order_detail_in_conn(&mut tx, order_id).await?;
    let downloads_claim_url = if !issued_grants.is_empty() {
        crate::storage::settings::resolve_order_storefront_url_in_conn(
            &mut tx,
            &detail.order.locale,
            opendash_core::commerce::StorefrontSlugRole::DownloadsClaim,
        )
        .await?
    } else {
        String::new()
    };
    tx.commit().await?;

    let hook_event = match to {
        PaymentStatus::Paid => Some("commerce/order_paid"),
        PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded => {
            Some("commerce/order_refunded")
        }
        _ => None,
    };
    let hook_payload = if matches!(
        to,
        PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded
    ) {
        super::wave3_hooks::build_order_refunded_payload(
            &detail.order,
            rec_amount,
            prev_refunded.saturating_add(rec_amount),
            to == PaymentStatus::Refunded,
            restocked,
            input.note.as_deref(),
        )
    } else {
        json!({
            "order_id": detail.order.id,
            "order_number": &detail.order.order_number,
            "payment_status": detail.order.payment_status,
            "amount_minor": rec_amount,
        })
    };
    let email_job = if to == PaymentStatus::Paid {
        detail.order.customer_email.as_ref().map(|email| {
            let mut body = format!(
                "Thanh toán {} cho đơn hàng {} đã được xác nhận.",
                format_money(detail.order.total_minor, &detail.currency),
                detail.order.order_number
            );
            if !issued_grants.is_empty() {
                let origin_base = public_origin.trim_end_matches('/');
                body.push_str("\n\nLiên kết tải sản phẩm số:");
                for (gid, title, tok) in &issued_grants {
                    body.push_str(&format!(
                        "\n- {title}: {origin_base}{downloads_claim_url}?grant={gid}&token={tok}"
                    ));
                }
            }
            CommerceOrderEmailJob {
                order_id: detail.order.id,
                to_email: email.clone(),
                subject: format!(
                    "Đã xác nhận thanh toán cho đơn hàng {}",
                    detail.order.order_number
                ),
                text_body: body,
                html_body: None,
            }
        })
    } else {
        None
    };

    Ok(OrderTransitionOutcome {
        hook_payload,
        detail,
        hook_event,
        email_job,
    })
}

pub async fn add_order_note(
    db: &SqlitePool,
    actor: &SessionContext,
    order_id: i64,
    expected_version: i64,
    input: OrderNoteInput,
) -> ApiResult<OrderDetail> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let curr_ver: Option<i64> =
        sqlx::query_scalar("SELECT version FROM commerce_orders WHERE id = ?")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(ver) = curr_ver else {
        return Err(ApiError::not_found("Không tìm thấy đơn hàng."));
    };
    if ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản đơn hàng đã thay đổi. Vui lòng tải lại.",
        ));
    }
    if let Some(opt) = input.internal_note.as_deref().map(str::trim).map(|s| {
        if s.is_empty() {
            None
        } else {
            Some(s.to_owned())
        }
    }) {
        sqlx::query("UPDATE commerce_orders SET internal_note = ?, version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?")
            .bind(opt)
            .bind(order_id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(msg) = input
        .message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        sqlx::query("INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json) VALUES (?, 'admin', ?, 'admin_note', ?, NULL)")
            .bind(order_id)
            .bind(&actor.user.username)
            .bind(msg)
            .execute(&mut *tx)
            .await?;
    }
    let detail = load_order_detail_in_conn(&mut tx, order_id).await?;
    tx.commit().await?;
    Ok(detail)
}

#[cfg(test)]
mod mail_tests {
    use crate::{
        operations::SiteCoordinator,
        paths::SitePaths,
        secrets::SecretStore,
        smtp::{
            CommerceOrderEmailJob, MailDeliveryError, MailDeliveryRequest, MailSender, SmtpService,
        },
    };
    use std::{
        future::Future,
        pin::Pin,
        sync::Arc,
        sync::atomic::{AtomicU64, Ordering},
        time::Duration,
    };

    static MAIL_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct MockOkSender;
    impl MailSender for MockOkSender {
        fn send_mail<'a>(
            &'a self,
            _req: &'a MailDeliveryRequest,
        ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>> {
            Box::pin(async { Ok(()) })
        }
    }

    #[tokio::test]
    async fn commerce_mock_mail_delivery_logs_order_email_sent() {
        let seq = MAIL_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let raw_root =
            std::env::temp_dir().join(format!("od-comm-mail-test-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raw_root);
        std::fs::create_dir_all(&raw_root).unwrap();
        let root = std::fs::canonicalize(&raw_root).unwrap();
        let site = root.join("site");
        let db_path = site.join("database/opendash.sqlite");
        let db = crate::storage::init_db(&db_path).await.unwrap();
        let coord = SiteCoordinator::acquire(SitePaths::from_parts(site.clone(), db_path)).unwrap();
        let lease = coord.admit_mutation().unwrap();
        sqlx::query("UPDATE site_smtp_settings SET enabled = 1, provider = 'smtp', host = '127.0.0.1', port = 2525, tls_mode = 'starttls', from_address = 'shop@example.com' WHERE id = 1").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO commerce_orders(order_number,public_lookup_token_hash,idempotency_scope_hash,checkout_payload_hash,customer_email,customer_phone,customer_name,shipping_address_json,currency_code,subtotal_minor,total_minor,shipping_method_label,payment_method,payment_status,fulfillment_status) VALUES('OD-2026-000099','lh','ish','ph','buyer@example.com','0901234567','Buyer','{}','VND',100000,100000,'Flat','cod','unpaid','unfulfilled')").execute(&db).await.unwrap();
        let order_id: i64 = sqlx::query_scalar(
            "SELECT id FROM commerce_orders WHERE order_number = 'OD-2026-000099'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        let svc = SmtpService::with_sender(
            db.clone(),
            SecretStore::new(site.join("database/secrets/smtp")),
            Arc::new(MockOkSender),
        );
        svc.spawn_commerce_order_email(
            CommerceOrderEmailJob {
                order_id,
                to_email: "buyer@example.com".into(),
                subject: "Order OD-2026-000099".into(),
                text_body: "Confirmed".into(),
                html_body: None,
            },
            lease,
        );
        for _ in 0..40 {
            let msg: Option<String> = sqlx::query_scalar("SELECT message FROM commerce_order_events WHERE order_id = ? AND event_type = 'order_email_sent'")
                .bind(order_id)
                .fetch_optional(&db)
                .await
                .unwrap();
            if let Some(m) = msg {
                assert!(m.contains("buyer@example.com"));
                db.close().await;
                drop(coord);
                let _ = std::fs::remove_dir_all(&root);
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("expected order_email_sent event for mock commerce mail");
    }
}
