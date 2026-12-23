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

pub mod feed_health;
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
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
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

pub async fn load_updates_state_in_conn(conn: &mut SqliteConnection) -> ApiResult<UpdatesStateV1> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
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

pub async fn is_package_active_or_enabled(
    db: &SqlitePool,
    kind: opendash_core::updates::OfficialPackageKind,
    package_id: &str,
) -> ApiResult<bool> {
    match kind {
        opendash_core::updates::OfficialPackageKind::Theme => {
            let selected: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id = 1")
                    .fetch_optional(db)
                    .await?
                    .flatten();
            Ok(selected.as_deref() == Some(package_id))
        }
        opendash_core::updates::OfficialPackageKind::Plugin => {
            let enabled: Option<i64> =
                sqlx::query_scalar("SELECT enabled FROM plugins WHERE id = ?")
                    .bind(package_id)
                    .fetch_optional(db)
                    .await?;
            Ok(enabled == Some(1))
        }
    }
}

pub async fn compute_plugin_db_schema_fingerprint(
    db_path: &std::path::Path,
) -> ApiResult<Option<String>> {
    if !db_path.is_file() {
        return Ok(None);
    }
    crate::secrets::ensure_no_reparse_or_symlink(db_path)?;
    let open_path = crate::paths::sqlite_open_path(db_path);
    let opts = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&open_path)
        .create_if_missing(false)
        .read_only(true)
        .pragma("trusted_schema", "OFF")
        .pragma("query_only", "ON");
    use sqlx::Connection as _;
    let mut conn = sqlx::SqliteConnection::connect_with(&opts).await?;
    let ddls: Vec<String> = sqlx::query_scalar(
        "SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY type, name",
    )
    .fetch_all(&mut conn)
    .await?;
    let _ = conn.close().await;
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for ddl in ddls {
        hasher.update(ddl.as_bytes());
        hasher.update(b"\n");
    }
    Ok(Some(format!("{:x}", hasher.finalize())))
}

pub(crate) async fn registered_packages(
    conn: &mut SqliteConnection,
) -> ApiResult<Vec<super::package_installations::InstalledPackage>> {
    Ok(sqlx::query_as(
        "SELECT * FROM installed_packages WHERE availability!='removed' ORDER BY kind, package_id",
    )
    .fetch_all(conn)
    .await?)
}
pub(crate) async fn write_policy(
    conn: &mut SqliteConnection,
    policy: &UpdatesPolicyV1,
) -> ApiResult<()> {
    upsert_global_option_in_conn(
        conn,
        UPDATES_POLICY_OPTION_KEY,
        &serde_json::to_string(policy)?,
    )
    .await
}
pub(crate) async fn forget_package(
    conn: &mut SqliteConnection,
    kind: &str,
    id: &str,
) -> ApiResult<()> {
    let mut policy = load_updates_policy_in_conn(conn).await?;
    let key = format!("{kind}:{id}");
    if policy.auto_update_packages.contains(&key) {
        policy.auto_update_packages.retain(|k| k != &key);
        write_policy(conn, &policy).await?;
    }
    Ok(())
}
