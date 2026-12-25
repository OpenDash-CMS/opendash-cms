//! Preflight loader for `filter:taxonomy/prepare_save`, keeping `meta.rs` untouched.

use std::collections::BTreeMap;

use opendash_core::{
    content::{
        EffectiveTermSchema, FieldRole, LocationEvalContext, TaxonomyDefinition,
        evaluate_location_rules,
    },
    registry::{DeclarationState, ProviderStatus},
};
use serde_json::Value;
use sqlx::SqlitePool;

use super::{
    TaxonomyTerm, compute_term_schema_token, get_term, load_effective_term_schema_in_tx,
    load_stored_term_values_and_seo_in_conn,
};
use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone)]
pub struct TaxonomySavePreflight {
    pub taxonomy: TaxonomyDefinition,
    pub schema: EffectiveTermSchema,
    pub prior_term: Option<TaxonomyTerm>,
    pub candidate_values: BTreeMap<String, Value>,
    pub server_schema_token: String,
    pub resolved_locale: String,
}

#[allow(clippy::too_many_arguments)]
pub async fn prepare_taxonomy_save_preflight(
    db: &SqlitePool,
    kind_or_term_id: Result<&str, i64>,
    requested_locale: Option<&str>,
    actor_role: FieldRole,
    client_values: Option<&BTreeMap<String, Value>>,
    client_schema_token: Option<&str>,
) -> ApiResult<TaxonomySavePreflight> {
    let mut conn = db.acquire().await?;
    let (schema, prior_term, prior_values, resolved_locale) = match kind_or_term_id {
        Ok(kind) => {
            if !opendash_core::content::valid_content_type_key(kind) {
                return Err(ApiError::bad_request("Khóa taxonomy không hợp lệ."));
            }
            let schema = load_effective_term_schema_in_tx(&mut conn, kind)
                .await?
                .ok_or_else(|| ApiError::bad_request("Taxonomy không tồn tại."))?;
            if schema.taxonomy.provider_status != ProviderStatus::Active
                || schema.taxonomy.declaration_state != DeclarationState::Declared
            {
                return Err(ApiError::conflict("Taxonomy không còn khả dụng."));
            }
            if actor_role == FieldRole::Editor && !schema.taxonomy.settings.editor_can_create_terms
            {
                return Err(ApiError::forbidden(
                    "Editors do not have permission to create terms for this taxonomy.",
                ));
            }
            let loc = crate::storage::settings::resolve_requested_locale_in_conn(
                &mut conn,
                requested_locale,
            )
            .await?;
            (schema, None, BTreeMap::new(), loc)
        }
        Err(term_id) => {
            let term = get_term(db, term_id)
                .await?
                .ok_or_else(|| ApiError::not_found("Không tìm thấy term."))?;
            let loc = term.locale.clone();
            let schema = load_effective_term_schema_in_tx(&mut conn, &term.kind)
                .await?
                .ok_or_else(|| ApiError::not_found("Không tìm thấy taxonomy."))?;
            let (stored_values, _) =
                load_stored_term_values_and_seo_in_conn(&mut conn, term_id).await?;
            (schema, Some(term), stored_values, loc)
        }
    };

    let server_schema_token = compute_term_schema_token(&schema, actor_role);
    let eval_ctx = LocationEvalContext {
        taxonomy_term: Some(schema.taxonomy.key.clone()),
        user_role: actor_role,
        ..Default::default()
    };

    if let Some(patch) = client_values {
        for key in patch.keys() {
            let Some(entry) = schema.effective_fields.get(key) else {
                return Err(ApiError::forbidden(
                    "You do not have permission to update this field.",
                ));
            };
            let Some(grp) = schema
                .attached_groups
                .iter()
                .find(|g| g.group_id == entry.source_id)
            else {
                return Err(ApiError::forbidden("The field group does not exist."));
            };
            if !grp.is_runtime_active() || !evaluate_location_rules(&grp.location, &eval_ctx) {
                return Err(ApiError::forbidden(
                    "You do not have permission to edit the field in this context.",
                ));
            }
            let (_, min_edit, _) = entry.definition.effective_acl();
            if actor_role < min_edit {
                return Err(ApiError::forbidden(
                    "You do not have permission to edit this field.",
                ));
            }
        }
        let token = client_schema_token
            .ok_or_else(|| ApiError::bad_request("schema_token is required to write term meta."))?;
        if token != server_schema_token {
            return Err(ApiError::conflict(
                "schema_token đã thay đổi, giữ bản nhập và tải lại cấu hình.",
            ));
        }
    }

    let mut candidate_values = prior_values;
    if let Some(patch) = client_values {
        for (k, v) in patch {
            if v.is_null() {
                candidate_values.remove(k);
            } else {
                candidate_values.insert(k.clone(), v.clone());
            }
        }
    }

    Ok(TaxonomySavePreflight {
        taxonomy: schema.taxonomy.clone(),
        schema,
        prior_term,
        candidate_values,
        server_schema_token,
        resolved_locale,
    })
}

/// Shared pre-lease `filter:taxonomy/prepare_save`, admitted `create_term_full`, and post-commit
/// `taxonomy/after_save` flow used by REST API v1 and MCP term creation routes.
#[allow(clippy::too_many_arguments)]
pub async fn create_term_with_hooks(
    db: &SqlitePool,
    coordinator: &crate::operations::SiteCoordinator,
    hooks: &crate::hooks::HookDispatcher,
    actor: &crate::auth::SessionContext,
    kind: &str,
    name: &str,
    slug: &str,
    parent_id: Option<i64>,
) -> ApiResult<TaxonomyTerm> {
    let (actor_role, principal) = if actor.user.role == crate::auth::Role::Admin {
        (
            FieldRole::Admin,
            opendash_core::hooks::ExecutionPrincipal::Admin,
        )
    } else {
        (
            FieldRole::Editor,
            opendash_core::hooks::ExecutionPrincipal::Editor,
        )
    };
    let preflight =
        prepare_taxonomy_save_preflight(db, Ok(kind), None, actor_role, None, None).await?;
    let patch = hooks
        .dispatch_taxonomy_prepare_save(crate::hooks::TaxonomyPrepareSaveRequest {
            operation: "create",
            term_id: None,
            kind,
            locale: &preflight.resolved_locale,
            actor_role,
            actor_user_id: actor.user.id,
            schema: &preflight.schema,
            name,
            slug,
            parent_id,
            description: "",
            sort_order: 0,
            featured_image_media_id: None,
            candidate_values: preflight.candidate_values,
        })
        .await?;
    let lease = coordinator
        .admit_mutation()
        .map_err(|_| ApiError::service_unavailable("Site is draining."))?;
    let final_name = patch.name.as_deref().unwrap_or(name);
    let final_slug = patch.slug.as_deref().unwrap_or(slug);
    let final_feat = patch
        .featured_image_media_id
        .as_ref()
        .and_then(|o| o.as_deref());
    let values_opt = (!patch.values_patch.is_empty()).then_some(patch.values_patch);
    let schema_tok_opt = values_opt
        .as_ref()
        .map(|_| preflight.server_schema_token.as_str());
    let term = super::create_term_full(
        db,
        actor,
        kind,
        final_name,
        final_slug,
        parent_id,
        patch.description.as_deref(),
        patch.sort_order,
        None,
        None,
        final_feat,
        values_opt.as_ref(),
        schema_tok_opt,
        None,
    )
    .await?;
    hooks.enqueue_taxonomy_after_save(
        principal,
        "create",
        &term,
        preflight.taxonomy.public,
        actor.user.id,
        lease,
    );
    Ok(term)
}

/// Shared admitted `delete_term` + `taxonomy/after_delete` flow for REST API v1 and MCP routes.
pub async fn delete_term_with_hooks(
    db: &SqlitePool,
    coordinator: &crate::operations::SiteCoordinator,
    hooks: &crate::hooks::HookDispatcher,
    actor: &crate::auth::SessionContext,
    id: i64,
    expected_version: i64,
) -> ApiResult<()> {
    let prior = super::get_term(db, id).await?;
    let is_public = match prior.as_ref() {
        Some(t) => super::get_definition(db, &t.kind)
            .await?
            .is_some_and(|d| d.public),
        None => false,
    };
    let lease = coordinator
        .admit_mutation()
        .map_err(|_| ApiError::service_unavailable("Site is draining."))?;
    super::delete_term(db, actor, id, expected_version).await?;
    if let Some(ref deleted_term) = prior {
        hooks.enqueue_taxonomy_after_delete(
            if actor.user.role == crate::auth::Role::Admin {
                opendash_core::hooks::ExecutionPrincipal::Admin
            } else {
                opendash_core::hooks::ExecutionPrincipal::Editor
            },
            deleted_term,
            is_public,
            actor.user.id,
            lease,
        );
    }
    Ok(())
}
