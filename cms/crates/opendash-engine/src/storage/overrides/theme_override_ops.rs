//! Scoped transactional reset of Studio `template_overrides` for a theme.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use crate::error::{ApiError, ApiResult};

const MAX_RESET_TARGET_KEYS: usize = 256;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct ResetThemeOverridesInput {
    #[serde(default)]
    pub confirm: bool,
    #[serde(default)]
    pub target_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResetThemeOverridesResult {
    pub theme_id: String,
    pub deleted_count: u64,
    pub deleted_target_keys: Vec<String>,
}

pub async fn reset_theme_studio_overrides(
    db: &SqlitePool,
    theme_id: &str,
    input: &ResetThemeOverridesInput,
) -> ApiResult<ResetThemeOverridesResult> {
    let trimmed_theme = theme_id.trim();
    if trimmed_theme.is_empty() {
        return Err(ApiError::bad_request("Theme ID cannot be empty."));
    }
    if input.target_keys.len() > MAX_RESET_TARGET_KEYS {
        return Err(ApiError::bad_request(
            "Too many target_keys specified for override reset (max 256).",
        ));
    }
    let mut keys = BTreeSet::new();
    for raw in &input.target_keys {
        let cleaned = raw.trim();
        if cleaned.is_empty() {
            return Err(ApiError::bad_request(
                "Target override key cannot be empty.",
            ));
        }
        keys.insert(cleaned.to_owned());
    }
    if !input.confirm && keys.is_empty() {
        return Err(ApiError::bad_request(
            "Specify confirm: true to clear all Studio overrides or provide non-empty target_keys.",
        ));
    }

    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let tx_result: ApiResult<(u64, Vec<String>)> = async {
        let deleted_target_keys: Vec<String> = if keys.is_empty() {
            sqlx::query_scalar(
                "SELECT canonical_target_key
                   FROM template_overrides
                  WHERE base_theme_scope = ?
                  ORDER BY canonical_target_key ASC",
            )
            .bind(trimmed_theme)
            .fetch_all(&mut *conn)
            .await?
        } else {
            let mut qb = QueryBuilder::<Sqlite>::new(
                "SELECT canonical_target_key FROM template_overrides WHERE base_theme_scope = ",
            );
            qb.push_bind(trimmed_theme);
            qb.push(" AND canonical_target_key IN (");
            let mut sep = qb.separated(", ");
            for key in &keys {
                sep.push_bind(key);
            }
            sep.push_unseparated(") ORDER BY canonical_target_key ASC");
            qb.build_query_scalar().fetch_all(&mut *conn).await?
        };

        // Bulk reset has no fenced source. Require an individual reset if a policy is present.
        let rows:Vec<String>=sqlx::query_scalar("SELECT ast_json FROM template_overrides WHERE base_theme_scope=? AND canonical_target_key IN (SELECT value FROM json_each(?))")
            .bind(trimmed_theme).bind(serde_json::to_string(&deleted_target_keys)?).fetch_all(&mut *conn).await?;
        for raw in rows {
            if raw.contains("edit_policy"){
                let prior=super::layout_payload::decode_layout_for_retention(&raw)?;
                crate::storage::builder::policy_guard::guard(Some(&prior),None,opendash_core::builder::PolicyIntent::Preserve)?;
            }
        }
        let deleted_count = if keys.is_empty() {
            sqlx::query("DELETE FROM template_overrides WHERE base_theme_scope = ?")
                .bind(trimmed_theme)
                .execute(&mut *conn)
                .await?
                .rows_affected()
        } else {
            let mut qb = QueryBuilder::<Sqlite>::new(
                "DELETE FROM template_overrides WHERE base_theme_scope = ",
            );
            qb.push_bind(trimmed_theme);
            qb.push(" AND canonical_target_key IN (");
            let mut sep = qb.separated(", ");
            for key in &keys {
                sep.push_bind(key);
            }
            sep.push_unseparated(")");
            qb.build().execute(&mut *conn).await?.rows_affected()
        };

        Box::pin(crate::storage::theme::source_media::replay(&mut conn)).await?;
        Ok((deleted_count, deleted_target_keys))
    }
    .await;

    let (deleted_count, deleted_target_keys) = match tx_result {
        Ok(res) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            res
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    };
    drop(conn);

    if deleted_count > 0 {
        crate::cache::SiteCacheEpoch::global().bump();
        crate::page::BlockTemplateCache::global().clear();
    }

    Ok(ResetThemeOverridesResult {
        theme_id: trimmed_theme.to_owned(),
        deleted_count,
        deleted_target_keys,
    })
}
