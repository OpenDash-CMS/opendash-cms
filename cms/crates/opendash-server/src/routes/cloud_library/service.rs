//! Shared Cloud Template Library catalog, import, and compose resolution service.

use std::{collections::BTreeSet, path::Path};

use opendash_core::{
    builder::{BuilderContextTarget, BuilderDocument},
    cloud_library::{
        CloudTemplateKind, collect_required_blocks, evaluate_item_compatibility,
        resolve_optional_preview_url, validate_template_package_assets,
    },
    hooks::sanitize_plain_text,
    id::valid_kebab_segment_with_limit,
};
use serde_json::{Value, json};

use super::{
    CloudCatalogItemDto, CloudCatalogResponse, CloudImportOutcome, CloudImportRequest,
    CloudImportTargetInput, CloudLibraryListQuery,
    import::{finalize_cloud_commit, parse_target_context, resolve_or_stage_cloud_assets},
};
use crate::{
    app::AppState,
    auth::{Role, SessionContext},
    cloud_library::{CachedAssetEntry, CloudLibraryService, transport::map_cloud_library_error},
    error::{ApiError, ApiResult},
    storage::{
        builder as builder_storage,
        cloud_library::{
            CloudCommitResult, CloudImportMode, StagedCloudAsset, commit_cloud_import_in_tx,
            list_existing_pattern_slugs, preflight_cloud_import, prepare_document_readonly,
        },
        page::load_unified_block_catalog_in_conn,
        patterns as pattern_storage,
    },
};

pub async fn list_catalog_for_actor(
    state: &AppState,
    cloud_lib: &CloudLibraryService,
    _actor: &SessionContext,
    query: &CloudLibraryListQuery,
) -> ApiResult<CloudCatalogResponse> {
    let base_url = cloud_lib.ensure_available()?.clone();
    let force_refresh = query.refresh.unwrap_or(false);
    let snap = cloud_lib.get_catalog(force_refresh).await?;
    let mut conn = state.db.acquire().await?;
    let block_catalog = load_unified_block_catalog_in_conn(&mut conn).await?;
    drop(conn);
    let saved_patterns = list_existing_pattern_slugs(&state.db).await?;
    let cms_version = env!("CARGO_PKG_VERSION");

    let kind_filter = match query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None | Some("all") => None,
        Some("section") => Some(CloudTemplateKind::Section),
        Some("page") => Some(CloudTemplateKind::Page),
        Some(_) => None,
    };
    let cat_filter = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let col_filter = query
        .collection
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let q_filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut items = Vec::with_capacity(snap.index.items.len());
    for item in &snap.index.items {
        if let Some(k) = kind_filter
            && item.kind != k
        {
            continue;
        }
        if let Some(cat) = cat_filter
            && item.category != cat
        {
            continue;
        }
        if let Some(col) = col_filter
            && item.collection.as_deref() != Some(col)
        {
            continue;
        }
        if let Some(needle) = q_filter.as_deref() {
            let haystack_match = item.title.to_ascii_lowercase().contains(needle)
                || item.slug.to_ascii_lowercase().contains(needle)
                || item
                    .description
                    .as_deref()
                    .is_some_and(|d| d.to_ascii_lowercase().contains(needle))
                || item
                    .tags
                    .iter()
                    .any(|t| t.to_ascii_lowercase().contains(needle));
            if !haystack_match {
                continue;
            }
        }

        let compatibility = evaluate_item_compatibility(
            item.kind,
            &item.required_blocks,
            item.min_cms_version.as_deref(),
            cms_version,
            &block_catalog,
        );
        let saved_pattern_id = saved_patterns.get(&item.slug).copied();
        items.push(CloudCatalogItemDto {
            slug: item.slug.clone(),
            title: item.title.clone(),
            kind: item.kind,
            category: item.category.clone(),
            collection: item.collection.clone(),
            tags: item.tags.clone(),
            description: item.description.clone(),
            preview_url: resolve_optional_preview_url(&base_url, item.preview_url.as_deref()),
            mobile_preview_url: resolve_optional_preview_url(
                &base_url,
                item.mobile_preview_url.as_deref(),
            ),
            block_count: item.block_count,
            required_blocks: item.required_blocks.clone(),
            min_cms_version: item.min_cms_version.clone(),
            updated_at: item.updated_at.clone(),
            compatibility,
            saved_pattern_id,
        });
    }

    Ok(CloudCatalogResponse {
        schema_version: snap.index.schema_version,
        generated_at: snap.index.generated_at,
        cached_at_age_secs: snap.cached_at_age_secs,
        stale: snap.stale,
        categories: snap.index.categories,
        collections: snap.index.collections,
        items,
    })
}

/// Imports a Cloud template after upstream verification and optional media sideloading.
/// Acquires `MutationLease` only around the SQLite write phase so slow HTTP egress never
/// blocks site maintenance drains.
pub async fn execute_cloud_import_for_actor(
    state: &AppState,
    cloud_lib: &CloudLibraryService,
    actor: &SessionContext,
    req: &CloudImportRequest,
    enforce_bearer_media_scope: bool,
) -> ApiResult<CloudImportOutcome> {
    if matches!(req.mode, CloudImportMode::SavePattern) && !matches!(actor.user.role, Role::Admin) {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    if !valid_kebab_segment_with_limit(&req.slug, 64) {
        return Err(ApiError::bad_request("Cloud template slug is invalid."));
    }
    let target_ctx = parse_target_context(req.target_context.as_ref())?;
    cloud_lib.ensure_available()?;
    let _import_permit = cloud_lib.try_acquire_import_permit()?;
    let deadline = CloudLibraryService::import_deadline();

    let raw_title_hint = req.title.as_deref().unwrap_or(&req.slug);
    let preflight = preflight_cloud_import(
        &state.db,
        &state.coordinator.paths().themes_dir(),
        actor,
        &state.runtime_config,
        &state.recovery,
        req.mode,
        &req.slug,
        raw_title_hint,
        req.page_layout_key.as_deref(),
    )
    .await?;

    let (_catalog_item, pkg) = cloud_lib
        .fetch_item_package_verified(&req.slug, deadline)
        .await?;
    let eff_ctx = match req.mode {
        CloudImportMode::PrepareDocument => target_ctx,
        CloudImportMode::SavePattern => BuilderContextTarget::Pattern,
        CloudImportMode::CreateDraftPage => BuilderContextTarget::EntryBody {
            content_type: "page".to_owned(),
        },
    };
    if matches!(eff_ctx, BuilderContextTarget::Pattern)
        && collect_required_blocks(&pkg.document)
            .iter()
            .any(|id| id == "core/list")
    {
        return Err(ApiError::unprocessable(
            "This cloud template cannot be saved as a Pattern because it uses page-only blocks.",
        ));
    }

    let required_blocks = collect_required_blocks(&pkg.document);
    let compat = evaluate_item_compatibility(
        pkg.kind,
        &required_blocks,
        pkg.min_cms_version.as_deref(),
        env!("CARGO_PKG_VERSION"),
        &preflight.block_catalog,
    );
    if compat.requires_newer_cms {
        return Err(ApiError::unprocessable(
            "This cloud template requires a newer version of OpenDash CMS.",
        ));
    }
    if !compat.compatible {
        return Err(ApiError::unprocessable(
            "This cloud template contains blocks or schema fields not supported by this site.",
        ));
    }
    let used_keys: BTreeSet<String> =
        validate_template_package_assets(&pkg, Some(&preflight.block_catalog))
            .map_err(map_cloud_library_error)?;

    let (pre_resolved, staged_assets) = resolve_or_stage_cloud_assets(
        state,
        cloud_lib,
        actor,
        &pkg,
        &used_keys,
        deadline,
        enforce_bearer_media_scope,
    )
    .await?;

    let import_title = req
        .title
        .as_deref()
        .map(|s| sanitize_plain_text(s, 200))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| pkg.title.clone());

    if staged_assets.is_empty() && req.mode == CloudImportMode::PrepareDocument {
        match prepare_document_readonly(
            &state.db,
            &pkg.document,
            &pre_resolved,
            &preflight.block_catalog,
            &eff_ctx,
            preflight.allow_unfiltered_html,
            &preflight.default_locale,
        )
        .await
        {
            Ok(doc) => {
                return Ok(CloudImportOutcome::Prepared {
                    slug: pkg.slug,
                    title: import_title,
                    kind: pkg.kind,
                    document: doc,
                });
            }
            Err(err) => {
                for key in used_keys {
                    if let Some(asset) = pkg.assets.iter().find(|a| a.key == key) {
                        cloud_lib.remove_cached_asset(&asset.sha256).await;
                    }
                }
                return Err(err);
            }
        }
    }

    if !matches!(req.mode, CloudImportMode::PrepareDocument) {
        let hook_type = if req.mode == CloudImportMode::SavePattern {
            "pattern"
        } else {
            "page"
        };
        let actor_role = match actor.user.role {
            Role::Admin => opendash_core::content::FieldRole::Admin,
            Role::Editor => opendash_core::content::FieldRole::Editor,
        };
        if let Err(veto) = state
            .hooks
            .dispatch_content_before_save_for_actor(
                hook_type,
                actor_role,
                json!({
                    "operation": "create",
                    "type_key": hook_type,
                    "entry_id": Value::Null,
                    "locale": &preflight.default_locale,
                    "title": &import_title,
                    "slug": &pkg.slug,
                    "source": "cloud_library",
                }),
            )
            .await
        {
            StagedCloudAsset::cleanup_all(staged_assets).await;
            return Ok(CloudImportOutcome::Veto(veto));
        }
    }

    let lease = match state.coordinator.admit_mutation() {
        Ok(l) => l,
        Err(_) => {
            StagedCloudAsset::cleanup_all(staged_assets).await;
            return Err(ApiError::service_unavailable(
                "The system is under maintenance; cloud template import is paused.",
            ));
        }
    };

    let commit_res = commit_cloud_import_in_tx(
        &state.db,
        &state.media_store,
        actor,
        req.mode,
        &preflight,
        &pkg.slug,
        &import_title,
        &pkg.document,
        &eff_ctx,
        &pre_resolved,
        staged_assets,
    )
    .await;

    let outcome = match commit_res {
        Ok(out) => out,
        Err(err) => {
            for asset in &pkg.assets {
                cloud_lib.remove_cached_asset(&asset.sha256).await;
            }
            return Err(err);
        }
    };

    let newly_cached = match &outcome {
        CloudCommitResult::PrepareDocument { newly_cached, .. }
        | CloudCommitResult::SavePattern { newly_cached, .. }
        | CloudCommitResult::CreateDraftPage { newly_cached, .. } => newly_cached.clone(),
    };
    for (raw_sha, media_id, decoded_sha) in newly_cached {
        cloud_lib
            .put_cached_asset(
                raw_sha,
                CachedAssetEntry {
                    media_id,
                    decoded_sha256: decoded_sha,
                },
            )
            .await;
    }

    finalize_cloud_commit(
        state,
        actor,
        outcome,
        lease,
        pkg.slug,
        import_title,
        pkg.kind,
        preflight.page_layout_key,
    )
    .await
}

/// Resolves `cloud:<slug>`, `pattern:<slug_or_id>`, and `theme:<key>` / `<key>` compose
/// references into `BuilderDocument` slices prior to `compose_from_patterns`.
pub async fn resolve_compose_pattern_documents(
    state: &AppState,
    cloud_lib: &CloudLibraryService,
    actor: &SessionContext,
    themes_root: &Path,
    target_type_key: &str,
    keys: &[String],
) -> ApiResult<Vec<BuilderDocument>> {
    let mut saved_patterns: Option<Vec<pattern_storage::PatternRecord>> = None;
    let mut docs = Vec::with_capacity(keys.len());

    for raw_key in keys {
        let key = raw_key.trim();
        if let Some(cloud_slug) = key.strip_prefix("cloud:") {
            if !valid_kebab_segment_with_limit(cloud_slug, 64) {
                return Err(ApiError::bad_request("Cloud template slug is invalid."));
            }
            let target_context = Some(CloudImportTargetInput {
                kind: if target_type_key == "pattern" {
                    "pattern".to_owned()
                } else {
                    "entry_body".to_owned()
                },
                content_type: if target_type_key == "pattern" {
                    None
                } else {
                    Some(target_type_key.to_owned())
                },
                type_key: None,
                taxonomy_key: None,
                part_key: None,
                data_context: None,
                caller_tokens: Vec::new(),
            });
            let req = CloudImportRequest {
                slug: cloud_slug.to_owned(),
                mode: CloudImportMode::PrepareDocument,
                target_context,
                title: None,
                page_layout_key: None,
            };
            match execute_cloud_import_for_actor(state, cloud_lib, actor, &req, true).await? {
                CloudImportOutcome::Prepared { document, .. } => docs.push(document),
                CloudImportOutcome::Veto(veto) => {
                    return Err(ApiError::unprocessable(veto.message));
                }
                _ => {
                    return Err(ApiError::internal("Dữ liệu block không hợp lệ."));
                }
            }
        } else if let Some(pat_ref) = key.strip_prefix("pattern:") {
            let pat_id = if !pat_ref.is_empty() && pat_ref.bytes().all(|b| b.is_ascii_digit()) {
                pat_ref
                    .parse::<i64>()
                    .ok()
                    .filter(|id| *id > 0)
                    .ok_or_else(|| ApiError::bad_request("Pattern ID phải dương."))?
            } else {
                if !valid_kebab_segment_with_limit(pat_ref, 64) {
                    return Err(ApiError::bad_request("Slug Pattern không hợp lệ."));
                }
                if saved_patterns.is_none() {
                    saved_patterns = Some(pattern_storage::list(&state.db).await?);
                }
                saved_patterns
                    .as_ref()
                    .and_then(|list| list.iter().find(|p| p.slug == pat_ref))
                    .map(|p| p.id)
                    .ok_or_else(|| ApiError::not_found("Pattern không tồn tại."))?
            };
            let opened =
                builder_storage::read_entry_builder(&state.db, actor, "pattern", pat_id).await?;
            docs.push(opened.document.unwrap_or_else(BuilderDocument::empty));
        } else {
            let clean_key = key.strip_prefix("theme:").unwrap_or(key);
            let pat = pattern_storage::get_theme_pattern(&state.db, themes_root, clean_key).await?;
            docs.push(pat.document);
        }
    }

    Ok(docs)
}
