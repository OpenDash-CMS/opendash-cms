//! Private site setting. Only the performance endpoint owns this key.
use crate::{
    error::{ApiError, ApiResult},
    page_cache::policy::Policy,
};
use sqlx::{SqliteConnection, SqlitePool};
const KEY: &str = "_full_page_cache_v1";
pub fn unavailable() -> ApiError {
    ApiError::service_unavailable("performance.config_unavailable")
}
pub(super) async fn read(conn: &mut SqliteConnection) -> ApiResult<Policy> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key=?")
            .bind(KEY)
            .fetch_optional(conn)
            .await?;
    let Some(raw) = raw else {
        return Ok(Policy::default());
    };
    let json: serde_json::Value = serde_json::from_str(&raw).map_err(|_| unavailable())?;
    if json.get("enabled").is_some_and(|v| !v.is_boolean()) {
        return Err(unavailable());
    }
    let p: Policy = serde_json::from_str(&raw).map_err(|_| unavailable())?;
    if !p.valid() || p.revision == 0 {
        return Err(unavailable());
    }
    Ok(p)
}
pub async fn load(db: &SqlitePool) -> ApiResult<Policy> {
    let mut conn = db.acquire().await?;
    read(&mut conn).await
}
pub async fn enabled_count(db: &SqlitePool) -> ApiResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM plugins WHERE enabled=1")
            .fetch_one(db)
            .await?,
    )
}
#[derive(serde::Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Change {
    Cache { cache: CacheInput },
    Toggle { enabled: bool },
    Limits { ttl_seconds: u64, max_mib: usize },
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CacheInput {
    ttl_seconds: u64,
    max_mib: usize,
    enabled: Option<bool>,
    reset_enabled: Option<bool>,
}
pub async fn save(
    db: &SqlitePool,
    expected: u64,
    change: Change,
    cache: &crate::page_cache::FullPageCache,
) -> ApiResult<(Policy, Policy)> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let (before, p) = stage(&mut tx, expected, change, cache).await?;
    if before == p {
        return Ok((before, p));
    }
    cache.committing();
    if let Err(error) = tx.commit().await {
        cache.install(load(db).await.ok());
        return Err(error.into());
    }
    cache.install(Some(p));
    Ok((before, p))
}
pub(super) async fn stage(
    tx: &mut SqliteConnection,
    expected: u64,
    change: Change,
    cache: &crate::page_cache::FullPageCache,
) -> ApiResult<(Policy, Policy)> {
    let before = match read(tx).await {
        Ok(p) => p,
        Err(_) => {
            cache.install(None);
            return Err(unavailable());
        }
    };
    if before.revision != expected {
        return Err(ApiError::precondition_failed(
            "Performance settings changed.",
        ));
    }
    let mut p = before;
    match change {
        Change::Cache { cache: c } => {
            match (c.enabled, c.reset_enabled) {
                (Some(v), None) => p.enabled = Some(v),
                (None, Some(true)) => p.enabled = None,
                (None, None) => (),
                _ => return Err(ApiError::bad_request("Invalid cache settings.")),
            }
            p.ttl_seconds = c.ttl_seconds;
            p.max_mib = c.max_mib;
        }
        Change::Toggle { enabled } => p.enabled = Some(enabled),
        Change::Limits {
            ttl_seconds,
            max_mib,
        } => {
            p.ttl_seconds = ttl_seconds;
            p.max_mib = max_mib
        }
    }
    if !p.valid() {
        return Err(ApiError::bad_request("Invalid cache limits."));
    }
    if before == p {
        return Ok((before, p));
    }
    p.revision = p.revision.checked_add(1).ok_or_else(unavailable)?;
    sqlx::query("INSERT INTO site_global_option_values(option_key,value_json,updated_at) VALUES(?,?,datetime('now')) ON CONFLICT(option_key) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at").bind(KEY).bind(serde_json::to_string(&p)?).execute(&mut *tx).await?;
    Ok((before, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page_cache::FullPageCache;
    #[tokio::test]
    async fn limits_do_not_pin_environment_and_writes_compare_revisions() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE site_global_option_values(option_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at TEXT)").execute(&db).await.unwrap();
        let cache = FullPageCache::new(true);
        assert_eq!(load(&db).await.unwrap(), Policy::default());
        for raw in [
            r#"{"enabled":1}"#,
            r#"{"enabled":null}"#,
            r#"{"enabled":true,"ttl_seconds":30}"#,
            r#"{"ttl_seconds":1.5,"max_mib":2}"#,
        ] {
            assert!(serde_json::from_str::<Change>(raw).is_err())
        }
        for (ttl_seconds, max_mib) in [(0, 1), (61, 32), (1, 0), (60, 33)] {
            assert_eq!(
                save(
                    &db,
                    0,
                    Change::Limits {
                        ttl_seconds,
                        max_mib
                    },
                    &cache
                )
                .await
                .unwrap_err()
                .0,
                axum::http::StatusCode::BAD_REQUEST
            );
        }
        let (_, limits) = save(
            &db,
            0,
            Change::Limits {
                ttl_seconds: 1,
                max_mib: 1,
            },
            &cache,
        )
        .await
        .unwrap();
        assert_eq!(limits.enabled, None);
        assert!(cache.status().is_ok());
        assert_eq!(
            save(&db, 0, Change::Toggle { enabled: false }, &cache)
                .await
                .unwrap_err()
                .0,
            axum::http::StatusCode::PRECONDITION_FAILED
        );
        let (_, saved) = save(&db, 1, Change::Toggle { enabled: false }, &cache)
            .await
            .unwrap();
        assert_eq!(saved.revision, 2);
        assert_eq!(load(&db).await.unwrap(), saved);
        let restarted = FullPageCache::new(true);
        restarted.install(Some(saved));
        assert!(!restarted.stats().enabled);
        sqlx::query("UPDATE site_global_option_values SET value_json='{}'")
            .execute(&db)
            .await
            .unwrap();
        assert!(load(&db).await.is_err());
        assert!(
            save(&db, 2, Change::Toggle { enabled: true }, &cache)
                .await
                .is_err()
        );
        assert!(!cache.writable());
    }
}
