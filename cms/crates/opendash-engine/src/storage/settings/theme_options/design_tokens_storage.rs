use std::path::Path;

use opendash_core::theme::ThemeDesignTokens;
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

const ACTIVE_DESIGN_TOKENS_KEY: &str = "_design_tokens_override";
const THEME_DESIGN_TOKENS_PREFIX: &str = "_design_tokens_theme:";

pub fn theme_design_tokens_option_key(theme_id: &str) -> String {
    format!("{THEME_DESIGN_TOKENS_PREFIX}{theme_id}")
}

#[derive(Debug, Clone)]
pub enum DesignTokensOverrideOutcome {
    Saved {
        version: i64,
        tokens: ThemeDesignTokens,
    },
    Stale,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminDesignTokensSnapshot {
    pub version: i64,
    pub theme_id: Option<String>,
    pub override_tokens: ThemeDesignTokens,
    pub base_tokens: ThemeDesignTokens,
    pub effective_tokens: ThemeDesignTokens,
    pub theme_file_writable: bool,
}

async fn active_theme_id_in_conn(conn: &mut SqliteConnection) -> ApiResult<Option<String>> {
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
        && let Some(id) = dev.dev_theme_id()
    {
        return Ok(Some(id.to_owned()));
    }
    Ok(crate::storage::theme::active_selection_on_connection(conn)
        .await?
        .theme_id)
}

async fn read_tokens_key_in_conn(
    conn: &mut SqliteConnection,
    option_key: &str,
) -> ApiResult<Option<ThemeDesignTokens>> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
            .bind(option_key)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(raw
        .and_then(|s| serde_json::from_str::<ThemeDesignTokens>(&s).ok())
        .filter(|t| t.validate().is_ok() && !t.is_empty()))
}

async fn write_tokens_key_in_conn(
    conn: &mut SqliteConnection,
    option_key: &str,
    tokens: Option<&ThemeDesignTokens>,
) -> ApiResult<()> {
    match tokens.filter(|t| !t.is_empty()) {
        None => {
            sqlx::query("DELETE FROM site_global_option_values WHERE option_key = ?")
                .bind(option_key)
                .execute(&mut *conn)
                .await?;
        }
        Some(value) => {
            let v_json = serde_json::to_string(value)?;
            sqlx::query(
                "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
                 VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                 ON CONFLICT(option_key) DO UPDATE SET
                     value_json = excluded.value_json,
                     updated_at = excluded.updated_at",
            )
            .bind(option_key)
            .bind(v_json)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

async fn bump_global_option_version_in_conn(conn: &mut SqliteConnection) -> ApiResult<()> {
    let updated = sqlx::query(
        "UPDATE site_global_option_version
         SET version = version + 1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = 1",
    )
    .execute(&mut *conn)
    .await?;
    if updated.rows_affected() == 0 {
        sqlx::query("INSERT INTO site_global_option_version (id, version) VALUES (1, 2)")
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

pub async fn get_design_tokens_override(db: &SqlitePool) -> ApiResult<(i64, ThemeDesignTokens)> {
    let version: i64 =
        sqlx::query_scalar("SELECT version FROM site_global_option_version WHERE id = 1")
            .fetch_optional(db)
            .await?
            .unwrap_or(1);
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
            .bind(ACTIVE_DESIGN_TOKENS_KEY)
            .fetch_optional(db)
            .await?;
    let tokens = raw
        .and_then(|s| serde_json::from_str::<ThemeDesignTokens>(&s).ok())
        .unwrap_or_default();
    Ok((version, tokens))
}

pub async fn get_admin_design_tokens_snapshot(
    db: &SqlitePool,
    themes_root: &Path,
    is_safe_mode: bool,
) -> ApiResult<AdminDesignTokensSnapshot> {
    let (version, override_tokens) = get_design_tokens_override(db).await?;
    let active = crate::storage::theme::load_render_theme(db, themes_root).await?;
    let theme_id = active.as_ref().map(|a| a.manifest.theme_id.clone());
    let base_tokens = active
        .as_ref()
        .and_then(|a| a.manifest.design_tokens.clone())
        .unwrap_or_default();
    let effective_tokens = if override_tokens.is_empty() {
        base_tokens.clone()
    } else {
        base_tokens.merge(&override_tokens)
    };
    let theme_file_writable = match theme_id.as_deref() {
        Some(tid) => {
            crate::storage::theme::resolve_editable_theme(db, themes_root, tid, is_safe_mode)
                .await
                .is_ok_and(|resolved| {
                    resolved.editable
                        && resolved
                            .theme_dir
                            .as_ref()
                            .is_some_and(|dir| dir.join("theme.json").is_file())
                })
        }
        None => false,
    };
    Ok(AdminDesignTokensSnapshot {
        version,
        theme_id,
        override_tokens,
        base_tokens,
        effective_tokens,
        theme_file_writable,
    })
}

/// Preserves the outgoing theme's active design token override under `_design_tokens_theme:<old_id>`
/// and loads `_design_tokens_theme:<new_id>` into `_design_tokens_override` on theme switches.
pub(in crate::storage) async fn swap_design_tokens_for_activated_theme_in_conn(
    conn: &mut SqliteConnection,
    old_theme_id: Option<&str>,
    new_theme_id: &str,
) -> ApiResult<()> {
    if old_theme_id == Some(new_theme_id) {
        return Ok(());
    }
    if let Some(old) = old_theme_id.filter(|id| !id.is_empty()) {
        let current = read_tokens_key_in_conn(conn, ACTIVE_DESIGN_TOKENS_KEY).await?;
        write_tokens_key_in_conn(conn, &theme_design_tokens_option_key(old), current.as_ref())
            .await?;
    }
    let next = if new_theme_id.is_empty() {
        None
    } else {
        read_tokens_key_in_conn(conn, &theme_design_tokens_option_key(new_theme_id)).await?
    };
    write_tokens_key_in_conn(conn, ACTIVE_DESIGN_TOKENS_KEY, next.as_ref()).await?;
    bump_global_option_version_in_conn(conn).await?;
    Ok(())
}

pub async fn put_design_tokens_override(
    db: &SqlitePool,
    expected_version: i64,
    raw_tokens: serde_json::Value,
) -> ApiResult<DesignTokensOverrideOutcome> {
    let parsed: ThemeDesignTokens =
        serde_json::from_value(raw_tokens).map_err(|err| ApiError::bad_request(err.to_string()))?;
    parsed.validate().map_err(ApiError::bad_request)?;

    let mut tx = db.begin().await?;
    let current_ver: Option<i64> =
        sqlx::query_scalar("SELECT version FROM site_global_option_version WHERE id = 1")
            .fetch_optional(&mut *tx)
            .await?;
    let next_ver = match current_ver {
        None => {
            if expected_version != 1 {
                return Ok(DesignTokensOverrideOutcome::Stale);
            }
            sqlx::query("INSERT INTO site_global_option_version (id, version) VALUES (1, 2)")
                .execute(&mut *tx)
                .await?;
            2
        }
        Some(ver) => {
            if ver != expected_version {
                return Ok(DesignTokensOverrideOutcome::Stale);
            }
            let res = sqlx::query(
                "UPDATE site_global_option_version
                 SET version = version + 1,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = 1 AND version = ?",
            )
            .bind(expected_version)
            .execute(&mut *tx)
            .await?;
            if res.rows_affected() != 1 {
                return Ok(DesignTokensOverrideOutcome::Stale);
            }
            ver + 1
        }
    };

    // Validate only changes to the new typed key. Older sites can keep
    // unrelated overrides and remove or repair this key independently.
    if let Some(value) = parsed.invalid_card_gap() {
        let previous: Option<String> = sqlx::query_scalar(
            "SELECT value_json FROM site_global_option_values WHERE option_key = ?",
        )
        .bind(ACTIVE_DESIGN_TOKENS_KEY)
        .fetch_optional(&mut *tx)
        .await?;
        let old = previous.and_then(|raw| serde_json::from_str::<ThemeDesignTokens>(&raw).ok());
        if old.as_ref().and_then(|tokens| tokens.invalid_card_gap()) != Some(value) {
            return Err(ApiError::bad_request(
                "spacing.card-gap requires a non-negative CSS length or zero",
            ));
        }
    }

    let persisted = (!parsed.is_empty()).then_some(&parsed);
    write_tokens_key_in_conn(&mut tx, ACTIVE_DESIGN_TOKENS_KEY, persisted).await?;
    if let Some(active_id) = active_theme_id_in_conn(&mut tx).await?
        && !active_id.is_empty()
    {
        write_tokens_key_in_conn(
            &mut tx,
            &theme_design_tokens_option_key(&active_id),
            persisted,
        )
        .await?;
    }

    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(DesignTokensOverrideOutcome::Saved {
        version: next_ver,
        tokens: parsed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn theme_switch_isolates_design_tokens_overrides() {
        let dir = std::env::temp_dir().join(format!(
            "opendash-design-tokens-swap-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = crate::storage::init_db(&dir.join("test.sqlite"))
            .await
            .unwrap();

        for (tid, rev) in [("theme-a", "rev-a"), ("theme-b", "rev-b")] {
            sqlx::query(
                "INSERT OR IGNORE INTO theme_packages (theme_id, display_name, source_format)
                 VALUES (?, ?, 'v1')",
            )
            .bind(tid)
            .bind(tid)
            .execute(&db)
            .await
            .unwrap();
            let manifest = serde_json::json!({
                "manifest_version": 1,
                "theme_id": tid,
                "name": tid,
                "version": "1.0.0",
                "templates": [{ "kind": "index", "file": "index.html" }]
            })
            .to_string();
            sqlx::query(
                "INSERT OR IGNORE INTO theme_revisions
                 (revision_id, theme_id, version, revision_digest, source_format, manifest_json, file_digests_json, provenance_json)
                 VALUES (?, ?, '1.0.0', ?, 'v1', ?, '{}', '{}')",
            )
            .bind(rev)
            .bind(tid)
            .bind(format!("dig-{tid}"))
            .bind(&manifest)
            .execute(&db)
            .await
            .unwrap();
        }
        sqlx::query(
            "UPDATE theme_active_selection SET theme_id = 'theme-a', revision_id = 'rev-a' WHERE id = 1",
        )
        .execute(&db)
        .await
        .unwrap();

        let (v0, _) = get_design_tokens_override(&db).await.unwrap();
        let out_a = put_design_tokens_override(
            &db,
            v0,
            serde_json::json!({ "colors": { "primary": "#112233" } }),
        )
        .await
        .unwrap();
        let DesignTokensOverrideOutcome::Saved { version: v1, .. } = out_a else {
            panic!("expected saved tokens for theme-a");
        };

        let mut tx = db.begin().await.unwrap();
        swap_design_tokens_for_activated_theme_in_conn(&mut tx, Some("theme-a"), "theme-b")
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let (v2, b_empty) = get_design_tokens_override(&db).await.unwrap();
        assert!(v2 > v1);
        assert!(b_empty.is_empty());

        let out_b = put_design_tokens_override(
            &db,
            v2,
            serde_json::json!({ "colors": { "primary": "#445566" } }),
        )
        .await
        .unwrap();
        assert!(matches!(out_b, DesignTokensOverrideOutcome::Saved { .. }));

        let mut tx = db.begin().await.unwrap();
        swap_design_tokens_for_activated_theme_in_conn(&mut tx, Some("theme-b"), "theme-a")
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let (_, restored_a) = get_design_tokens_override(&db).await.unwrap();
        assert_eq!(
            restored_a.colors.get("primary").map(String::as_str),
            Some("#112233")
        );

        let mut tx = db.begin().await.unwrap();
        swap_design_tokens_for_activated_theme_in_conn(&mut tx, Some("theme-a"), "theme-b")
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let (v3, restored_b) = get_design_tokens_override(&db).await.unwrap();
        assert_eq!(
            restored_b.colors.get("primary").map(String::as_str),
            Some("#445566")
        );

        let cleared = put_design_tokens_override(&db, v3, serde_json::json!({}))
            .await
            .unwrap();
        assert!(matches!(cleared, DesignTokensOverrideOutcome::Saved { .. }));

        let mut tx = db.begin().await.unwrap();
        swap_design_tokens_for_activated_theme_in_conn(&mut tx, Some("theme-b"), "theme-a")
            .await
            .unwrap();
        swap_design_tokens_for_activated_theme_in_conn(&mut tx, Some("theme-a"), "theme-b")
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let (_, after_clear_b) = get_design_tokens_override(&db).await.unwrap();
        assert!(after_clear_b.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
