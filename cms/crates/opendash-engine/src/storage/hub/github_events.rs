use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sqlx::{Row as _, SqlitePool};

use super::github::{
    HubGitHubCandidateRow, MAX_SYNC_ERROR_CHARS, current_source_key_matches,
    extract_source_url, normalize_github_repo_id,
};
use crate::error::{ApiError, ApiResult};

pub async fn record_hub_sync_failure(
    db: &SqlitePool,
    candidate: &HubGitHubCandidateRow,
    expected_source_key: &str,
    err_msg: &str,
    now_rfc3339: &str,
) -> ApiResult<bool> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT version, values_json
           FROM content_entries
          WHERE id = ? AND content_type_key = ? AND trashed_at IS NULL",
    )
    .bind(candidate.entry_id)
    .bind(&candidate.type_key)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((cur_version, values_json)) = row else {
        return Ok(false);
    };
    if cur_version != candidate.version {
        return Ok(false);
    }
    let mut values: BTreeMap<String, Value> =
        serde_json::from_str(&values_json).unwrap_or_default();
    if !current_source_key_matches(&candidate.type_key, &values, expected_source_key) {
        return Ok(false);
    }
    let truncated: String = err_msg.trim().chars().take(MAX_SYNC_ERROR_CHARS).collect();
    values.insert(
        "failed_source_key".to_owned(),
        Value::String(expected_source_key.to_owned()),
    );
    values.insert("sync_status".to_owned(), Value::String("error".to_owned()));
    values.insert("last_sync_error".to_owned(), Value::String(truncated));
    values.insert(
        "last_synced_at".to_owned(),
        Value::String(now_rfc3339.to_owned()),
    );

    let encoded = serde_json::to_string(&values)?;
    let affected = sqlx::query(
        "UPDATE content_entries
            SET values_json = ?, version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ? AND content_type_key = ? AND version = ? AND trashed_at IS NULL",
    )
    .bind(encoded)
    .bind(candidate.entry_id)
    .bind(&candidate.type_key)
    .bind(cur_version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if affected != 1 {
        return Ok(false);
    }
    tx.commit().await?;
    Ok(true)
}

pub async fn apply_github_webhook_event(
    db: &SqlitePool,
    repo_full_name_or_url: &str,
    tag_ref: &str,
    release_zip_url_opt: Option<&str>,
    peer_ip: Option<&str>,
    event_name: &str,
) -> ApiResult<usize> {
    let target_repo_lower = if repo_full_name_or_url.contains("://") {
        normalize_github_repo_id(repo_full_name_or_url)
            .map(|(k, _, _)| k)
            .ok_or_else(|| ApiError::bad_request("Invalid repository URL in webhook payload."))?
    } else {
        let clean = repo_full_name_or_url.trim().trim_matches('/');
        if !clean.contains('/') || clean.split('/').count() != 2 {
            return Err(ApiError::bad_request(
                "Invalid repository full_name in webhook payload.",
            ));
        }
        clean.to_ascii_lowercase()
    };

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let rows = sqlx::query(
        "SELECT id, content_type_key, slug, title, version, values_json
           FROM content_entries
          WHERE content_type_key IN ('cloud_template', 'theme_package', 'plugin_package')
            AND trashed_at IS NULL",
    )
    .fetch_all(&mut *tx)
    .await?;

    let mut matched = BTreeSet::new();
    for row in rows {
        let values_json: String = row.get("values_json");
        let Ok(mut values) = serde_json::from_str::<BTreeMap<String, Value>>(&values_json) else {
            continue;
        };
        let Some(repo_url) = extract_source_url(values.get("source_repo_url")) else {
            continue;
        };
        let Some((entry_repo_lower, _, _)) = normalize_github_repo_id(&repo_url) else {
            continue;
        };
        if entry_repo_lower != target_repo_lower {
            continue;
        }
        let entry_id: i64 = row.get("id");
        let version: i64 = row.get("version");
        let slug: String = row.get("slug");
        values.insert("git_ref".to_owned(), Value::String(tag_ref.to_owned()));
        if let Some(zip_url) = release_zip_url_opt.filter(|s| !s.trim().is_empty()) {
            values.insert(
                "release_zip_url".to_owned(),
                Value::String(zip_url.to_owned()),
            );
        }
        values.insert(
            "failed_source_key".to_owned(),
            Value::String(String::new()),
        );
        values.insert("sync_status".to_owned(), Value::String("idle".to_owned()));
        let encoded = serde_json::to_string(&values)?;
        let affected = sqlx::query(
            "UPDATE content_entries
                SET values_json = ?, version = version + 1,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ? AND version = ? AND trashed_at IS NULL",
        )
        .bind(encoded)
        .bind(entry_id)
        .bind(version)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if affected == 1 {
            matched.insert(slug);
        }
    }
    tx.commit().await?;

    let _ = crate::storage::activity_logs::insert_activity_log(
        db,
        &crate::storage::activity_logs::NewActivityLog {
            actor_type: "system".to_owned(),
            actor_user_id: None,
            actor_label: "github-webhook".to_owned(),
            token_id: None,
            token_prefix: None,
            channel: "system".to_owned(),
            category: "content".to_owned(),
            action: format!("hub.github_webhook.{event_name}"),
            target_type: Some("github_repo".to_owned()),
            target_id: Some(target_repo_lower),
            target_title: Some(tag_ref.to_owned()),
            locale: None,
            outcome: "ok".to_owned(),
            http_status: 200,
            ip_address: peer_ip.map(ToOwned::to_owned),
            meta_json: Some(
                json!({ "updated_entries": matched.len(), "slugs": matched }).to_string(),
            ),
        },
    )
    .await;

    Ok(matched.len())
}
