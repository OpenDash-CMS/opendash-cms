use std::collections::{BTreeMap, BTreeSet};

use opendash_core::{
    hub::{
        HUB_PUBLISHER_OPTION_KEY, HubPublishedCountsDto, HubPublisherStateV1, valid_sha256_lower,
    },
    updates::OfficialPackageKind,
};
use serde_json::Value;
use sqlx::{Row as _, SqlitePool};

use super::{HubCoreReleaseFeedRow, HubPackageFeedRow, HubUpdatesFeedSnapshot};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    storage::media::MediaAsset,
};

pub async fn load_active_theme_id(db: &SqlitePool) -> ApiResult<Option<String>> {
    let id: Option<Option<String>> = sqlx::query_scalar(
        "SELECT COALESCE(
            a.theme_id,
            (SELECT r.theme_id FROM runtime_theme_revisions r WHERE r.revision_id = a.revision_id)
        )
         FROM theme_active_selection a
         WHERE a.id = 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(id.flatten())
}

pub async fn has_all_active_hub_cpts(db: &SqlitePool) -> ApiResult<bool> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT key)
         FROM content_types
         WHERE key IN ('cloud_template', 'theme_package', 'plugin_package', 'core_release')
           AND provider_status = 'active'
           AND declaration_state = 'declared'
           AND owner_kind != 'user'",
    )
    .fetch_one(db)
    .await?;
    Ok(count == 4)
}

pub async fn load_hub_publisher_state(db: &SqlitePool) -> ApiResult<HubPublisherStateV1> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
            .bind(HUB_PUBLISHER_OPTION_KEY)
            .fetch_optional(db)
            .await?;
    let Some(json) = raw else {
        return Ok(HubPublisherStateV1::default());
    };
    Ok(serde_json::from_str(&json).unwrap_or_default())
}

pub async fn save_hub_publisher_state(
    db: &SqlitePool,
    state: &HubPublisherStateV1,
) -> ApiResult<()> {
    let json = serde_json::to_string(state)?;
    sqlx::query(
        "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
         VALUES (?, ?, datetime('now'))
         ON CONFLICT(option_key) DO UPDATE SET
           value_json = excluded.value_json,
           updated_at = excluded.updated_at",
    )
    .bind(HUB_PUBLISHER_OPTION_KEY)
    .bind(json)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn record_hub_activity(
    db: &SqlitePool,
    actor: &SessionContext,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<&str>,
    target_title: Option<&str>,
    meta: Option<Value>,
) -> ApiResult<()> {
    let meta_json = meta.map(|v| v.to_string());
    crate::storage::activity_logs::insert_activity_log(
        db,
        &crate::storage::activity_logs::NewActivityLog {
            actor_type: "user".to_owned(),
            actor_user_id: Some(actor.user.id),
            actor_label: actor.user.username.clone(),
            token_id: None,
            token_prefix: None,
            channel: "admin_ui".to_owned(),
            category: "hub".to_owned(),
            action: action.to_owned(),
            target_type: target_type.map(ToOwned::to_owned),
            target_id: target_id.map(ToOwned::to_owned),
            target_title: target_title.map(ToOwned::to_owned),
            locale: None,
            outcome: "success".to_owned(),
            http_status: 200,
            ip_address: None,
            meta_json,
        },
    )
    .await
}

pub async fn load_published_hub_counts(db: &SqlitePool) -> ApiResult<HubPublishedCountsDto> {
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;
    let rows = sqlx::query(
        "SELECT content_type_key, COUNT(*) AS cnt
           FROM content_entries
          WHERE locale = ?
            AND publication_status = 'published'
            AND trashed_at IS NULL
            AND content_type_key IN ('cloud_template', 'theme_package', 'plugin_package', 'core_release')
          GROUP BY content_type_key",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;
    let mut counts = HubPublishedCountsDto::default();
    for row in rows {
        let key: String = row.get("content_type_key");
        let cnt = usize::try_from(row.get::<i64, _>("cnt").max(0)).unwrap_or(0);
        match key.as_str() {
            "cloud_template" => counts.cloud_templates = cnt,
            "theme_package" => counts.theme_packages = cnt,
            "plugin_package" => counts.plugin_packages = cnt,
            "core_release" => counts.core_releases = cnt,
            _ => {}
        }
    }
    Ok(counts)
}

pub async fn load_referenced_vault_sha256s(
    db: &SqlitePool,
) -> ApiResult<BTreeSet<(OfficialPackageKind, String)>> {
    let rows = sqlx::query(
        "SELECT content_type_key, values_json
           FROM content_entries
          WHERE content_type_key IN ('theme_package', 'plugin_package')",
    )
    .fetch_all(db)
    .await?;
    let mut refs = BTreeSet::new();
    for row in rows {
        let type_key: String = row.get("content_type_key");
        let kind = match type_key.as_str() {
            "theme_package" => OfficialPackageKind::Theme,
            "plugin_package" => OfficialPackageKind::Plugin,
            _ => continue,
        };
        let values_json: String = row.get("values_json");
        let Ok(values) = serde_json::from_str::<BTreeMap<String, Value>>(&values_json) else {
            continue;
        };
        if let Some(sha) = values.get("zip_sha256").and_then(Value::as_str) {
            let trimmed = sha.trim();
            if valid_sha256_lower(trimmed) {
                refs.insert((kind, trimmed.to_owned()));
            }
        }
        if let Some(history) = values.get("release_history").and_then(Value::as_array) {
            for item in history {
                if let Some(sha) = item.get("zip_sha256").and_then(Value::as_str) {
                    let trimmed = sha.trim();
                    if valid_sha256_lower(trimmed) {
                        refs.insert((kind, trimmed.to_owned()));
                    }
                }
            }
        }
    }
    Ok(refs)
}

pub async fn load_published_updates_inputs(db: &SqlitePool) -> ApiResult<HubUpdatesFeedSnapshot> {
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;
    let core_rows = sqlx::query(
        "SELECT id, slug, title, values_json, COALESCE(published_at, updated_at) AS released_at
           FROM content_entries
          WHERE content_type_key = 'core_release'
            AND locale = ?
            AND publication_status = 'published'
            AND trashed_at IS NULL
          ORDER BY menu_order ASC, id DESC",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;

    let mut cores = Vec::with_capacity(core_rows.len());
    for row in core_rows {
        let entry_id: i64 = row.get("id");
        let slug: String = row.get("slug");
        let values_json: String = row.get("values_json");
        let released_at: Option<String> = row.get("released_at");
        let values: BTreeMap<String, Value> =
            serde_json::from_str(&values_json).unwrap_or_default();
        let version = values
            .get("release_version")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        if version.is_empty() {
            continue;
        }
        let security_advisory = values
            .get("security_advisory")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let release_url = values
            .get("release_url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                let tag = opendash_core::updates::format_release_tag(&version);
                format!("https://github.com/OpenDash-CMS/opendash-cms/releases/tag/{tag}")
            });
        let changelog_highlights = values
            .get("changelog_highlights")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        item.get("highlight")
                            .and_then(Value::as_str)
                            .or_else(|| item.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToOwned::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        cores.push(HubCoreReleaseFeedRow {
            entry_id,
            slug,
            version,
            security_advisory,
            release_url,
            changelog_highlights,
            released_at,
        });
    }

    let pkg_rows = sqlx::query(
        "SELECT id, content_type_key, slug, title, values_json, COALESCE(published_at, updated_at) AS released_at
           FROM content_entries
          WHERE content_type_key IN ('theme_package', 'plugin_package')
            AND locale = ?
            AND publication_status = 'published'
            AND trashed_at IS NULL
          ORDER BY menu_order ASC, id ASC",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;

    let mut packages = Vec::with_capacity(pkg_rows.len());
    for row in pkg_rows {
        let type_key: String = row.get("content_type_key");
        let kind = match type_key.as_str() {
            "theme_package" => OfficialPackageKind::Theme,
            "plugin_package" => OfficialPackageKind::Plugin,
            _ => continue,
        };
        let entry_id: i64 = row.get("id");
        let slug: String = row.get("slug");
        let name: String = row.get("title");
        let values_json: String = row.get("values_json");
        let released_at: Option<String> = row.get("released_at");
        let values: BTreeMap<String, Value> =
            serde_json::from_str(&values_json).unwrap_or_default();

        let package_id = values
            .get("package_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&slug)
            .to_owned();
        let version = values
            .get("latest_version")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        let zip_sha256 = values
            .get("zip_sha256")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        let zip_size_bytes = values
            .get("zip_size_bytes")
            .and_then(|v| v.as_u64().or_else(|| v.as_i64().map(|n| n.max(0) as u64)))
            .unwrap_or(0);
        let content_digest = values
            .get("content_digest")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        let min_cms_version = values
            .get("min_cms_version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let security_advisory = values
            .get("security_advisory")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let changelog_summary = values
            .get("changelog_summary")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let release_url = values
            .get("source_repo_url")
            .and_then(|v| v.get("url").and_then(Value::as_str).or_else(|| v.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let mut known_version_digests = BTreeMap::new();
        if !version.is_empty() && !content_digest.is_empty() {
            known_version_digests.insert(version.clone(), content_digest.clone());
        }
        if let Some(history) = values.get("release_history").and_then(Value::as_array) {
            for item in history {
                if let (Some(ver), Some(dig)) = (
                    item.get("version").and_then(Value::as_str),
                    item.get("content_digest").and_then(Value::as_str),
                ) {
                    let ver = ver.trim();
                    let dig = dig.trim();
                    if !ver.is_empty() && !dig.is_empty() {
                        known_version_digests.insert(ver.to_owned(), dig.to_owned());
                    }
                }
            }
        }

        packages.push(HubPackageFeedRow {
            kind,
            entry_id,
            slug,
            name,
            package_id,
            version,
            min_cms_version,
            security_advisory,
            changelog_summary,
            release_url,
            zip_sha256,
            zip_size_bytes,
            content_digest,
            released_at,
            known_version_digests,
        });
    }

    Ok(HubUpdatesFeedSnapshot { cores, packages })
}

pub async fn find_active_image_by_id(
    db: &SqlitePool,
    media_id: &str,
) -> ApiResult<Option<MediaAsset>> {
    sqlx::query_as::<_, MediaAsset>(
        "SELECT *, id, COALESCE(content_sha256, id) AS content_sha256, kind, filename, title, alt_text, metadata_version, mime_type,
                extension, byte_size, width, height, thumb_width, thumb_height, duration_ms,
                video_codec, audio_codec, lifecycle_state, generation, version,
                variants_ready_version, created_at, COALESCE(updated_at, created_at) AS updated_at
           FROM media_assets
          WHERE id = ? AND lifecycle_state = 'active' AND kind = 'image'
          LIMIT 1",
    )
    .bind(media_id)
    .fetch_optional(db)
    .await
    .map_err(Into::into)
}

pub async fn find_active_image_by_sha256(
    db: &SqlitePool,
    content_sha256: &str,
) -> ApiResult<Option<String>> {
    sqlx::query_scalar(
        "SELECT id
           FROM media_assets
          WHERE content_sha256 = ? AND lifecycle_state = 'active' AND kind = 'image'
          LIMIT 1",
    )
    .bind(content_sha256)
    .fetch_optional(db)
    .await
    .map_err(Into::into)
}

pub async fn require_hub_cpt_declared(
    db: &SqlitePool,
    type_key: &str,
) -> ApiResult<opendash_core::content::ContentTypeDefinition> {
    crate::storage::content::load_content_type_definition(db, type_key)
        .await?
        .ok_or_else(|| {
            ApiError::unprocessable(format!(
                "Active theme does not declare required CPT '{type_key}'."
            ))
        })
}
