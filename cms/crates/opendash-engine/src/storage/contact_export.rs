//! Snapshot-consistent contact CSV in bounded batches with cancellation backpressure.
use crate::error::{ApiError, ApiResult};
use sqlx::{SqliteConnection, SqlitePool};
use tokio::sync::mpsc;
const BATCH_SIZE: usize = 64;
const ROW_LIMIT: usize = 10_000;
#[derive(sqlx::FromRow)]
struct ExportRow {
    id: i64,
    form_name: String,
    reply_to_email: Option<String>,
    values_json: String,
    triage_status: String,
    created_at: String,
}

async fn batch(
    conn: &mut SqliteConnection,
    form: Option<i64>,
    q: Option<&str>,
    status: Option<&str>,
    before: Option<i64>,
    limit: usize,
) -> ApiResult<Vec<ExportRow>> {
    Ok(sqlx::query_as("SELECT s.id,f.title AS form_name,s.reply_to_email,s.values_json,s.triage_status,s.created_at FROM contact_submissions s JOIN contact_forms f ON f.id=s.form_id WHERE (?1 IS NULL OR s.form_id=?1) AND (?2 IS NULL OR s.triage_status=?2) AND (?3 IS NULL OR s.values_json LIKE ?3 ESCAPE '\\' OR s.reply_to_email LIKE ?3 ESCAPE '\\' OR f.title LIKE ?3 ESCAPE '\\') AND (?4 IS NULL OR s.id<?4) ORDER BY s.id DESC LIMIT ?5").bind(form).bind(status).bind(q).bind(before).bind(limit as i64).fetch_all(conn).await?)
}
fn format_batch(rows: Vec<ExportRow>) -> ApiResult<String> {
    let mut out = String::new();
    for row in rows {
        let values: serde_json::Value = serde_json::from_str(&row.values_json)?;
        let message = values
            .as_object()
            .map(|o| {
                o.values()
                    .map(|v| {
                        v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .unwrap_or_default();
        let cells = [
            row.id.to_string(),
            row.form_name,
            row.reply_to_email.unwrap_or_default(),
            message,
            row.triage_status,
            row.created_at,
        ];
        out.push_str(
            &cells
                .iter()
                .map(|s| opendash_core::redirects::escape_csv_formula_cell(s))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    Ok(out)
}

pub async fn export_csv(
    db: &SqlitePool,
    form: Option<i64>,
    q: Option<&str>,
    status: Option<&str>,
) -> ApiResult<mpsc::Receiver<Result<String, std::io::Error>>> {
    if let Some(s) = status {
        super::contact_triage::validate_status(s)?;
    }
    if q.is_some_and(|s| s.chars().count() > 100) {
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
    let status = status.map(str::to_owned);
    let mut tx = db.begin().await?;
    // Establish the read snapshot and validate SQL before sending HTTP headers.
    let first = batch(
        &mut tx,
        form,
        q.as_deref(),
        status.as_deref(),
        None,
        BATCH_SIZE,
    )
    .await?;
    let (send, receive) = mpsc::channel(1);
    tokio::spawn(async move {
        if send
            .send(Ok(
                "\u{FEFF}id,form,reply_to,message,status,created_at\r\n".to_owned()
            ))
            .await
            .is_err()
        {
            return;
        }
        let mut rows = first;
        let mut remaining = ROW_LIMIT;
        loop {
            if rows.is_empty() {
                break;
            }
            let count = rows.len();
            let before = rows.last().map(|r| r.id);
            let chunk = match format_batch(rows) {
                Ok(c) => c,
                Err(_) => {
                    let _ = send
                        .send(Err(std::io::Error::other("Contact export failed.")))
                        .await;
                    return;
                }
            };
            if send.send(Ok(chunk)).await.is_err() {
                return;
            }
            remaining -= count;
            if remaining == 0 || count < BATCH_SIZE {
                break;
            }
            rows = match batch(
                &mut tx,
                form,
                q.as_deref(),
                status.as_deref(),
                before,
                BATCH_SIZE.min(remaining),
            )
            .await
            {
                Ok(rows) => rows,
                Err(_) => {
                    let _ = send
                        .send(Err(std::io::Error::other("Contact export failed.")))
                        .await;
                    return;
                }
            };
        }
        if tx.commit().await.is_err() {
            let _ = send
                .send(Err(std::io::Error::other("Contact export failed.")))
                .await;
        }
    });
    Ok(receive)
}
#[cfg(test)]
#[path = "contact_export_tests.rs"]
mod tests;
