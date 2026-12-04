//! Contact inbox filtering, projection and atomic triage mutations.
use crate::error::{ApiError, ApiResult};
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Serialize, sqlx::FromRow)]
pub struct InboxItem {
    pub id: i64,
    pub form_id: i64,
    pub form_version: i64,
    pub form_name: String,
    pub reply_to_email: Option<String>,
    pub preview_text: String,
    pub triage_status: String,
    pub notification_state: String,
    pub sheet_sync_state: String,
    pub created_at: String,
}

pub fn validate_status(value: &str) -> ApiResult<()> {
    if matches!(value, "unread" | "read" | "spam") {
        Ok(())
    } else {
        Err(ApiError::bad_request("Invalid contact triage status."))
    }
}

pub async fn list(
    db: &SqlitePool,
    form: Option<i64>,
    q: Option<&str>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> ApiResult<(Vec<InboxItem>, i64)> {
    if let Some(s) = status {
        validate_status(s)?;
    }
    if q.is_some_and(|s| s.chars().count() > 100) || !(1..=10_000).contains(&limit) || offset < 0 {
        return Err(ApiError::bad_request("Invalid inbox filter."));
    }
    let q = q.map(|s| {
        format!(
            "%{}%",
            s.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    });
    let mut tx = db.begin().await?;
    let total=sqlx::query_scalar("SELECT COUNT(*) FROM contact_submissions s JOIN contact_forms f ON f.id=s.form_id WHERE (?1 IS NULL OR s.form_id=?1) AND (?2 IS NULL OR s.triage_status=?2) AND (?3 IS NULL OR s.values_json LIKE ?3 ESCAPE '\\' OR s.reply_to_email LIKE ?3 ESCAPE '\\' OR f.title LIKE ?3 ESCAPE '\\')").bind(form).bind(status).bind(&q).fetch_one(&mut *tx).await?;
    let mut items:Vec<InboxItem>=sqlx::query_as("SELECT s.id,s.form_id,s.form_version,f.title AS form_name,s.reply_to_email,s.values_json AS preview_text,s.triage_status,s.notification_state,s.sheet_sync_state,s.created_at FROM contact_submissions s JOIN contact_forms f ON f.id=s.form_id WHERE (?1 IS NULL OR s.form_id=?1) AND (?2 IS NULL OR s.triage_status=?2) AND (?3 IS NULL OR s.values_json LIKE ?3 ESCAPE '\\' OR s.reply_to_email LIKE ?3 ESCAPE '\\' OR f.title LIKE ?3 ESCAPE '\\') ORDER BY s.id DESC LIMIT ?4 OFFSET ?5").bind(form).bind(status).bind(&q).bind(limit).bind(offset).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    for item in &mut items {
        let values: serde_json::Value = serde_json::from_str(&item.preview_text)?;
        item.preview_text = values
            .as_object()
            .map(|o| {
                o.values()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .unwrap_or_default()
            .chars()
            .take(240)
            .collect();
    }
    Ok((items, total))
}

#[derive(Serialize)]
pub struct BulkResult {
    pub updated_count: u64,
    pub deleted_count: u64,
}

pub async fn bulk(db: &SqlitePool, ids: &[i64], action: &str) -> ApiResult<BulkResult> {
    let unique: std::collections::BTreeSet<_> = ids.iter().copied().collect();
    if ids.is_empty()
        || ids.len() > 100
        || unique.len() != ids.len()
        || ids.iter().any(|id| *id <= 0)
    {
        return Err(ApiError::bad_request(
            "Select 1 to 100 distinct submissions.",
        ));
    }
    if action != "delete" {
        validate_status(action)?;
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    // Validate the whole set before any change; never partially apply a bulk action.
    for id in ids {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM contact_submissions WHERE id=?)")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        if !exists {
            return Err(ApiError::not_found("Contact submission not found."));
        }
        if action == "delete" {
            let sending:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM contact_notification_attempts WHERE submission_id=? AND state='sending') OR EXISTS(SELECT 1 FROM contact_sheet_delivery_attempts WHERE submission_id=? AND state='sending')").bind(id).bind(id).fetch_one(&mut *tx).await?;
            if sending {
                return Err(ApiError::conflict(
                    "A notification or sheet sync is currently sending.",
                ));
            }
        }
    }
    let mut count = 0;
    for id in ids {
        count += if action == "delete" {
            sqlx::query("DELETE FROM contact_submissions WHERE id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected()
        } else {
            sqlx::query("UPDATE contact_submissions SET triage_status=? WHERE id=?")
                .bind(action)
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected()
        };
    }
    tx.commit().await?;
    Ok(BulkResult {
        updated_count: if action == "delete" { 0 } else { count },
        deleted_count: if action == "delete" { count } else { 0 },
    })
}

#[cfg(test)]
#[path = "admin_ops_tests.rs"]
mod tests;
