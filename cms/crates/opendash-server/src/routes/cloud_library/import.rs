//! Authenticated CSRF-guarded import endpoint (`prepare_document`, `save_pattern`,
//! `create_draft_page`) for Cloud Template Library.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::{
    builder::BuilderContextTarget,
    cloud_library::{
        MAX_CLOUD_TOTAL_ASSETS_BYTES, collect_required_blocks, evaluate_item_compatibility,
        validate_template_package_assets,
    },
    hooks::{HookEvent, sanitize_plain_text},
    id::valid_kebab_segment_with_limit,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::no_store_headers;
use crate::{
    app::AppState,
    auth::{Role, require_session_with_csrf},
    cloud_library::{CachedAssetEntry, CloudLibraryService, transport::map_cloud_library_error},
    error::{ApiError, ApiResult},
    hooks::AsyncHookJob,
    l10n::host_extractors::HostJson,
    media::decode_and_stage_image_for_upload,
    routes::entries::execution_principal_for_actor,
    storage::cloud_library::{
        CloudCommitResult, CloudImportMode, StagedCloudAsset, commit_cloud_import_in_tx,
        preflight_cloud_import, prepare_document_readonly, verify_active_media_sha_in_conn,
    },
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudImportTargetInput {
    pub kind: String,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub type_key: Option<String>,
    #[serde(default)]
    pub taxonomy_key: Option<String>,
    #[serde(default)]
    pub part_key: Option<String>,
    #[serde(default)]
    pub data_context: Option<String>,
    #[serde(default)]
    pub caller_tokens: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudImportRequest {
    pub slug: String,
    pub mode: CloudImportMode,
    #[serde(default)]
    pub target_context: Option<CloudImportTargetInput>,
    #[serde(default)]
    pub title: Option<String>,
}

fn parse_target_context(input: Option<&CloudImportTargetInput>) -> ApiResult<BuilderContextTarget> {
    use opendash_core::theme::TemplateCandidateKind;

    let Some(target) = input else {
        return Ok(BuilderContextTarget::EntryBody {
            content_type: "page".to_owned(),
        });
    };
    let clean_type = target
        .content_type
        .as_deref()
        .or(target.type_key.as_deref())
        .filter(|s| valid_kebab_segment_with_limit(s, 64))
        .map(str::to_owned);
    let clean_tax = target
        .taxonomy_key
        .as_deref()
        .filter(|s| valid_kebab_segment_with_limit(s, 64))
        .map(str::to_owned);
    let clean_part = target
        .part_key
        .as_deref()
        .filter(|s| valid_kebab_segment_with_limit(s, 64))
        .map(str::to_owned);
    match target.kind.as_str() {
        "entry_body" => Ok(BuilderContextTarget::EntryBody {
            content_type: clean_type.unwrap_or_else(|| "page".to_owned()),
        }),
        "pattern" => Ok(BuilderContextTarget::Pattern),
        "theme_pattern" => Ok(BuilderContextTarget::ThemePattern),
        "loop_item" => Ok(BuilderContextTarget::LoopItem),
        "part" => Ok(BuilderContextTarget::Part {
            part_key: clean_part.unwrap_or_else(|| "part".to_owned()),
            data_context: target
                .data_context
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("site")
                .to_owned(),
            caller_tokens: target.caller_tokens.clone(),
        }),
        kind @ ("template" | "index" | "page" | "page_layout" | "single" | "single_custom"
        | "singular" | "archive" | "taxonomy" | "not_found" | "search") => {
            let tpl_kind = match kind {
                "page" => TemplateCandidateKind::Page,
                "page_layout" => TemplateCandidateKind::PageLayout,
                "single" => TemplateCandidateKind::Single,
                "single_custom" => TemplateCandidateKind::SingleCustom,
                "singular" => TemplateCandidateKind::Singular,
                "archive" => TemplateCandidateKind::Archive,
                "taxonomy" => TemplateCandidateKind::Taxonomy,
                "not_found" => TemplateCandidateKind::NotFound,
                "search" => TemplateCandidateKind::Search,
                _ => TemplateCandidateKind::Index,
            };
            Ok(BuilderContextTarget::Template {
                kind: tpl_kind,
                content_type: clean_type,
                taxonomy: clean_tax,
                part_key: clean_part,
            })
        }
        _ => Err(ApiError::bad_request(
            "Invalid Builder target context for Cloud Template import.",
        )),
    }
}

pub async fn cloud_library_import(
    State(state): State<AppState>,
    Extension(cloud_lib): Extension<Arc<CloudLibraryService>>,
    headers: HeaderMap,
    HostJson(req): HostJson<CloudImportRequest>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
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
        &actor,
        &state.runtime_config,
        &state.recovery,
        req.mode,
        &req.slug,
        raw_title_hint,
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

    let mut pre_resolved: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut staged_assets: Vec<StagedCloudAsset> = Vec::new();
    let mut fetched_total_bytes: usize = 0;

    for asset in pkg.assets.iter().filter(|a| used_keys.contains(&a.key)) {
        if let Some(cached) = cloud_lib.get_cached_asset(&asset.sha256).await {
            if verify_active_media_sha_in_conn(&state.db, &cached.media_id, &cached.decoded_sha256)
                .await?
            {
                pre_resolved.insert(asset.key.clone(), (cached.media_id, cached.decoded_sha256));
                continue;
            }
            cloud_lib.remove_cached_asset(&asset.sha256).await;
        }
        let bytes = match cloud_lib
            .fetch_asset(&asset.url, &asset.sha256, deadline)
            .await
        {
            Ok(b) => b,
            Err(err) => {
                StagedCloudAsset::cleanup_all(staged_assets).await;
                return Err(err);
            }
        };
        fetched_total_bytes = fetched_total_bytes.saturating_add(bytes.len());
        if fetched_total_bytes > MAX_CLOUD_TOTAL_ASSETS_BYTES {
            StagedCloudAsset::cleanup_all(staged_assets).await;
            return Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "The Cloud Template Library response exceeded the size limit.".into(),
            ));
        }
        let fname = asset
            .filename
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&asset.key);
        let staged = match decode_and_stage_image_for_upload(
            &state.media_store,
            bytes,
            &asset.mime_type,
            fname,
            asset.title.as_deref(),
            asset.alt.as_deref(),
        )
        .await
        {
            Ok(s) => s,
            Err(err) => {
                StagedCloudAsset::cleanup_all(staged_assets).await;
                return Err(err);
            }
        };
        staged_assets.push(StagedCloudAsset {
            key: asset.key.clone(),
            raw_sha256: asset.sha256.clone(),
            staged,
        });
    }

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
                return Ok((
                    no_store_headers(),
                    Json(json!({
                        "mode": "prepare_document",
                        "slug": pkg.slug,
                        "title": import_title,
                        "kind": pkg.kind,
                        "document": doc,
                    })),
                )
                    .into_response());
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
            return Ok(crate::l10n::error_policy::veto_response(
                veto,
                no_store_headers(),
            ));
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
        &actor,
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

    match outcome {
        CloudCommitResult::PrepareDocument {
            document,
            newly_cached: _,
        } => {
            drop(lease);
            Ok((
                no_store_headers(),
                Json(json!({
                    "mode": "prepare_document",
                    "slug": pkg.slug,
                    "title": import_title,
                    "kind": pkg.kind,
                    "document": document,
                })),
            )
                .into_response())
        }
        CloudCommitResult::SavePattern {
            pattern_id,
            slug,
            title,
            locale,
            translation_group_id,
            version,
            newly_cached: _,
        } => {
            let _ = crate::storage::plugin_projections::recompute_entry_projections(
                &state.db,
                &state.hooks,
                pattern_id,
            )
            .await;
            state.hooks.enqueue_async(AsyncHookJob {
                event: HookEvent::ContentAfterSave,
                principal: execution_principal_for_actor(&actor),
                locale: Some(locale.clone()),
                type_key: Some("pattern".to_owned()),
                payload: json!({
                    "type_key": "pattern",
                    "id": pattern_id,
                    "entry_id": pattern_id,
                    "operation": "create",
                    "version": version,
                    "locale": &locale,
                    "translation_group_id": &translation_group_id,
                }),
                dispatch_depth: 0,
                lease,
            });
            Ok((
                StatusCode::CREATED,
                no_store_headers(),
                Json(json!({
                    "mode": "save_pattern",
                    "pattern_id": pattern_id,
                    "slug": slug,
                    "title": title,
                    "studio_hash": format!("#/studio/entry/pattern/{pattern_id}"),
                })),
            )
                .into_response())
        }
        CloudCommitResult::CreateDraftPage {
            entry_id,
            slug,
            title,
            locale,
            translation_group_id,
            version,
            newly_cached: _,
        } => {
            let _ = crate::storage::plugin_projections::recompute_entry_projections(
                &state.db,
                &state.hooks,
                entry_id,
            )
            .await;
            state.hooks.enqueue_async(AsyncHookJob {
                event: HookEvent::ContentAfterSave,
                principal: execution_principal_for_actor(&actor),
                locale: Some(locale.clone()),
                type_key: Some("page".to_owned()),
                payload: json!({
                    "type_key": "page",
                    "id": entry_id,
                    "entry_id": entry_id,
                    "operation": "create",
                    "version": version,
                    "locale": &locale,
                    "translation_group_id": &translation_group_id,
                }),
                dispatch_depth: 0,
                lease,
            });
            Ok((
                StatusCode::CREATED,
                no_store_headers(),
                Json(json!({
                    "mode": "create_draft_page",
                    "entry_id": entry_id,
                    "slug": slug,
                    "title": title,
                    "studio_hash": format!("#/studio/entry/page/{entry_id}"),
                })),
            )
                .into_response())
        }
    }
}
