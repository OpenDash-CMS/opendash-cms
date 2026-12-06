//! SQLite persistence for Official Update Center policy (`_updates_policy`)
//! and state (`_updates_state`) inside `site_global_option_values` (migration 0048).

use opendash_core::updates::{
    UPDATES_SCHEMA_VERSION, UpdatesPolicyV1, UpdatesStateV1, normalize_policy_packages,
};
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    error::{ApiError, ApiResult},
    operations::SiteCoordinator,
};

pub const UPDATES_POLICY_OPTION_KEY: &str = "_updates_policy";
pub const UPDATES_STATE_OPTION_KEY: &str = "_updates_state";

async fn upsert_global_option_in_conn(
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

pub async fn load_updates_policy_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<UpdatesPolicyV1> {
    let raw: Option<String> = sqlx::query_scalar(
        "SELECT value_json FROM site_global_option_values WHERE option_key = ?",
    )
    .bind(UPDATES_POLICY_OPTION_KEY)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(json_str) = raw else {
        return Ok(UpdatesPolicyV1::default());
    };
    let Ok(mut policy) = serde_json::from_str::<UpdatesPolicyV1>(&json_str) else {
        return Ok(UpdatesPolicyV1::default());
    };
    if let Ok(norm) = normalize_policy_packages(&policy.auto_update_packages) {
        policy.auto_update_packages = norm;
    } else {
        policy.auto_update_packages.clear();
    }
    policy.schema_version = UPDATES_SCHEMA_VERSION;
    Ok(policy)
}

pub async fn load_updates_policy(db: &SqlitePool) -> ApiResult<UpdatesPolicyV1> {
    let mut conn = db.acquire().await?;
    load_updates_policy_in_conn(&mut conn).await
}

pub async fn save_updates_policy(
    db: &SqlitePool,
    coordinator: &SiteCoordinator,
    policy: &UpdatesPolicyV1,
) -> ApiResult<UpdatesPolicyV1> {
    let normalized = UpdatesPolicyV1 {
        schema_version: UPDATES_SCHEMA_VERSION,
        check_enabled: policy.check_enabled,
        auto_update_packages: normalize_policy_packages(&policy.auto_update_packages)
            .map_err(|e| ApiError::bad_request(e.to_string()))?,
    };
    let json_val = serde_json::to_string(&normalized)?;
    let _lease = coordinator.admit_mutation()?;
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    upsert_global_option_in_conn(&mut conn, UPDATES_POLICY_OPTION_KEY, &json_val).await?;
    conn.commit().await?;
    Ok(normalized)
}

pub async fn load_updates_state_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<UpdatesStateV1> {
    let raw: Option<String> = sqlx::query_scalar(
        "SELECT value_json FROM site_global_option_values WHERE option_key = ?",
    )
    .bind(UPDATES_STATE_OPTION_KEY)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(json_str) = raw else {
        return Ok(UpdatesStateV1::default());
    };
    let Ok(mut state) = serde_json::from_str::<UpdatesStateV1>(&json_str) else {
        return Ok(UpdatesStateV1::default());
    };
    state.schema_version = UPDATES_SCHEMA_VERSION;
    Ok(state)
}

pub async fn load_updates_state(db: &SqlitePool) -> ApiResult<UpdatesStateV1> {
    let mut conn = db.acquire().await?;
    load_updates_state_in_conn(&mut conn).await
}

pub async fn save_updates_state_in_conn(
    conn: &mut SqliteConnection,
    state: &UpdatesStateV1,
) -> ApiResult<()> {
    let mut normalized = state.clone();
    normalized.schema_version = UPDATES_SCHEMA_VERSION;
    let json_val = serde_json::to_string(&normalized)?;
    upsert_global_option_in_conn(conn, UPDATES_STATE_OPTION_KEY, &json_val).await
}

pub async fn upsert_installed_official_digest_in_conn(
    conn: &mut SqliteConnection,
    pkg_key: &str,
    digest_opt: Option<&str>,
) -> ApiResult<()> {
    let mut state = load_updates_state_in_conn(conn).await?;
    match digest_opt {
        Some(digest) => {
            state
                .installed_official_digests
                .insert(pkg_key.to_owned(), digest.to_owned());
        }
        None => {
            state.installed_official_digests.remove(pkg_key);
        }
    }
    save_updates_state_in_conn(conn, &state).await
}

pub async fn record_verified_feed_state(
    db: &SqlitePool,
    coordinator: &SiteCoordinator,
    sequence: u64,
    key_id: &str,
    checked_at: &str,
) -> ApiResult<UpdatesStateV1> {
    let _lease = coordinator.admit_mutation()?;
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut state = load_updates_state_in_conn(&mut conn).await?;
    if sequence > state.last_verified_sequence {
        state.last_verified_sequence = sequence;
    }
    state.last_checked_at = Some(checked_at.to_owned());
    state.last_verified_key_id = Some(key_id.to_owned());
    state.last_error = None;
    save_updates_state_in_conn(&mut conn, &state).await?;
    conn.commit().await?;
    Ok(state)
}

pub async fn record_feed_check_error(
    db: &SqlitePool,
    coordinator: &SiteCoordinator,
    checked_at: &str,
    error_msg: &str,
) -> ApiResult<()> {
    let _lease = coordinator.admit_mutation()?;
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut state = load_updates_state_in_conn(&mut conn).await?;
    state.last_checked_at = Some(checked_at.to_owned());
    let truncated: String = error_msg.chars().take(512).collect();
    state.last_error = Some(truncated);
    save_updates_state_in_conn(&mut conn, &state).await?;
    conn.commit().await?;
    Ok(())
}

pub async fn record_auto_run_timestamp(
    db: &SqlitePool,
    coordinator: &SiteCoordinator,
    ran_at: &str,
) -> ApiResult<()> {
    let _lease = coordinator.admit_mutation()?;
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut state = load_updates_state_in_conn(&mut conn).await?;
    state.last_auto_run_at = Some(ran_at.to_owned());
    save_updates_state_in_conn(&mut conn, &state).await?;
    conn.commit().await?;
    Ok(())
}
