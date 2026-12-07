//! Storage preflight and single-`BEGIN IMMEDIATE` atomic commit entrypoints for
//! importing Cloud Template Library packages.

mod commit;

use std::collections::BTreeMap;

use opendash_core::{
    block_schema::RegisteredBlockSchema,
    builder::{BuilderContextTarget, BuilderDocument},
    content::{
        ContentEntryInput, ContentSupport, EffectiveContentSchema, EffectiveFieldStatus, FieldRole,
        PublicExposure,
    },
    registry::RegistryCatalog,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    auth::{Role, SessionContext},
    config::{RecoveryState, RuntimeConfigV1},
    error::{ApiError, ApiResult},
    media::StagedImageUpload,
    storage::{builder as builder_storage, entries},
};

pub use commit::commit_cloud_import_in_tx;
pub(crate) use commit::finalize_validated_document_in_conn;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudImportMode {
    PrepareDocument,
    SavePattern,
    CreateDraftPage,
}

pub struct StagedCloudAsset {
    pub key: String,
    pub raw_sha256: String,
    pub staged: StagedImageUpload,
}

impl StagedCloudAsset {
    pub async fn cleanup_all(items: Vec<Self>) {
        for item in items {
            let _ = tokio::fs::remove_dir_all(&item.staged.stage_dir).await;
        }
    }
}

pub struct CloudImportPreflight {
    pub default_locale: String,
    pub block_catalog: RegistryCatalog<RegisteredBlockSchema>,
    pub allow_unfiltered_html: bool,
    pub page_schema: Option<EffectiveContentSchema>,
    pub page_layout_key: Option<String>,
}

pub enum CloudCommitResult {
    PrepareDocument {
        document: BuilderDocument,
        newly_cached: Vec<(String, String, String)>,
    },
    SavePattern {
        pattern_id: i64,
        slug: String,
        title: String,
        locale: String,
        translation_group_id: String,
        version: i64,
        newly_cached: Vec<(String, String, String)>,
    },
    CreateDraftPage {
        entry_id: i64,
        slug: String,
        title: String,
        locale: String,
        translation_group_id: String,
        version: i64,
        newly_cached: Vec<(String, String, String)>,
    },
}

pub(crate) fn actor_field_role(actor: &SessionContext) -> FieldRole {
    match actor.user.role {
        Role::Admin => FieldRole::Admin,
        Role::Editor => FieldRole::Editor,
    }
}

pub(crate) fn allowed_context_fields(
    schema: &EffectiveContentSchema,
    role: FieldRole,
) -> Vec<String> {
    schema
        .effective_fields
        .iter()
        .filter(|(_, fe)| {
            fe.effective_status == EffectiveFieldStatus::Active
                && fe.definition.effective_acl().0 <= role
                && fe.definition.effective_acl().2 == PublicExposure::Public
        })
        .map(|(k, _)| k.clone())
        .collect()
}

pub async fn list_existing_pattern_slugs(db: &SqlitePool) -> ApiResult<BTreeMap<String, i64>> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, slug
           FROM content_entries
          WHERE content_type_key = 'pattern'
            AND publication_status = 'draft'
            AND trashed_at IS NULL
          ORDER BY id DESC",
    )
    .fetch_all(db)
    .await?;
    let mut map = BTreeMap::new();
    for (id, slug) in rows {
        map.entry(slug).or_insert(id);
    }
    Ok(map)
}

pub async fn verify_active_media_sha_in_conn<'e, E>(
    exec: E,
    media_id: &str,
    expected_decoded_sha256: &str,
) -> ApiResult<bool>
where
    E: sqlx::SqliteExecutor<'e>,
{
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1
           FROM media_assets
          WHERE id = ?
            AND COALESCE(content_sha256, id) = ?
            AND kind = 'image'
            AND lifecycle_state = 'active'
          LIMIT 1",
    )
    .bind(media_id)
    .bind(expected_decoded_sha256)
    .fetch_optional(exec)
    .await?;
    Ok(found.is_some())
}

async fn resolve_cloud_page_layout_in_conn(
    conn: &mut sqlx::SqliteConnection,
    themes_root: &std::path::Path,
    requested_page_layout: Option<&str>,
) -> ApiResult<Option<String>> {
    let requested = requested_page_layout
        .map(str::trim)
        .filter(|key| !key.is_empty());
    if let Some(key) = requested {
        if !opendash_core::id::valid_snake_key(key)
            && !opendash_core::id::valid_kebab_segment_with_limit(key, 64)
        {
            return Err(ApiError::unprocessable("Tên layout/template không hợp lệ."));
        }
    }
    let active = crate::storage::theme::load_active_theme_in_conn(conn, themes_root).await?;
    if let Some(key) = requested {
        let is_declared = active.as_ref().is_some_and(|theme| {
            theme
                .manifest
                .page_layouts
                .iter()
                .any(|layout| layout.key == key)
        });
        if !is_declared {
            return Err(ApiError::unprocessable(
                "Page Layout không có trong theme đang hoạt động.",
            ));
        }
        return Ok(Some(key.to_owned()));
    }
    let default_layout = active.as_ref().and_then(|theme| {
        ["full_width", "full-width"]
            .into_iter()
            .find_map(|candidate| {
                theme
                    .manifest
                    .page_layouts
                    .iter()
                    .any(|layout| layout.key == candidate)
                    .then(|| candidate.to_owned())
            })
    });
    Ok(default_layout)
}

#[allow(clippy::too_many_arguments)]
pub async fn preflight_cloud_import(
    db: &SqlitePool,
    themes_root: &std::path::Path,
    actor: &SessionContext,
    runtime_cfg: &RuntimeConfigV1,
    recovery: &RecoveryState,
    mode: CloudImportMode,
    slug_hint: &str,
    title: &str,
    requested_page_layout: Option<&str>,
) -> ApiResult<CloudImportPreflight> {
    if mode == CloudImportMode::SavePattern && !matches!(actor.user.role, Role::Admin) {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    let mut conn = db.acquire().await?;
    let block_catalog = crate::storage::page::load_unified_block_catalog_in_conn(&mut conn).await?;
    let default_locale =
        crate::storage::settings::get_default_locale_code_in_conn(&mut conn).await?;
    let allow_unfiltered_html = entries::resolve_caller_unfiltered_html_in_conn(
        &mut conn,
        &runtime_cfg.portable,
        recovery.is_safe_mode(),
        actor.user.role,
    )
    .await;

    let (page_schema, page_layout_key) = if mode == CloudImportMode::CreateDraftPage {
        let type_key = "page";
        let effective =
            crate::storage::content::load_effective_content_schema_in_tx(&mut conn, type_key)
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
        let caller_role = actor_field_role(actor);
        entries::check_entry_role_gate_before_lookup(
            &effective,
            type_key,
            caller_role,
            &BTreeMap::new(),
        )?;
        let loc_ctx = entries::build_entry_location_ctx_in_conn(
            &mut conn,
            type_key,
            None,
            &default_locale,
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
        merged_values
            .entry("body".to_owned())
            .or_insert_with(|| Value::String("<p>Draft</p>".to_owned()));
        let probe = ContentEntryInput {
            title: title.to_owned(),
            slug: slug_hint.to_owned(),
            locale: Some(default_locale.clone()),
            values: merged_values,
            term_ids: None,
        };
        if probe
            .validate_against_effective_with_html_policy(
                &effective,
                &loc_ctx,
                None,
                allow_unfiltered_html,
            )
            .is_err()
        {
            return Err(ApiError::unprocessable(
                "Page content type has required custom fields without default values.",
            ));
        }
        let resolved_layout =
            resolve_cloud_page_layout_in_conn(&mut conn, themes_root, requested_page_layout)
                .await?;
        (Some(effective), resolved_layout)
    } else {
        (None, None)
    };

    Ok(CloudImportPreflight {
        default_locale,
        block_catalog,
        allow_unfiltered_html,
        page_schema,
        page_layout_key,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn prepare_document_readonly(
    db: &SqlitePool,
    doc: &BuilderDocument,
    pre_resolved: &BTreeMap<String, (String, String)>,
    block_catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx_target: &BuilderContextTarget,
    allow_unfiltered_html: bool,
    default_locale: &str,
) -> ApiResult<BuilderDocument> {
    let mut conn = db.acquire().await?;
    let mut media_map = BTreeMap::new();
    for (key, (media_id, decoded_sha)) in pre_resolved {
        if !verify_active_media_sha_in_conn(&mut *conn, media_id, decoded_sha).await? {
            return Err(ApiError::conflict(
                "Referenced media changed during import; please retry.",
            ));
        }
        media_map.insert(key.clone(), media_id.clone());
    }
    finalize_validated_document_in_conn(
        &mut conn,
        doc,
        &media_map,
        block_catalog,
        ctx_target,
        allow_unfiltered_html,
        matches!(ctx_target, BuilderContextTarget::Pattern),
        default_locale,
        None,
    )
    .await
}
