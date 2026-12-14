use opendash_core::commerce::CommerceSettingsV1;
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

pub const COMMERCE_ENABLED_OPTION_KEY: &str = "_commerce_enabled";
pub const COMMERCE_SETTINGS_OPTION_KEY: &str = "_commerce_settings";
pub const COMMERCE_SETTINGS_VERSION_KEY: &str = "_commerce_settings_version";
pub const COMMERCE_ORDER_SEQ_OPTION_KEY: &str = "_commerce_order_seq";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OrderSequenceState {
    year: i32,
    seq: i64,
}

pub(in crate::storage::settings) async fn upsert_global_option_in_conn(
    conn: &mut SqliteConnection,
    option_key: &str,
    value_json: &str,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
         VALUES (?, ?, datetime('now'))
         ON CONFLICT(option_key) DO UPDATE SET
           value_json = excluded.value_json,
           updated_at = excluded.updated_at",
    )
    .bind(option_key)
    .bind(value_json)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn is_commerce_enabled_in_conn(conn: &mut SqliteConnection) -> ApiResult<bool> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
            .bind(COMMERCE_ENABLED_OPTION_KEY)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<bool>(s).ok())
        .unwrap_or(false))
}

pub async fn is_commerce_enabled(db: &SqlitePool) -> ApiResult<bool> {
    let mut conn = db.acquire().await?;
    is_commerce_enabled_in_conn(&mut conn).await
}

pub async fn set_commerce_enabled_in_conn(
    conn: &mut SqliteConnection,
    enabled: bool,
) -> ApiResult<()> {
    let json = serde_json::to_string(&enabled)?;
    upsert_global_option_in_conn(conn, COMMERCE_ENABLED_OPTION_KEY, &json).await
}

pub async fn get_commerce_settings_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<(CommerceSettingsV1, i64)> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT option_key, value_json FROM site_global_option_values WHERE option_key IN (?, ?)",
    )
    .bind(COMMERCE_SETTINGS_OPTION_KEY)
    .bind(COMMERCE_SETTINGS_VERSION_KEY)
    .fetch_all(&mut *conn)
    .await?;

    let mut settings = CommerceSettingsV1::default();
    let mut version: i64 = 1;
    for (k, val_json) in rows {
        if k == COMMERCE_SETTINGS_OPTION_KEY {
            if let Ok(parsed) = serde_json::from_str::<CommerceSettingsV1>(&val_json) {
                settings = parsed;
            }
        } else if k == COMMERCE_SETTINGS_VERSION_KEY
            && let Ok(v) = serde_json::from_str::<i64>(&val_json)
            && v >= 1
        {
            version = v;
        }
    }
    Ok((settings, version))
}

pub async fn get_commerce_settings(db: &SqlitePool) -> ApiResult<(CommerceSettingsV1, i64)> {
    let mut conn = db.acquire().await?;
    get_commerce_settings_in_conn(&mut conn).await
}

pub async fn save_commerce_settings_in_tx(
    conn: &mut SqliteConnection,
    expected_version: i64,
    incoming: &CommerceSettingsV1,
) -> ApiResult<(CommerceSettingsV1, i64)> {
    let mut clean = incoming.clone();
    let (current_settings, current_version) = get_commerce_settings_in_conn(conn).await?;
    if current_version != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản cấu hình Commerce đã thay đổi. Vui lòng tải lại.",
        ));
    }
    clean.slugs = current_settings.slugs;
    clean.validate().map_err(ApiError::unprocessable)?;
    let next_version = current_version + 1;
    let settings_json = serde_json::to_string(&clean)?;
    let version_json = serde_json::to_string(&next_version)?;
    upsert_global_option_in_conn(conn, COMMERCE_SETTINGS_OPTION_KEY, &settings_json).await?;
    upsert_global_option_in_conn(conn, COMMERCE_SETTINGS_VERSION_KEY, &version_json).await?;
    Ok((clean, next_version))
}

pub async fn save_commerce_settings(
    db: &SqlitePool,
    actor: &crate::auth::SessionContext,
    expected_version: i64,
    incoming: &CommerceSettingsV1,
) -> ApiResult<(CommerceSettingsV1, i64)> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let (saved, next_version) =
        save_commerce_settings_in_tx(&mut tx, expected_version, incoming).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((saved, next_version))
}

pub async fn next_commerce_order_number_in_tx(
    conn: &mut SqliteConnection,
    prefix: &str,
) -> ApiResult<String> {
    let year: i32 = sqlx::query_scalar("SELECT CAST(strftime('%Y', 'now') AS INTEGER)")
        .fetch_one(&mut *conn)
        .await?;
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
            .bind(COMMERCE_ORDER_SEQ_OPTION_KEY)
            .fetch_optional(&mut *conn)
            .await?;
    let prev = raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<OrderSequenceState>(s).ok());
    let next_seq = match prev {
        Some(st) if st.year == year && st.seq >= 0 => st.seq + 1,
        _ => 1,
    };
    let next_state = OrderSequenceState {
        year,
        seq: next_seq,
    };
    let json = serde_json::to_string(&next_state)?;
    upsert_global_option_in_conn(conn, COMMERCE_ORDER_SEQ_OPTION_KEY, &json).await?;
    Ok(format!("{prefix}{year}-{next_seq:06}"))
}
