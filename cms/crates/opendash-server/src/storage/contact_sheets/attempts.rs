use std::collections::BTreeSet;

use opendash_core::sheets::{
    MAX_SHEET_ATTEMPTS, validate_apps_script_webhook_url, validate_sheet_name,
};
use sqlx::{Row, SqliteConnection, SqlitePool};

use super::{
    SheetAttemptFull, SheetDeliveryAttemptPublic, SheetTransportSnapshot, SubmissionSheetContext,
    get_sheet_config_in_conn,
};
use crate::{
    error::{ApiError, ApiResult},
    secrets::SecretRef,
};

fn map_attempt_public(row: &sqlx::sqlite::SqliteRow) -> SheetDeliveryAttemptPublic {
    SheetDeliveryAttemptPublic {
        id: row.get("id"),
        attempt_number: row.get("attempt_number"),
        version: row.get("version"),
        state: row.get("state"),
        diagnostic_code: row.get("diagnostic_code"),
        started_at: row.get("started_at"),
        finished_at: row.get("finished_at"),
    }
}

pub async fn create_initial_attempt_in_conn(
    conn: &mut SqliteConnection,
    form_id: i64,
    submission_id: i64,
) -> ApiResult<Option<i64>> {
    let cfg = get_sheet_config_in_conn(conn, form_id).await?;
    if !cfg.enabled || cfg.webhook_url.trim().is_empty() {
        return Ok(None);
    }

    let snapshot = SheetTransportSnapshot::from_config(&cfg);
    let snapshot_json = serde_json::to_string(&snapshot)
        .map_err(|_| ApiError::internal("Không thể lưu snapshot cấu hình Google Sheets."))?;

    let row = sqlx::query(
        "INSERT INTO contact_sheet_delivery_attempts
            (submission_id, attempt_number, state, version, transport_snapshot_json)
         VALUES (?1, 1, 'pending', 1, ?2)
         RETURNING id",
    )
    .bind(submission_id)
    .bind(&snapshot_json)
    .fetch_one(&mut *conn)
    .await?;

    sqlx::query("UPDATE contact_submissions SET sheet_sync_state = 'pending' WHERE id = ?1")
        .bind(submission_id)
        .execute(&mut *conn)
        .await?;

    Ok(Some(row.get("id")))
}

pub async fn claim_pending_attempt(
    db: &SqlitePool,
    attempt_id: i64,
) -> ApiResult<Option<SheetAttemptFull>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let res = sqlx::query(
        "UPDATE contact_sheet_delivery_attempts
         SET state = 'sending', version = version + 1, started_at = datetime('now')
         WHERE id = ?1 AND state = 'pending'",
    )
    .bind(attempt_id)
    .execute(&mut *tx)
    .await?;

    if res.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(None);
    }

    let row = sqlx::query(
        "SELECT id, submission_id, attempt_number, state, version, transport_snapshot_json
         FROM contact_sheet_delivery_attempts WHERE id = ?1",
    )
    .bind(attempt_id)
    .fetch_one(&mut *tx)
    .await?;

    let sub_id: i64 = row.get("submission_id");
    sqlx::query("UPDATE contact_submissions SET sheet_sync_state = 'sending' WHERE id = ?1")
        .bind(sub_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let snap_json: String = row.get("transport_snapshot_json");
    let snapshot: SheetTransportSnapshot = serde_json::from_str(&snap_json)
        .map_err(|_| ApiError::internal("Snapshot Google Sheets không hợp lệ."))?;
    Ok(Some(SheetAttemptFull {
        id: row.get("id"),
        submission_id: row.get("submission_id"),
        attempt_number: row.get("attempt_number"),
        state: row.get("state"),
        version: row.get("version"),
        snapshot,
    }))
}

pub async fn finish_attempt(
    db: &SqlitePool,
    attempt_id: i64,
    new_state: &str,
    diagnostic_code: Option<&str>,
) -> ApiResult<SheetDeliveryAttemptPublic> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row = sqlx::query(
        "UPDATE contact_sheet_delivery_attempts
         SET state = ?1, version = version + 1, finished_at = datetime('now'), diagnostic_code = ?2
         WHERE id = ?3 AND state = 'sending'
         RETURNING id, submission_id, attempt_number, version, state, diagnostic_code, started_at, finished_at",
    )
    .bind(new_state)
    .bind(diagnostic_code)
    .bind(attempt_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = row else {
        return Err(ApiError::conflict(
            "Trạng thái đồng bộ Google Sheets đã thay đổi.",
        ));
    };
    let sub_id: i64 = row.get("submission_id");
    sqlx::query("UPDATE contact_submissions SET sheet_sync_state = ?1 WHERE id = ?2")
        .bind(new_state)
        .bind(sub_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(map_attempt_public(&row))
}

pub async fn claim_or_create_manual_attempt(
    db: &SqlitePool,
    submission_id: i64,
    expected_attempt_version: i64,
    acknowledge_duplicate_risk: bool,
) -> ApiResult<SheetAttemptFull> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let form_id: Option<i64> =
        sqlx::query_scalar("SELECT form_id FROM contact_submissions WHERE id = ?1")
            .bind(submission_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(form_id) = form_id else {
        return Err(ApiError::not_found("Không tìm thấy thư liên hệ."));
    };

    let cfg = get_sheet_config_in_conn(&mut tx, form_id).await?;
    if cfg.webhook_url.trim().is_empty() {
        return Err(ApiError::bad_request(
            "Chưa cấu hình URL Google Apps Script cho form này.",
        ));
    }
    let snapshot = SheetTransportSnapshot::from_config(&cfg);
    let snap_json = serde_json::to_string(&snapshot)
        .map_err(|_| ApiError::internal("Không thể lưu snapshot cấu hình Google Sheets."))?;

    let latest = sqlx::query(
        "SELECT id, attempt_number, state, version
         FROM contact_sheet_delivery_attempts
         WHERE submission_id = ?1
         ORDER BY attempt_number DESC
         LIMIT 1",
    )
    .bind(submission_id)
    .fetch_optional(&mut *tx)
    .await?;

    let row = match latest {
        None => {
            if expected_attempt_version != 0 {
                return Err(ApiError::conflict(
                    "Phiên bản attempt đồng bộ Google Sheets không khớp (If-Match).",
                ));
            }
            sqlx::query(
                "INSERT INTO contact_sheet_delivery_attempts
                    (submission_id, attempt_number, state, version, transport_snapshot_json, started_at)
                 VALUES (?1, 1, 'sending', 1, ?2, datetime('now'))
                 RETURNING id, submission_id, attempt_number, state, version",
            )
            .bind(submission_id)
            .bind(&snap_json)
            .fetch_one(&mut *tx)
            .await?
        }
        Some(latest) => {
            let latest_id: i64 = latest.get("id");
            let latest_num: i64 = latest.get("attempt_number");
            let latest_state: String = latest.get("state");
            let latest_ver: i64 = latest.get("version");

            if latest_ver != expected_attempt_version {
                return Err(ApiError::conflict(
                    "Phiên bản attempt đồng bộ Google Sheets không khớp (If-Match).",
                ));
            }
            if latest_state == "sending" {
                return Err(ApiError::conflict(
                    "Thư liên hệ này đang được đồng bộ sang Google Sheets.",
                ));
            }
            if latest_state == "sent" {
                return Err(ApiError::conflict(
                    "Thư liên hệ này đã được đồng bộ sang Google Sheets.",
                ));
            }
            if latest_state == "unknown" && !acknowledge_duplicate_risk {
                return Err(ApiError::conflict(
                    "Attempt đồng bộ Google Sheets trước ở trạng thái unknown; cần acknowledge_duplicate_risk=true để thử lại.",
                ));
            }

            if latest_state == "pending" {
                sqlx::query(
                    "UPDATE contact_sheet_delivery_attempts
                     SET state = 'sending', version = version + 1, started_at = datetime('now'),
                         transport_snapshot_json = ?1
                     WHERE id = ?2 AND state = 'pending' AND version = ?3
                     RETURNING id, submission_id, attempt_number, state, version",
                )
                .bind(&snap_json)
                .bind(latest_id)
                .bind(expected_attempt_version)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| {
                    ApiError::conflict("Trạng thái đồng bộ Google Sheets đã thay đổi.")
                })?
            } else {
                if latest_num >= MAX_SHEET_ATTEMPTS {
                    return Err(ApiError::conflict(
                        "Đã đạt giới hạn tối đa 3 lần thử đồng bộ Google Sheets cho thư liên hệ này.",
                    ));
                }
                sqlx::query(
                    "INSERT INTO contact_sheet_delivery_attempts
                        (submission_id, attempt_number, state, version, transport_snapshot_json, started_at)
                     VALUES (?1, ?2, 'sending', 1, ?3, datetime('now'))
                     RETURNING id, submission_id, attempt_number, state, version",
                )
                .bind(submission_id)
                .bind(latest_num + 1)
                .bind(&snap_json)
                .fetch_one(&mut *tx)
                .await?
            }
        }
    };

    sqlx::query("UPDATE contact_submissions SET sheet_sync_state = 'sending' WHERE id = ?1")
        .bind(submission_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(SheetAttemptFull {
        id: row.get("id"),
        submission_id: row.get("submission_id"),
        attempt_number: row.get("attempt_number"),
        state: row.get("state"),
        version: row.get("version"),
        snapshot,
    })
}

pub async fn list_attempts_for_submission(
    db: &SqlitePool,
    submission_id: i64,
) -> ApiResult<Vec<SheetDeliveryAttemptPublic>> {
    let rows = sqlx::query(
        "SELECT id, attempt_number, version, state, diagnostic_code, started_at, finished_at
         FROM contact_sheet_delivery_attempts
         WHERE submission_id = ?1
         ORDER BY attempt_number ASC",
    )
    .bind(submission_id)
    .fetch_all(db)
    .await?;

    Ok(rows.iter().map(map_attempt_public).collect())
}

pub async fn get_submission_sheet_context(
    db: &SqlitePool,
    submission_id: i64,
) -> Result<Option<SubmissionSheetContext>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT s.values_json, s.schema_snapshot_json, s.reply_to_email, s.created_at,
                f.id AS form_id, f.slug AS form_slug, f.title AS form_title
         FROM contact_submissions s
         JOIN contact_forms f ON f.id = s.form_id
         WHERE s.id = ?1",
    )
    .bind(submission_id)
    .fetch_optional(db)
    .await?;

    Ok(row.map(|r| SubmissionSheetContext {
        form_id: r.get("form_id"),
        form_slug: r.get("form_slug"),
        form_title: r.get("form_title"),
        values_json: r.get("values_json"),
        schema_json: r.get("schema_snapshot_json"),
        reply_to_email: r.get("reply_to_email"),
        created_at: r.get("created_at"),
    }))
}

async fn update_submissions_sheet_state(
    tx: &mut SqliteConnection,
    rows: Vec<sqlx::sqlite::SqliteRow>,
    new_state: &str,
) -> ApiResult<u64> {
    let count = rows.len() as u64;
    let unique_subs: BTreeSet<i64> = rows.into_iter().map(|r| r.get("submission_id")).collect();
    for sub_id in unique_subs {
        sqlx::query("UPDATE contact_submissions SET sheet_sync_state = ?1 WHERE id = ?2")
            .bind(new_state)
            .bind(sub_id)
            .execute(&mut *tx)
            .await?;
    }
    Ok(count)
}

pub async fn recover_inflight_sheet_deliveries(db: &SqlitePool) -> ApiResult<u64> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let sending_rows = sqlx::query(
        "UPDATE contact_sheet_delivery_attempts
         SET state = 'unknown',
             version = version + 1,
             finished_at = COALESCE(finished_at, datetime('now')),
             diagnostic_code = 'interrupted_on_startup'
         WHERE state = 'sending'
         RETURNING submission_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut updated = update_submissions_sheet_state(&mut tx, sending_rows, "unknown").await?;

    let pending_rows = sqlx::query(
        "UPDATE contact_sheet_delivery_attempts
         SET state = 'failed',
             version = version + 1,
             finished_at = COALESCE(finished_at, datetime('now')),
             diagnostic_code = 'interrupted_before_send'
         WHERE state = 'pending'
         RETURNING submission_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    updated += update_submissions_sheet_state(&mut tx, pending_rows, "failed").await?;

    tx.commit().await?;
    Ok(updated)
}

pub async fn recover_inflight_contact_deliveries(db: &SqlitePool) -> ApiResult<u64> {
    let email = crate::storage::smtp::recover_inflight_notifications(db).await?;
    let sheets = recover_inflight_sheet_deliveries(db).await?;
    Ok(email + sheets)
}

pub async fn sanitize_restored_sheets_in_conn(conn: &mut SqliteConnection) -> ApiResult<()> {
    let cfg_rows = sqlx::query(
        "SELECT enabled, webhook_url, sheet_name, secret_ref FROM contact_form_sheet_configs",
    )
    .fetch_all(&mut *conn)
    .await?;
    for row in cfg_rows {
        let enabled = row.get::<i64, _>("enabled") != 0;
        let url: String = row.get("webhook_url");
        let sheet_name: String = row.get("sheet_name");
        let secret_ref: Option<String> = row.get("secret_ref");
        if enabled || !url.trim().is_empty() {
            validate_apps_script_webhook_url(&url).map_err(ApiError::bad_request)?;
        }
        validate_sheet_name(&sheet_name).map_err(ApiError::bad_request)?;
        if let Some(ref raw_ref) = secret_ref {
            SecretRef::parse(raw_ref.trim())?;
        }
    }

    let attempt_rows =
        sqlx::query("SELECT transport_snapshot_json FROM contact_sheet_delivery_attempts")
            .fetch_all(&mut *conn)
            .await?;
    for row in attempt_rows {
        let raw: String = row.get("transport_snapshot_json");
        let snap: SheetTransportSnapshot = serde_json::from_str(&raw).map_err(|_| {
            ApiError::bad_request("Snapshot đồng bộ Google Sheets trong backup không hợp lệ.")
        })?;
        if !snap.webhook_url.trim().is_empty() {
            validate_apps_script_webhook_url(&snap.webhook_url).map_err(ApiError::bad_request)?;
        }
        validate_sheet_name(&snap.sheet_name).map_err(ApiError::bad_request)?;
        if let Some(ref raw_ref) = snap.secret_ref {
            SecretRef::parse(raw_ref.trim())?;
        }
    }

    sqlx::query(
        "UPDATE contact_form_sheet_configs
         SET enabled = 0, version = version + 1, updated_at = datetime('now')
         WHERE enabled != 0",
    )
    .execute(&mut *conn)
    .await?;

    let inflight_rows = sqlx::query(
        "UPDATE contact_sheet_delivery_attempts
         SET state = 'unknown',
             version = version + 1,
             diagnostic_code = COALESCE(diagnostic_code, 'restored_unknown')
         WHERE state IN ('pending', 'sending')
         RETURNING submission_id",
    )
    .fetch_all(&mut *conn)
    .await?;
    update_submissions_sheet_state(conn, inflight_rows, "unknown").await?;

    Ok(())
}
