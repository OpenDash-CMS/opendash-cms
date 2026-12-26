//! Single-`BEGIN IMMEDIATE` atomic transaction writers for Cloud Template Library
//! (`PrepareDocument` media promote, `SavePattern`, and `CreateDraftPage`).

use std::{collections::BTreeMap, path::PathBuf};

use opendash_core::{
    block_schema::RegisteredBlockSchema,
    builder::{BuilderContextTarget, BuilderDocument},
    cloud_library::rewrite_document_media_placeholders,
    content::{ContentEntryInput, ContentSupport},
    hooks::sanitize_plain_text,
    registry::RegistryCatalog,
    revisions::RevisionSource,
};
use serde_json::Value;
use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};

use super::{
    CloudCommitResult, CloudImportMode, CloudImportPreflight, StagedCloudAsset, actor_field_role,
    allowed_context_fields, verify_active_media_sha_in_conn,
};
use crate::{
    auth::{Role, SessionContext},
    cloud_library::transport::map_cloud_library_error,
    error::{ApiError, ApiResult},
    media::MediaStore,
    storage::{builder as builder_storage, entries, media as media_storage},
};

async fn pattern_slug_exists_in_tx(conn: &mut SqliteConnection, slug: &str) -> ApiResult<bool> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM content_entries WHERE content_type_key = 'pattern' AND slug = ? LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(conn)
    .await?;
    Ok(found.is_some())
}

async fn next_available_pattern_slug_in_tx(
    conn: &mut SqliteConnection,
    base_slug: &str,
) -> ApiResult<String> {
    if !pattern_slug_exists_in_tx(conn, base_slug).await? {
        return Ok(base_slug.to_owned());
    }
    for suffix in 2..=99 {
        let tag = format!("-{suffix}");
        let max_prefix = 64_usize.saturating_sub(tag.len());
        let trimmed: String = base_slug.chars().take(max_prefix).collect();
        let prefix = trimmed.trim_end_matches('-');
        if prefix.is_empty() {
            break;
        }
        let candidate = format!("{prefix}{tag}");
        if !pattern_slug_exists_in_tx(conn, &candidate).await? {
            return Ok(candidate);
        }
    }
    Err(ApiError::conflict("Slug Pattern đã tồn tại."))
}

async fn resolve_media_map_and_promote_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    media_store: &MediaStore,
    pre_resolved: &BTreeMap<String, (String, String)>,
    staged_assets: &[StagedCloudAsset],
    promoted_paths: &mut Vec<PathBuf>,
) -> ApiResult<(BTreeMap<String, String>, Vec<(String, String, String)>)> {
    let mut media_map = BTreeMap::new();
    for (key, (media_id, decoded_sha)) in pre_resolved {
        if !verify_active_media_sha_in_conn(&mut **tx, media_id, decoded_sha).await? {
            return Err(ApiError::conflict(
                "Referenced media changed during import; please retry.",
            ));
        }
        media_map.insert(key.clone(), media_id.clone());
    }
    let mut newly_cached = Vec::with_capacity(staged_assets.len());
    for item in staged_assets {
        let (asset, promoted) = media_storage::allocate_or_save_with_variants_in_tx(
            tx,
            media_store,
            &item.staged.template,
            &item.staged.stage_dir,
            Some(&item.staged.decoded),
            &item.staged.decoded.variants,
        )
        .await?;
        promoted_paths.extend(promoted);
        media_map.insert(item.key.clone(), asset.id.clone());
        newly_cached.push((item.raw_sha256.clone(), asset.id, asset.content_sha256));
    }
    Ok((media_map, newly_cached))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn finalize_validated_document_in_conn(
    conn: &mut SqliteConnection,
    doc: &BuilderDocument,
    media_map: &BTreeMap<String, String>,
    block_catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx_target: &BuilderContextTarget,
    allow_unfiltered_html: bool,
    forbid_pattern_nesting: bool,
    default_locale: &str,
    allowed_ctx_fields: Option<&[String]>,
) -> ApiResult<BuilderDocument> {
    let mut clean_doc =
        rewrite_document_media_placeholders(doc, media_map).map_err(map_cloud_library_error)?;
    entries::sanitize_disallowed_builder_doc(
        &mut clean_doc,
        None,
        allow_unfiltered_html,
        Some(block_catalog),
    )?;
    if clean_doc
        .validate_for_save_with_html_policy(block_catalog, ctx_target, None, allow_unfiltered_html)
        .is_err()
    {
        return Err(ApiError::unprocessable(
            "This cloud template contains blocks or schema fields not supported by this site.",
        ));
    }
    if forbid_pattern_nesting
        && builder_storage::has_nested_pattern_or_list_with_schemas(&clean_doc, block_catalog)
    {
        return Err(ApiError::unprocessable(
            "This cloud template cannot be saved as a Pattern because it uses page-only blocks.",
        ));
    }
    let normalized = builder_storage::strip_document_default_props(&clean_doc, block_catalog);
    crate::storage::fields::validate_document_block_refs_in_conn(
        conn,
        &normalized,
        None,
        block_catalog,
        Some(default_locale),
        allowed_ctx_fields,
    )
    .await?;
    builder_storage::validate_media_refs_in_tx(conn, &normalized).await?;
    Ok(normalized)
}

async fn insert_cloud_pattern_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    actor: &SessionContext,
    default_locale: &str,
    slug_hint: &str,
    title: &str,
    normalized: &BuilderDocument,
    newly_cached: Vec<(String, String, String)>,
) -> ApiResult<CloudCommitResult> {
    if !matches!(actor.user.role, Role::Admin) {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    let resolved_slug = next_available_pattern_slug_in_tx(&mut *tx, slug_hint).await?;
    let group_id = crate::storage::settings::generate_translation_group_id("eg");
    let insert = sqlx::query(
        "INSERT INTO content_entries
            (content_type_key, locale, translation_group_id, slug, title, values_json,
             publication_status, content_mode, author_user_id)
         VALUES ('pattern', ?, ?, ?, ?, '{}', 'draft', 'builder', ?)",
    )
    .bind(default_locale)
    .bind(&group_id)
    .bind(&resolved_slug)
    .bind(title)
    .bind(actor.user.id)
    .execute(&mut **tx)
    .await;
    let pattern_id = match insert {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(ApiError::conflict("Slug Pattern đã tồn tại."));
        }
        other => other?.last_insert_rowid(),
    };
    let doc_json = String::from_utf8(
        normalized
            .to_json()
            .map_err(|_| ApiError::internal("Dữ liệu block không hợp lệ."))?,
    )
    .map_err(|_| ApiError::bad_request("Invalid Builder JSON encoding."))?;
    sqlx::query(
        "INSERT INTO entry_builder_documents(entry_id, document_json, updated_at)
         VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(pattern_id)
    .bind(doc_json)
    .execute(&mut **tx)
    .await?;
    builder_storage::replace_entry_builder_refs(tx, pattern_id, Some(normalized)).await?;
    crate::storage::revisions::capture_entry_revision_in_tx(
        &mut **tx,
        pattern_id,
        RevisionSource::PatternSave,
        None,
        crate::storage::revisions::RevisionActor::User(actor),
    )
    .await?;
    Ok(CloudCommitResult::SavePattern {
        pattern_id,
        slug: resolved_slug,
        title: title.to_owned(),
        locale: default_locale.to_owned(),
        translation_group_id: group_id,
        version: 1,
        newly_cached,
    })
}

async fn insert_cloud_draft_page_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    actor: &SessionContext,
    preflight: &CloudImportPreflight,
    slug_hint: &str,
    title: &str,
    normalized: &BuilderDocument,
    newly_cached: Vec<(String, String, String)>,
) -> ApiResult<CloudCommitResult> {
    let type_key = "page";
    let effective = crate::storage::content::load_effective_content_schema_in_tx(tx, type_key)
        .await?
        .ok_or_else(|| {
            ApiError::not_found(format!("Không tìm thấy loại nội dung '{type_key}'."))
        })?;
    if !effective
        .base
        .descriptor
        .settings
        .supports(ContentSupport::Builder)
    {
        return Err(ApiError::forbidden(
            "Page content type does not support Builder.",
        ));
    }
    builder_storage::check_entry_body_edit_acl(&effective, actor)?;
    if !matches!(actor.user.role, Role::Admin) {
        builder_storage::policy_guard::guard(
            None,
            Some(normalized),
            opendash_core::builder::PolicyIntent::Preserve,
        )?;
    }
    let caller_role = actor_field_role(actor);
    entries::check_entry_role_gate_before_lookup(
        &effective,
        type_key,
        caller_role,
        &BTreeMap::new(),
    )?;

    let body_blocks = opendash_core::builder_blocks::serialize_builder_document_to_blocks(
        normalized,
    )
    .map_err(|_| {
        ApiError::unprocessable(
            "This cloud template contains blocks or schema fields not supported by this site.",
        )
    })?;
    let loc_ctx = entries::build_entry_location_ctx_in_conn(
        &mut *tx,
        type_key,
        None,
        &preflight.default_locale,
        caller_role,
        None,
        None,
        &[],
    )
    .await?;
    let mut merged_values = entries::apply_location_aware_value_merge(
        &effective,
        &loc_ctx,
        &BTreeMap::new(),
        None,
        true,
    );
    merged_values.insert("body".to_owned(), Value::String(body_blocks));
    let candidate_slug = entries::resolve_auto_unique_slug_for_locale_in_tx(
        &mut *tx,
        type_key,
        slug_hint,
        None,
        None,
        false,
        Some(&preflight.default_locale),
    )
    .await?;
    let entry_input = ContentEntryInput {
        title: title.to_owned(),
        slug: candidate_slug.clone(),
        locale: Some(preflight.default_locale.clone()),
        values: merged_values,
        term_ids: None,
    };
    if entry_input
        .validate_against_effective_with_html_policy(
            &effective,
            &loc_ctx,
            None,
            preflight.allow_unfiltered_html,
        )
        .is_err()
    {
        return Err(ApiError::unprocessable(
            "Page content type has required custom fields without default values.",
        ));
    }
    let values_json = serde_json::to_string(&entry_input.values).map_err(ApiError::from)?;
    if values_json.len() > crate::storage::entries::MAX_CONTENT_ENTRY_JSON_BYTES {
        return Err(ApiError::bad_request("Entry JSON exceeds 12 MiB limit."));
    }
    let group_id = crate::storage::settings::generate_translation_group_id("eg");
    let insert = sqlx::query(
        "INSERT INTO content_entries
            (content_type_key, locale, translation_group_id, slug, title, values_json,
             publication_status, content_mode, page_layout_key, custom_template_key,
             primary_category_term_id, parent_id, menu_order, author_user_id,
             created_at, updated_at, published_at)
         VALUES ('page', ?, ?, ?, ?, ?, 'draft', 'builder', ?, NULL, NULL, NULL, 0, ?,
                 datetime('now'), datetime('now'), NULL)",
    )
    .bind(&preflight.default_locale)
    .bind(&group_id)
    .bind(&candidate_slug)
    .bind(title)
    .bind(&values_json)
    .bind(preflight.page_layout_key.as_deref())
    .bind(actor.user.id)
    .execute(&mut **tx)
    .await;
    let entry_id = match insert {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(ApiError::conflict("Slug đã tồn tại trong loại nội dung."));
        }
        other => other?.last_insert_rowid(),
    };
    let ref_doc = if builder_storage::body_allows_public_refs(&effective) {
        Some(normalized)
    } else {
        None
    };
    builder_storage::replace_entry_builder_refs(tx, entry_id, ref_doc).await?;
    crate::storage::permalinks::sync_claims_in_tx(tx).await?;
    crate::storage::search::sync_entry_search_index_in_conn(&mut **tx, entry_id).await?;
    crate::storage::revisions::record_entry_revision_and_clear_autosave_in_tx(
        &mut **tx,
        entry_id,
        RevisionSource::Create,
        crate::storage::revisions::RevisionActor::User(actor),
        None,
    )
    .await?;
    Ok(CloudCommitResult::CreateDraftPage {
        entry_id,
        slug: candidate_slug,
        title: title.to_owned(),
        locale: preflight.default_locale.clone(),
        translation_group_id: group_id,
        version: 1,
        newly_cached,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn commit_cloud_import_in_tx(
    db: &SqlitePool,
    media_store: &MediaStore,
    actor: &SessionContext,
    mode: CloudImportMode,
    preflight: &CloudImportPreflight,
    slug_hint: &str,
    title: &str,
    doc: &BuilderDocument,
    ctx_target: &BuilderContextTarget,
    pre_resolved: &BTreeMap<String, (String, String)>,
    staged_assets: Vec<StagedCloudAsset>,
) -> ApiResult<CloudCommitResult> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut promoted_paths: Vec<PathBuf> = Vec::new();
    let res: ApiResult<CloudCommitResult> = async {
        let (media_map, newly_cached) = resolve_media_map_and_promote_in_tx(
            &mut tx,
            media_store,
            pre_resolved,
            &staged_assets,
            &mut promoted_paths,
        )
        .await?;

        let caller_role = actor_field_role(actor);
        let allowed_fields = preflight
            .page_schema
            .as_ref()
            .map(|eff| allowed_context_fields(eff, caller_role));
        let eff_ctx = match mode {
            CloudImportMode::PrepareDocument => ctx_target.clone(),
            CloudImportMode::SavePattern => BuilderContextTarget::Pattern,
            CloudImportMode::CreateDraftPage => BuilderContextTarget::EntryBody {
                content_type: "page".to_owned(),
            },
        };
        let normalized = finalize_validated_document_in_conn(
            &mut tx,
            doc,
            &media_map,
            &preflight.block_catalog,
            &eff_ctx,
            preflight.allow_unfiltered_html,
            mode == CloudImportMode::SavePattern,
            &preflight.default_locale,
            allowed_fields.as_deref(),
        )
        .await?;

        let clean_title = {
            let candidate = sanitize_plain_text(title, 200);
            if candidate.trim().is_empty() {
                "Cloud Template".to_owned()
            } else {
                candidate
            }
        };

        match mode {
            CloudImportMode::PrepareDocument => Ok(CloudCommitResult::PrepareDocument {
                document: normalized,
                newly_cached,
            }),
            CloudImportMode::SavePattern => {
                insert_cloud_pattern_in_tx(
                    &mut tx,
                    actor,
                    &preflight.default_locale,
                    slug_hint,
                    &clean_title,
                    &normalized,
                    newly_cached,
                )
                .await
            }
            CloudImportMode::CreateDraftPage => {
                insert_cloud_draft_page_in_tx(
                    &mut tx,
                    actor,
                    preflight,
                    slug_hint,
                    &clean_title,
                    &normalized,
                    newly_cached,
                )
                .await
            }
        }
    }
    .await;

    StagedCloudAsset::cleanup_all(staged_assets).await;
    match res {
        Ok(outcome) => {
            if let Err(err) = tx.commit().await {
                MediaStore::remove_paths_best_effort(&promoted_paths).await;
                return Err(err.into());
            }
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(outcome)
        }
        Err(err) => {
            let _ = tx.rollback().await;
            MediaStore::remove_paths_best_effort(&promoted_paths).await;
            Err(err)
        }
    }
}
