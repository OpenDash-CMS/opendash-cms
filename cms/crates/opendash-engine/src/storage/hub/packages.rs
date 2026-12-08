use std::collections::BTreeMap;

use opendash_core::{
    content::ContentEntryInput, hub::MAX_HUB_RELEASE_HISTORY, updates::OfficialPackageKind,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{HubPackageUpsertInput, HubPackageUpsertOutcome, require_hub_cpt_declared};
use crate::{auth::SessionContext, error::ApiResult};

fn sanitize_package_slug(package_id: &str) -> String {
    let mut slug = String::with_capacity(package_id.len());
    let mut last_dash = false;
    for ch in package_id.trim().chars() {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            slug.push(c);
            last_dash = false;
        } else if (c == '-' || c == '_') && !slug.is_empty() && !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "package".to_owned()
    } else {
        slug
    }
}

pub async fn upsert_uploaded_package_entry(
    db: &SqlitePool,
    actor: &SessionContext,
    input: HubPackageUpsertInput,
) -> ApiResult<HubPackageUpsertOutcome> {
    let type_key = match input.kind {
        OfficialPackageKind::Theme => "theme_package",
        OfficialPackageKind::Plugin => "plugin_package",
    };
    let schema = require_hub_cpt_declared(db, type_key).await?;
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;
    let base_slug = sanitize_package_slug(&input.package_id);

    let existing: Option<(i64, String, String, i64, String, String)> = sqlx::query_as(
        "SELECT id, slug, title, version, values_json, COALESCE(updated_at, created_at)
           FROM content_entries
          WHERE content_type_key = ?
            AND locale = ?
            AND trashed_at IS NULL
            AND (json_extract(values_json, '$.package_id') = ? OR slug = ?)
          ORDER BY id ASC
          LIMIT 1",
    )
    .bind(type_key)
    .bind(&default_locale)
    .bind(&input.package_id)
    .bind(&base_slug)
    .fetch_optional(db)
    .await?;

    let mut values: BTreeMap<String, Value> = existing
        .as_ref()
        .and_then(|(_, _, _, _, raw, _)| serde_json::from_str(raw).ok())
        .unwrap_or_default();

    let mut archived_previous_version: Option<String> = None;
    if let Some((_, _, _, _, _, updated_at)) = existing.as_ref() {
        let prev_ver = values
            .get("latest_version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned);
        let prev_sha = values
            .get("zip_sha256")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned);
        let prev_digest = values
            .get("content_digest")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned);

        if let (Some(old_ver), Some(old_sha), Some(old_digest)) = (prev_ver, prev_sha, prev_digest)
            && old_ver != input.version
        {
            let old_changelog = values
                .get("changelog_summary")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or_default()
                .to_owned();
            let mut next_history = vec![json!({
                "version": old_ver,
                "content_digest": old_digest,
                "zip_sha256": old_sha,
                "released_at": updated_at,
                "changelog": old_changelog,
            })];
            if let Some(prev_arr) = values.get("release_history").and_then(Value::as_array) {
                for item in prev_arr {
                    let ver = item
                        .get("version")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or_default();
                    if !ver.is_empty() && ver != old_ver && ver != input.version {
                        next_history.push(item.clone());
                        if next_history.len() >= MAX_HUB_RELEASE_HISTORY {
                            break;
                        }
                    }
                }
            }
            values.insert("release_history".to_owned(), Value::Array(next_history));
            archived_previous_version = Some(old_ver);
        }
    }

    values.insert("package_id".to_owned(), Value::String(input.package_id));
    values.insert("latest_version".to_owned(), Value::String(input.version));
    values.insert("zip_sha256".to_owned(), Value::String(input.zip_sha256));
    values.insert("zip_size_bytes".to_owned(), json!(input.zip_size_bytes));
    values.insert(
        "content_digest".to_owned(),
        Value::String(input.content_digest),
    );
    // Clear previous GitHub sync markers so manual ZIP upload takes precedence without getting skipped/overwritten.
    values.remove("synced_source_key");
    values.remove("failed_source_key");
    values.remove("last_sync_error");
    if values.contains_key("sync_status") {
        values.insert("sync_status".to_owned(), Value::String("idle".to_owned()));
    }
    if let Some(min_ver) = input.min_cms_version.filter(|v| !v.trim().is_empty()) {
        values.insert("min_cms_version".to_owned(), Value::String(min_ver));
    }
    if let Some(runtime_kind) = input.runtime_kind {
        values.insert("runtime_kind".to_owned(), Value::String(runtime_kind));
    }
    if existing.is_none()
        && let Some(desc) = input.description.filter(|s| !s.trim().is_empty())
    {
        let short: String = desc.trim().chars().take(320).collect();
        values.insert("excerpt".to_owned(), Value::String(short));
    }

    if let Some((id, existing_slug, existing_title, expected_ver, _, _)) = existing {
        let entry_input = ContentEntryInput {
            title: existing_title,
            slug: existing_slug,
            locale: Some(default_locale),
            values,
            term_ids: None,
        };
        let rec = crate::storage::entries::update_entry(
            db,
            actor,
            type_key,
            &schema,
            id,
            expected_ver,
            &entry_input,
        )
        .await?;
        Ok(HubPackageUpsertOutcome {
            entry_id: rec.id,
            slug: rec.slug,
            created: false,
            archived_previous_version,
        })
    } else {
        let entry_input = ContentEntryInput {
            title: input.title,
            slug: base_slug,
            locale: Some(default_locale),
            values,
            term_ids: None,
        };
        let rec = crate::storage::entries::create_entry(db, actor, type_key, &schema, &entry_input)
            .await?;
        Ok(HubPackageUpsertOutcome {
            entry_id: rec.id,
            slug: rec.slug,
            created: true,
            archived_previous_version: None,
        })
    }
}
