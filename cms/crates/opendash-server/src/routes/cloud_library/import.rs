//! Authenticated CSRF-guarded import endpoint (`prepare_document`, `save_pattern`,
//! `create_draft_page`) and shared request/asset-staging helpers for Cloud Template Library.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};

use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::{
    api_auth::{ApiScope, scopes_grant},
    builder::{BuilderContextTarget, BuilderDocument},
    cloud_library::{CloudTemplateKind, CloudTemplatePackageV1, MAX_CLOUD_TOTAL_ASSETS_BYTES},
    id::valid_kebab_segment_with_limit,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{execute_cloud_import_for_actor, no_store_headers, resolve_cloud_service};
use crate::{
    app::AppState,
    auth::{AuthMethod, SessionContext, require_session_with_csrf},
    cloud_library::CloudLibraryService,
    error::{ApiError, ApiResult},
    hooks::{AsyncHookJob, ContentBeforeSaveVeto},
    l10n::host_extractors::HostJson,
    media::decode_and_stage_image_for_upload,
    routes::entries::execution_principal_for_actor,
    storage::cloud_library::{
        CloudCommitResult, CloudImportMode, StagedCloudAsset, verify_active_media_sha_in_conn,
    },
};
use opendash_core::hooks::HookEvent;

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudImportRequest {
    pub slug: String,
    pub mode: CloudImportMode,
    #[serde(default)]
    pub target_context: Option<CloudImportTargetInput>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub page_layout_key: Option<String>,
}

pub enum CloudImportOutcome {
    Veto(ContentBeforeSaveVeto),
    Prepared {
        slug: String,
        title: String,
        kind: CloudTemplateKind,
        document: BuilderDocument,
    },
    SavedPattern {
        pattern_id: i64,
        slug: String,
        title: String,
        locale: String,
        translation_group_id: String,
        version: i64,
    },
    CreatedDraftPage {
        entry_id: i64,
        slug: String,
        title: String,
        locale: String,
        translation_group_id: String,
        version: i64,
        page_layout_key: Option<String>,
    },
}

impl CloudImportOutcome {
    pub fn http_status(&self) -> StatusCode {
        match self {
            Self::Veto(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Prepared { .. } => StatusCode::OK,
            Self::SavedPattern { .. } | Self::CreatedDraftPage { .. } => StatusCode::CREATED,
        }
    }

    pub fn into_json(self) -> Value {
        match self {
            Self::Veto(veto) => serde_json::to_value(veto).unwrap_or_default(),
            Self::Prepared {
                slug,
                title,
                kind,
                document,
            } => json!({
                "mode": "prepare_document",
                "slug": slug,
                "title": title,
                "kind": kind,
                "document": document,
            }),
            Self::SavedPattern {
                pattern_id,
                slug,
                title,
                locale,
                translation_group_id,
                version,
            } => json!({
                "mode": "save_pattern",
                "pattern_id": pattern_id,
                "slug": slug,
                "title": title,
                "locale": locale,
                "translation_group_id": translation_group_id,
                "version": version,
                "studio_hash": format!("#/studio/entry/pattern/{pattern_id}"),
            }),
            Self::CreatedDraftPage {
                entry_id,
                slug,
                title,
                locale,
                translation_group_id,
                version,
                page_layout_key,
            } => json!({
                "mode": "create_draft_page",
                "entry_id": entry_id,
                "slug": slug,
                "title": title,
                "locale": locale,
                "translation_group_id": translation_group_id,
                "version": version,
                "page_layout_key": page_layout_key,
                "studio_hash": format!("#/studio/entry/page/{entry_id}"),
            }),
        }
    }
}

pub(super) fn parse_target_context(
    input: Option<&CloudImportTargetInput>,
) -> ApiResult<BuilderContextTarget> {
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

pub(super) async fn resolve_or_stage_cloud_assets(
    state: &AppState,
    cloud_lib: &CloudLibraryService,
    actor: &SessionContext,
    pkg: &CloudTemplatePackageV1,
    used_keys: &BTreeSet<String>,
    deadline: Instant,
    enforce_bearer_media_scope: bool,
) -> ApiResult<(BTreeMap<String, (String, String)>, Vec<StagedCloudAsset>)> {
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
        if enforce_bearer_media_scope && actor.auth_method == AuthMethod::BearerToken {
            let scopes = actor.bearer_scopes.as_deref().unwrap_or(&[]);
            if !scopes_grant(scopes, ApiScope::MediaWrite) {
                StagedCloudAsset::cleanup_all(staged_assets).await;
                return Err(ApiError::forbidden(
                    "The API token lacks the permission scopes required for this operation.",
                ));
            }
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

    Ok((pre_resolved, staged_assets))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn finalize_cloud_commit(
    state: &AppState,
    actor: &SessionContext,
    outcome: CloudCommitResult,
    lease: crate::operations::MutationLease,
    pkg_slug: String,
    import_title: String,
    pkg_kind: CloudTemplateKind,
    page_layout_key: Option<String>,
) -> ApiResult<CloudImportOutcome> {
    match outcome {
        CloudCommitResult::PrepareDocument {
            document,
            newly_cached: _,
        } => {
            drop(lease);
            Ok(CloudImportOutcome::Prepared {
                slug: pkg_slug,
                title: import_title,
                kind: pkg_kind,
                document,
            })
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
            enqueue_cloud_after_save(
                state,
                actor,
                lease,
                "pattern",
                pattern_id,
                &locale,
                &translation_group_id,
                version,
            )
            .await;
            Ok(CloudImportOutcome::SavedPattern {
                pattern_id,
                slug,
                title,
                locale,
                translation_group_id,
                version,
            })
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
            enqueue_cloud_after_save(
                state,
                actor,
                lease,
                "page",
                entry_id,
                &locale,
                &translation_group_id,
                version,
            )
            .await;
            Ok(CloudImportOutcome::CreatedDraftPage {
                entry_id,
                slug,
                title,
                locale,
                translation_group_id,
                version,
                page_layout_key,
            })
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn enqueue_cloud_after_save(
    state: &AppState,
    actor: &SessionContext,
    lease: crate::operations::MutationLease,
    type_key: &str,
    entry_id: i64,
    locale: &str,
    translation_group_id: &str,
    version: i64,
) {
    let _ = crate::storage::plugin_projections::recompute_entry_projections(
        &state.db,
        &state.hooks,
        entry_id,
    )
    .await;
    state.hooks.enqueue_async(AsyncHookJob {
        event: HookEvent::ContentAfterSave,
        principal: execution_principal_for_actor(actor),
        locale: Some(locale.to_owned()),
        type_key: Some(type_key.to_owned()),
        payload: json!({
            "type_key": type_key,
            "id": entry_id,
            "entry_id": entry_id,
            "operation": "create",
            "version": version,
            "locale": locale,
            "translation_group_id": translation_group_id,
        }),
        dispatch_depth: 0,
        lease,
    });
}

pub async fn cloud_library_import(
    State(state): State<AppState>,
    cloud_lib: Option<Extension<Arc<CloudLibraryService>>>,
    headers: HeaderMap,
    HostJson(req): HostJson<CloudImportRequest>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    let service = resolve_cloud_service(cloud_lib, &state);
    match execute_cloud_import_for_actor(&state, &service, &actor, &req, false).await? {
        CloudImportOutcome::Veto(veto) => Ok(crate::l10n::error_policy::veto_response(
            veto,
            no_store_headers(),
        )),
        other => {
            let status = other.http_status();
            Ok((status, no_store_headers(), Json(other.into_json())).into_response())
        }
    }
}
