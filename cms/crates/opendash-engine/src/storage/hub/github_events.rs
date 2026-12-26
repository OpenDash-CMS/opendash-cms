use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sqlx::{Row as _, SqlitePool};

use super::github::{
    HubGitHubCandidateRow, MAX_SYNC_ERROR_CHARS, current_source_key_matches, extract_source_url,
    normalize_github_repo_id_with_loopback,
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

struct RepoEntry {
    id: i64,
    version: i64,
    slug: String,
    values: BTreeMap<String, Value>,
}

fn matches_package_tag_prefix(entry: &RepoEntry, tag_lower: &str) -> bool {
    let mut keys = Vec::with_capacity(2);
    let slug_low = entry.slug.trim().to_ascii_lowercase();
    if !slug_low.is_empty() {
        keys.push(slug_low);
    }
    if let Some(pkg_id) = entry
        .values
        .get("package_id")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        && !keys.contains(&pkg_id)
    {
        keys.push(pkg_id);
    }
    keys.iter().any(|k| {
        tag_lower.starts_with(&format!("{k}-v")) || tag_lower.starts_with(&format!("{k}@"))
    })
}

fn parse_optional_tag_semver(raw: &str) -> Option<opendash_core::updates::SemverVersion> {
    let stripped = raw
        .trim()
        .strip_prefix('v')
        .or_else(|| raw.trim().strip_prefix('V'))
        .unwrap_or_else(|| raw.trim());
    opendash_core::updates::SemverVersion::parse(stripped).ok()
}

pub(crate) fn is_semver_downgrade(current_ref: &str, incoming_ref: &str) -> bool {
    match (
        parse_optional_tag_semver(current_ref),
        parse_optional_tag_semver(incoming_ref),
    ) {
        (Some(cur), Some(inc)) => inc < cur,
        _ => false,
    }
}

pub async fn apply_github_webhook_event(
    db: &SqlitePool,
    repo_full_name_or_url: &str,
    tag_ref: &str,
    release_zip_url_opt: Option<&str>,
    is_branch_push: bool,
    peer_ip: Option<&str>,
    event_name: &str,
    allow_loopback: bool,
) -> ApiResult<usize> {
    let target_repo_lower = if repo_full_name_or_url.contains("://") {
        normalize_github_repo_id_with_loopback(repo_full_name_or_url, allow_loopback)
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

    let mut repo_entries = Vec::new();
    for row in rows {
        let values_json: String = row.get("values_json");
        let Ok(values) = serde_json::from_str::<BTreeMap<String, Value>>(&values_json) else {
            continue;
        };
        let Some(repo_url) = extract_source_url(values.get("source_repo_url")) else {
            continue;
        };
        let Some((entry_repo_lower, _, _)) =
            normalize_github_repo_id_with_loopback(&repo_url, allow_loopback)
        else {
            continue;
        };
        if entry_repo_lower != target_repo_lower {
            continue;
        }
        repo_entries.push(RepoEntry {
            id: row.get("id"),
            version: row.get("version"),
            slug: row.get("slug"),
            values,
        });
    }

    let ref_trimmed = tag_ref.trim();
    let tag_lower = ref_trimmed.to_ascii_lowercase();
    let scoped_prefix_hit = !is_branch_push
        && repo_entries
            .iter()
            .any(|e| matches_package_tag_prefix(e, &tag_lower));

    let mut matched = BTreeSet::new();
    for mut entry in repo_entries {
        if is_branch_push {
            let cur_ref = entry
                .values
                .get("git_ref")
                .and_then(Value::as_str)
                .map(str::trim);
            if cur_ref != Some(ref_trimmed) {
                continue;
            }
            entry
                .values
                .insert("synced_source_key".to_owned(), Value::String(String::new()));
        } else {
            if scoped_prefix_hit && !matches_package_tag_prefix(&entry, &tag_lower) {
                continue;
            }
            if let Some(cur_ref) = entry.values.get("git_ref").and_then(Value::as_str)
                && is_semver_downgrade(cur_ref, ref_trimmed)
            {
                continue;
            }
            entry
                .values
                .insert("git_ref".to_owned(), Value::String(ref_trimmed.to_owned()));
            if let Some(zip_url) = release_zip_url_opt.filter(|s| !s.trim().is_empty()) {
                entry.values.insert(
                    "release_zip_url".to_owned(),
                    Value::String(zip_url.to_owned()),
                );
            }
        }
        entry
            .values
            .insert("failed_source_key".to_owned(), Value::String(String::new()));
        entry
            .values
            .insert("sync_status".to_owned(), Value::String("idle".to_owned()));
        let encoded = serde_json::to_string(&entry.values)?;
        let affected = sqlx::query(
            "UPDATE content_entries
                SET values_json = ?, version = version + 1,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ? AND version = ? AND trashed_at IS NULL",
        )
        .bind(encoded)
        .bind(entry.id)
        .bind(entry.version)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if affected == 1 {
            matched.insert(entry.slug);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_downgrade_blocks_older_tags_only() {
        assert!(is_semver_downgrade("v1.3.0", "v1.2.0"));
        assert!(is_semver_downgrade("1.3.0", "v1.2.9"));
        assert!(is_semver_downgrade("v1.0.0", "v1.0.0-alpha.1"));
        assert!(!is_semver_downgrade("v1.3.0", "v1.4.0"));
        assert!(!is_semver_downgrade("v1.3.0", "v1.3.0"));
        assert!(!is_semver_downgrade("main", "v1.0.0"));
        assert!(!is_semver_downgrade("v1.3.0", "main"));
    }
}
