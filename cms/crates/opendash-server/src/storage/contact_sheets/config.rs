use sqlx::{Row, SqliteConnection, SqlitePool};

use super::{ContactFormSheetConfigInternal, SheetConfigUpdate};
use crate::{
    error::{ApiError, ApiResult},
    secrets::SecretStore,
};

fn default_unconfigured(form_id: i64) -> ContactFormSheetConfigInternal {
    ContactFormSheetConfigInternal {
        form_id,
        enabled: false,
        webhook_url: String::new(),
        sheet_name: String::new(),
        secret_ref: None,
        version: 0,
        updated_at: None,
    }
}

fn map_config_row(row: &sqlx::sqlite::SqliteRow) -> ContactFormSheetConfigInternal {
    ContactFormSheetConfigInternal {
        form_id: row.get("form_id"),
        enabled: row.get::<i64, _>("enabled") != 0,
        webhook_url: row.get("webhook_url"),
        sheet_name: row.get("sheet_name"),
        secret_ref: row.get("secret_ref"),
        version: row.get("version"),
        updated_at: row.get("updated_at"),
    }
}

pub async fn get_sheet_config_in_conn(
    conn: &mut SqliteConnection,
    form_id: i64,
) -> ApiResult<ContactFormSheetConfigInternal> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM contact_forms WHERE id = ?1")
        .bind(form_id)
        .fetch_optional(&mut *conn)
        .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Không tìm thấy form liên hệ."));
    }

    let row = sqlx::query(
        "SELECT form_id, enabled, webhook_url, sheet_name, secret_ref, version, updated_at
         FROM contact_form_sheet_configs
         WHERE form_id = ?1",
    )
    .bind(form_id)
    .fetch_optional(&mut *conn)
    .await?;

    Ok(match row {
        Some(r) => map_config_row(&r),
        None => default_unconfigured(form_id),
    })
}

pub async fn get_sheet_config(
    db: &SqlitePool,
    form_id: i64,
) -> ApiResult<ContactFormSheetConfigInternal> {
    let mut conn = db.acquire().await?;
    get_sheet_config_in_conn(&mut conn, form_id).await
}

pub async fn put_sheet_config_cas(
    db: &SqlitePool,
    form_id: i64,
    expected_version: i64,
    update: SheetConfigUpdate,
) -> ApiResult<ContactFormSheetConfigInternal> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let current = get_sheet_config_in_conn(&mut tx, form_id).await?;
    if current.version != expected_version {
        return Err(ApiError::conflict(
            "Cấu hình Google Sheets của form đã thay đổi (If-Match không khớp).",
        ));
    }

    let enabled_i64 = i64::from(update.enabled);
    if current.version == 0 {
        let res = sqlx::query(
            "INSERT INTO contact_form_sheet_configs
                (form_id, enabled, webhook_url, sheet_name, secret_ref, version, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, datetime('now'))",
        )
        .bind(form_id)
        .bind(enabled_i64)
        .bind(&update.webhook_url)
        .bind(&update.sheet_name)
        .bind(&update.secret_ref)
        .execute(&mut *tx)
        .await;

        match res {
            Ok(_) => {}
            Err(sqlx::Error::Database(db_err)) if db_err.is_foreign_key_violation() => {
                return Err(ApiError::not_found("Không tìm thấy form liên hệ."));
            }
            Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
                return Err(ApiError::conflict(
                    "Cấu hình Google Sheets của form đã thay đổi (If-Match không khớp).",
                ));
            }
            Err(err) => return Err(err.into()),
        }
    } else {
        let res = sqlx::query(
            "UPDATE contact_form_sheet_configs
             SET enabled = ?1, webhook_url = ?2, sheet_name = ?3, secret_ref = ?4,
                 version = version + 1, updated_at = datetime('now')
             WHERE form_id = ?5 AND version = ?6",
        )
        .bind(enabled_i64)
        .bind(&update.webhook_url)
        .bind(&update.sheet_name)
        .bind(&update.secret_ref)
        .bind(form_id)
        .bind(expected_version)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            return Err(ApiError::conflict(
                "Cấu hình Google Sheets của form đã thay đổi (If-Match không khớp).",
            ));
        }
    }

    let updated = get_sheet_config_in_conn(&mut tx, form_id).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn has_sheet_config_for_form(db: &SqlitePool, form_id: i64) -> ApiResult<bool> {
    let exists: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM contact_form_sheet_configs WHERE form_id = ?1)",
    )
    .bind(form_id)
    .fetch_one(db)
    .await?;
    Ok(exists != 0)
}

pub async fn list_form_ids_with_sheet_config(
    db: &SqlitePool,
) -> ApiResult<std::collections::HashSet<i64>> {
    let ids: Vec<i64> = sqlx::query_scalar("SELECT form_id FROM contact_form_sheet_configs")
        .fetch_all(db)
        .await?;
    Ok(ids.into_iter().collect())
}

pub async fn cleanup_unused_secret_blob(
    db: &SqlitePool,
    secrets: &SecretStore,
    secret_ref: &str,
) -> ApiResult<()> {
    let referenced = crate::storage::secret_refs::collect_referenced_secret_refs(db).await?;
    if !referenced.contains(secret_ref) {
        secrets.remove_secret_blob(secret_ref);
    }
    Ok(())
}
