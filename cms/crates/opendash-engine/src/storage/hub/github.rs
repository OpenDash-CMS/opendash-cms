use std::collections::BTreeMap;

use opendash_core::{
    content::FieldRole,
    hub::HubSyncEntrySummaryDto,
    updates::OfficialPackageKind,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Row as _, SqlitePool};

use super::templates::ensure_hub_term_id;
use crate::{
    auth::{AuthMethod, AuthUser, Role, SessionContext},
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    storage::hub::HubTemplateImportDraftInput,
};

pub(super) const MAX_SYNC_ERROR_CHARS: usize = 500;
const MAX_RELEASE_HISTORY_ITEMS: usize = 32;

#[derive(Debug, Clone)]
pub struct HubGitHubCandidateRow {
    pub entry_id: i64,
    pub type_key: String,
    pub slug: String,
    pub title: String,
    pub locale: String,
    pub version: i64,
    pub publication_status: String,
    pub source_repo_url: String,
    pub repo_subpath: Option<String>,
    pub git_ref: Option<String>,
    pub release_zip_url: Option<String>,
    pub synced_source_key: Option<String>,
    pub failed_source_key: Option<String>,
    pub expected_source_key: String,
    pub existing_zip_sha256: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HubSyncedPackageCommit {
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub version: String,
    pub min_cms_version: Option<String>,
    pub runtime_kind: Option<String>,
    pub zip_sha256: String,
    pub zip_size_bytes: u64,
    pub content_digest: String,
    pub now_rfc3339: String,
}

pub fn extract_source_url(val: Option<&Value>) -> Option<String> {
    let raw = match val? {
        Value::String(s) => s.trim(),
        Value::Object(map) => map.get("url").and_then(Value::as_str)?.trim(),
        _ => return None,
    };
    (!raw.is_empty()).then(|| raw.to_owned())
}

pub fn extract_clean_text(val: Option<&Value>) -> Option<String> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

pub fn compute_source_key(
    type_key: &str,
    source_repo_url: Option<&str>,
    repo_subpath: Option<&str>,
    git_ref: Option<&str>,
    release_zip_url: Option<&str>,
) -> Option<String> {
    let repo = source_repo_url.map(str::trim).filter(|s| !s.is_empty())?;
    let ref_str = git_ref.map(str::trim).unwrap_or("");
    let zip_url = release_zip_url.map(str::trim).unwrap_or("");
    if ref_str.is_empty() && zip_url.is_empty() {
        return None;
    }
    let subpath = repo_subpath.map(str::trim).unwrap_or("");
    let mut hasher = Sha256::new();
    for part in [type_key, repo, subpath, ref_str, zip_url] {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    Some(format!("{:x}", hasher.finalize()))
}

pub fn normalize_github_repo_id(raw: &str) -> Option<(String, String, String)> {
    let trimmed = raw.trim().trim_end_matches('/');
    let url = url::Url::parse(trimmed).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    let loopback = matches!(host.as_str(), "127.0.0.1" | "localhost");
    let allowed = (url.scheme() == "https" && host == "github.com")
        || (cfg!(debug_assertions) && url.scheme() == "http" && loopback);
    if !allowed {
        return None;
    }
    let mut segs = url.path_segments()?.filter(|s| !s.is_empty());
    let owner = segs.next()?.trim();
    let repo_raw = segs.next()?.trim();
    if segs.next().is_some() {
        return None;
    }
    let repo = repo_raw.strip_suffix(".git").unwrap_or(repo_raw);
    let valid_seg = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !valid_seg(owner) || !valid_seg(repo) {
        return None;
    }
    let full_lower = format!("{}/{}", owner.to_ascii_lowercase(), repo.to_ascii_lowercase());
    Some((full_lower, owner.to_owned(), repo.to_owned()))
}

pub async fn load_system_admin_context(db: &SqlitePool) -> ApiResult<Option<SessionContext>> {
    let row: Option<(i64, String, Option<String>)> = sqlx::query_as(
        "SELECT id, username, email
           FROM users
          WHERE role = 'admin'
          ORDER BY id ASC
          LIMIT 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(id, username, email)| SessionContext {
        user: AuthUser {
            id,
            username,
            role: Role::Admin,
            email,
            totp_enabled: false,
            hub_mode_enabled: true,
        },
        session_id: "hub-system".to_owned(),
        mfa_setup_only: false,
        csrf_token: String::new(),
        token_hash: String::new(),
        auth_method: AuthMethod::BearerToken,
        token_id: None,
        token_prefix: None,
        bearer_scopes: None,
    }))
}

pub async fn list_hub_github_candidates(db: &SqlitePool) -> ApiResult<Vec<HubGitHubCandidateRow>> {
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;
    let rows = sqlx::query(
        "SELECT id, content_type_key, slug, title, locale, version, publication_status, values_json
           FROM content_entries
          WHERE content_type_key IN ('cloud_template', 'theme_package', 'plugin_package')
            AND locale = ?
            AND trashed_at IS NULL
          ORDER BY id ASC",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;

    let mut out = Vec::new();
    for row in rows {
        let values_json: String = row.get("values_json");
        let Ok(values) = serde_json::from_str::<BTreeMap<String, Value>>(&values_json) else {
            continue;
        };
        let type_key: String = row.get("content_type_key");
        let Some(source_repo_url) = extract_source_url(values.get("source_repo_url")) else {
            continue;
        };
        let repo_subpath = extract_clean_text(values.get("repo_subpath"));
        let git_ref = extract_clean_text(values.get("git_ref"));
        let release_zip_url = extract_clean_text(values.get("release_zip_url"));
        let Some(expected_source_key) = compute_source_key(
            &type_key,
            Some(&source_repo_url),
            repo_subpath.as_deref(),
            git_ref.as_deref(),
            release_zip_url.as_deref(),
        ) else {
            continue;
        };
        out.push(HubGitHubCandidateRow {
            entry_id: row.get("id"),
            type_key,
            slug: row.get("slug"),
            title: row.get("title"),
            locale: row.get("locale"),
            version: row.get("version"),
            publication_status: row.get("publication_status"),
            source_repo_url,
            repo_subpath,
            git_ref,
            release_zip_url,
            synced_source_key: extract_clean_text(values.get("synced_source_key")),
            failed_source_key: extract_clean_text(values.get("failed_source_key")),
            expected_source_key,
            existing_zip_sha256: extract_clean_text(values.get("zip_sha256")),
        });
    }
    Ok(out)
}

pub async fn list_hub_sync_summaries(db: &SqlitePool) -> ApiResult<Vec<HubSyncEntrySummaryDto>> {
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;
    let rows = sqlx::query(
        "SELECT id, content_type_key, slug, title, publication_status, values_json
           FROM content_entries
          WHERE content_type_key IN ('cloud_template', 'theme_package', 'plugin_package')
            AND locale = ?
            AND trashed_at IS NULL
          ORDER BY content_type_key ASC, menu_order ASC, id ASC",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let values_json: String = row.get("values_json");
        let values: BTreeMap<String, Value> =
            serde_json::from_str(&values_json).unwrap_or_default();
        out.push(HubSyncEntrySummaryDto {
            entry_id: row.get("id"),
            type_key: row.get("content_type_key"),
            slug: row.get("slug"),
            title: row.get("title"),
            publication_status: row.get("publication_status"),
            source_repo_url: extract_source_url(values.get("source_repo_url")),
            repo_subpath: extract_clean_text(values.get("repo_subpath")),
            git_ref: extract_clean_text(values.get("git_ref")),
            release_zip_url: extract_clean_text(values.get("release_zip_url")),
            sync_status: extract_clean_text(values.get("sync_status")),
            synced_source_key: extract_clean_text(values.get("synced_source_key")),
            failed_source_key: extract_clean_text(values.get("failed_source_key")),
            last_sync_error: extract_clean_text(values.get("last_sync_error")),
            last_synced_at: extract_clean_text(values.get("last_synced_at")),
        });
    }
    Ok(out)
}

pub(super) fn current_source_key_matches(
    type_key: &str,
    values: &BTreeMap<String, Value>,
    expected: &str,
) -> bool {
    let repo = extract_source_url(values.get("source_repo_url"));
    let sub = extract_clean_text(values.get("repo_subpath"));
    let git_ref = extract_clean_text(values.get("git_ref"));
    let rel_zip = extract_clean_text(values.get("release_zip_url"));
    compute_source_key(
        type_key,
        repo.as_deref(),
        sub.as_deref(),
        git_ref.as_deref(),
        rel_zip.as_deref(),
    )
    .as_deref()
        == Some(expected)
}

pub async fn commit_synced_package_entry(
    db: &SqlitePool,
    candidate: &HubGitHubCandidateRow,
    expected_source_key: &str,
    commit: &HubSyncedPackageCommit,
) -> ApiResult<bool> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT version, values_json, COALESCE(updated_at, created_at)
           FROM content_entries
          WHERE id = ? AND content_type_key = ? AND trashed_at IS NULL",
    )
    .bind(candidate.entry_id)
    .bind(&candidate.type_key)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((cur_version, values_json, updated_at)) = row else {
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

    let prev_ver = extract_clean_text(values.get("latest_version"));
    let prev_sha = extract_clean_text(values.get("zip_sha256"));
    let prev_digest = extract_clean_text(values.get("content_digest"));
    if let (Some(old_ver), Some(old_sha), Some(old_digest)) = (prev_ver, prev_sha, prev_digest)
        && old_ver != commit.version
    {
        let old_changelog = extract_clean_text(values.get("changelog_summary")).unwrap_or_default();
        let mut next_history = vec![json!({
            "version": old_ver,
            "content_digest": old_digest,
            "zip_sha256": old_sha,
            "released_at": updated_at,
            "changelog": old_changelog,
        })];
        if let Some(prev_arr) = values.get("release_history").and_then(Value::as_array) {
            for item in prev_arr {
                let ver = item.get("version").and_then(Value::as_str).map(str::trim).unwrap_or("");
                if !ver.is_empty() && ver != old_ver && ver != commit.version {
                    next_history.push(item.clone());
                    if next_history.len() >= MAX_RELEASE_HISTORY_ITEMS {
                        break;
                    }
                }
            }
        }
        values.insert("release_history".to_owned(), Value::Array(next_history));
    }

    values.insert("package_id".to_owned(), Value::String(commit.package_id.clone()));
    values.insert("latest_version".to_owned(), Value::String(commit.version.clone()));
    values.insert("zip_sha256".to_owned(), Value::String(commit.zip_sha256.clone()));
    values.insert("zip_size_bytes".to_owned(), json!(commit.zip_size_bytes));
    values.insert("content_digest".to_owned(), Value::String(commit.content_digest.clone()));
    if let Some(min_ver) = commit.min_cms_version.as_deref().filter(|s| !s.trim().is_empty()) {
        values.insert("min_cms_version".to_owned(), Value::String(min_ver.to_owned()));
    }
    if let Some(rt) = commit.runtime_kind.as_deref() {
        values.insert("runtime_kind".to_owned(), Value::String(rt.to_owned()));
    }
    values.insert("synced_source_key".to_owned(), Value::String(expected_source_key.to_owned()));
    values.insert("failed_source_key".to_owned(), Value::String(String::new()));
    values.insert("sync_status".to_owned(), Value::String("synced".to_owned()));
    values.insert("last_sync_error".to_owned(), Value::String(String::new()));
    values.insert("last_synced_at".to_owned(), Value::String(commit.now_rfc3339.clone()));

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
    crate::storage::search::sync_entry_search_index_in_conn(&mut *tx, candidate.entry_id).await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn commit_synced_cloud_template_entry(
    db: &SqlitePool,
    hooks: &HookDispatcher,
    candidate: &HubGitHubCandidateRow,
    expected_source_key: &str,
    draft_input: HubTemplateImportDraftInput,
    now_rfc3339: &str,
) -> ApiResult<bool> {
    let admin = load_system_admin_context(db).await?;
    let mut term_ids = Vec::new();
    if let Some(ref actor) = admin {
        if let Some(cid) = ensure_hub_term_id(
            db,
            actor,
            "template_category",
            &candidate.locale,
            &draft_input.category,
        )
        .await?
        {
            term_ids.push(cid);
        }
        if let Some(col_slug) = draft_input.collection.as_deref()
            && let Some(col_id) = ensure_hub_term_id(
                db,
                actor,
                "template_collection",
                &candidate.locale,
                col_slug,
            )
            .await?
        {
            term_ids.push(col_id);
        }
    }

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT version, values_json
           FROM content_entries
          WHERE id = ? AND content_type_key = 'cloud_template' AND trashed_at IS NULL",
    )
    .bind(candidate.entry_id)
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
    if !current_source_key_matches("cloud_template", &values, expected_source_key) {
        return Ok(false);
    }

    let kind_str = match draft_input.kind {
        opendash_core::cloud_library::CloudTemplateKind::Section => "section",
        opendash_core::cloud_library::CloudTemplateKind::Page => "page",
    };
    values.insert("template_kind".to_owned(), Value::String(kind_str.to_owned()));
    if let Some(min_ver) = draft_input.min_cms_version.filter(|s| !s.trim().is_empty()) {
        values.insert("min_cms_version".to_owned(), Value::String(min_ver));
    }
    if !draft_input.tags.is_empty() {
        values.insert("tags_csv".to_owned(), Value::String(draft_input.tags.join(", ")));
    }
    if let Some(desc) = draft_input.description.filter(|s| !s.trim().is_empty()) {
        values.insert("excerpt".to_owned(), Value::String(desc));
    }
    if let Some(feat_id) = draft_input.featured_image_id {
        values.insert("featured_image".to_owned(), Value::String(feat_id));
    }
    if let Some(mob_id) = draft_input.mobile_preview_id {
        values.insert("mobile_preview".to_owned(), Value::String(mob_id));
    }
    values.insert("synced_source_key".to_owned(), Value::String(expected_source_key.to_owned()));
    values.insert("failed_source_key".to_owned(), Value::String(String::new()));
    values.insert("sync_status".to_owned(), Value::String("synced".to_owned()));
    values.insert("last_sync_error".to_owned(), Value::String(String::new()));
    values.insert("last_synced_at".to_owned(), Value::String(now_rfc3339.to_owned()));

    let encoded = serde_json::to_string(&values)?;
    let affected = sqlx::query(
        "UPDATE content_entries
            SET title = ?, values_json = ?, version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ? AND content_type_key = 'cloud_template' AND version = ? AND trashed_at IS NULL",
    )
    .bind(&draft_input.title)
    .bind(encoded)
    .bind(candidate.entry_id)
    .bind(cur_version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if affected != 1 {
        return Ok(false);
    }
    if !term_ids.is_empty() {
        sqlx::query("DELETE FROM entry_terms WHERE entry_id = ?")
            .bind(candidate.entry_id)
            .execute(&mut *tx)
            .await?;
        for tid in term_ids {
            sqlx::query("INSERT OR IGNORE INTO entry_terms (entry_id, term_id) VALUES (?, ?)")
                .bind(candidate.entry_id)
                .bind(tid)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;

    if let Some(actor) = admin {
        let _ = crate::storage::builder::save_entry_builder(
            db,
            &actor,
            hooks,
            "cloud_template",
            candidate.entry_id,
            cur_version + 1,
            &draft_input.document,
        )
        .await
        .map_err(|err| match err {
            crate::storage::builder::EntryBuilderMutationError::Api(a) => a,
            crate::storage::builder::EntryBuilderMutationError::Veto(v) => {
                ApiError::unprocessable(v.message)
            }
        })?;
    }
    let _ = FieldRole::Admin;
    Ok(true)
}
