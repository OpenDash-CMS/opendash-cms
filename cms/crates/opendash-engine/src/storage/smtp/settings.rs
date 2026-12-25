use opendash_core::mail::{MailProviderConfig, MailProviderKind};
use sqlx::{Row, SqliteConnection, SqlitePool};

use super::{SmtpSettingsInternal, SmtpSettingsUpdate, TlsMode};
use crate::error::{ApiError, ApiResult};

fn map_settings_row(row: &sqlx::sqlite::SqliteRow) -> ApiResult<SmtpSettingsInternal> {
    let tls_raw: String = row.get("tls_mode");
    let port_i64: i64 = row.get("port");
    let provider_raw: String = row.get("provider");
    let config_raw: String = row.get("provider_config_json");
    let provider = MailProviderKind::parse(&provider_raw).map_err(ApiError::internal)?;
    let provider_config: MailProviderConfig = serde_json::from_str(&config_raw).map_err(|_| {
        ApiError::internal("Email provider configuration in the database is invalid.")
    })?;
    Ok(SmtpSettingsInternal {
        enabled: row.get::<i64, _>("enabled") != 0,
        provider,
        provider_config,
        host: row.get("host"),
        port: u16::try_from(port_i64).unwrap_or(587),
        tls_mode: TlsMode::parse(&tls_raw)?,
        username: row.get("username"),
        secret_ref: row.get("secret_ref"),
        from_address: row.get("from_address"),
        recipient_address: row.get("recipient_address"),
        version: row.get("version"),
    })
}

pub async fn get_smtp_settings(db: &SqlitePool) -> ApiResult<SmtpSettingsInternal> {
    let row = sqlx::query(
        "SELECT enabled, provider, provider_config_json, host, port, tls_mode, username, secret_ref, from_address, recipient_address, version
         FROM site_smtp_settings WHERE id = 1",
    )
    .fetch_one(db)
    .await?;
    map_settings_row(&row)
}

pub async fn get_smtp_settings_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<SmtpSettingsInternal> {
    let row = sqlx::query(
        "SELECT enabled, provider, provider_config_json, host, port, tls_mode, username, secret_ref, from_address, recipient_address, version
         FROM site_smtp_settings WHERE id = 1",
    )
    .fetch_one(&mut *conn)
    .await?;
    map_settings_row(&row)
}

pub async fn put_smtp_settings_cas(
    db: &SqlitePool,
    expected_version: i64,
    update: SmtpSettingsUpdate,
) -> ApiResult<SmtpSettingsInternal> {
    let config_json = serde_json::to_string(&update.provider_config)
        .map_err(|_| ApiError::internal("Could not save email provider configuration."))?;
    let res = sqlx::query(
        "UPDATE site_smtp_settings
         SET enabled = ?, provider = ?, provider_config_json = ?, host = ?, port = ?, tls_mode = ?, username = ?,
             secret_ref = ?, from_address = ?, recipient_address = ?,
             version = version + 1, updated_at = datetime('now')
         WHERE id = 1 AND version = ?",
    )
    .bind(if update.enabled { 1_i64 } else { 0_i64 })
    .bind(update.provider.as_str())
    .bind(&config_json)
    .bind(&update.host)
    .bind(i64::from(update.port))
    .bind(update.tls_mode.as_str())
    .bind(&update.username)
    .bind(&update.secret_ref)
    .bind(&update.from_address)
    .bind(&update.recipient_address)
    .bind(expected_version)
    .execute(db)
    .await?;

    if res.rows_affected() == 0 {
        return Err(ApiError::conflict(
            "Cấu hình SMTP đã thay đổi (If-Match không khớp).",
        ));
    }
    crate::cache::SiteCacheEpoch::global().bump();
    get_smtp_settings(db).await
}
