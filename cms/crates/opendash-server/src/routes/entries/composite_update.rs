use super::*;
use crate::l10n::host_extractors::{HostJson, HostPath};

pub async fn entry_composite_update(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<crate::app::AppState>,
    State(hooks): State<Arc<HookDispatcher>>,
    headers: HeaderMap,
    HostPath((type_key, id)): HostPath<(String, i64)>,
    HostJson(mut input): HostJson<entry_storage::CompositeEntrySaveInput>,
) -> ApiResult<Response> {
    let db = state.db.clone();
    let actor = require_session_with_csrf(&headers, &db).await?;
    valid_type_key(&type_key)?;
    let before_status = entry_storage::get_entry(&db, &type_key, id)
        .await?
        .map(|e| e.publication_status);
    let mut plan = entry_storage::prepare_composite_entry_save_with_policy(
        &db,
        &actor,
        &type_key,
        Some(id),
        &input,
        &state.runtime_config.portable,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let actor_role = actor_field_role(&actor);
    if let Some(eff) =
        crate::storage::content::load_effective_content_schema(&db, &type_key).await?
    {
        let prepare_payload = json!({
            "operation": "update",
            "type_key": &type_key,
            "entry_id": id,
            "locale": &plan.locale,
            "title": &plan.merged_input.title,
            "slug": &plan.merged_input.slug,
            "candidate_values": &plan.merged_input.values,
            "term_ids": &plan.merged_input.term_ids,
        });
        let patch = match hooks
            .dispatch_content_prepare_save(&type_key, actor_role, &eff, prepare_payload)
            .await
        {
            Ok(patch) => patch,
            Err(error) => return Ok(error.into_response()),
        };
        if apply_prepare_save_patch_to_composite_input(&mut input, patch) {
            plan = entry_storage::prepare_composite_entry_save_with_policy(
                &db,
                &actor,
                &type_key,
                Some(id),
                &input,
                &state.runtime_config.portable,
                state.recovery.is_safe_mode(),
            )
            .await?;
        }
    }
    let candidate = json!({
        "operation": "update",
        "type_key": &type_key,
        "entry_id": id,
        "expected_version": input.expected_version,
        "locale": &plan.locale,
        "translation_group_id": &plan.translation_group_id,
        "title": &plan.merged_input.title,
        "slug": &plan.merged_input.slug,
        "candidate_values": &plan.merged_input.values,
        "term_ids": &plan.merged_input.term_ids,
    });
    if let Err(veto) = hooks
        .dispatch_content_before_save_for_actor(&type_key, actor_role, candidate)
        .await
    {
        return Ok(crate::l10n::error_policy::veto_response(
            veto,
            axum::http::HeaderMap::new(),
        ));
    }
    let result =
        entry_storage::commit_composite_entry_save(&db, &actor, &type_key, Some(id), &input, &plan)
            .await?;
    crate::storage::plugin_projections::recompute_entry_projections(&db, &hooks, result.entry.id)
        .await?;
    if result.entry.publication_status == "published" {
        crate::routes::public_content::warm::entry(result.entry.id)
    } else if before_status.as_deref() == Some("published") {
        crate::routes::public_content::warm::home()
    }
    let principal = execution_principal_for_actor(&actor);
    if before_status.as_deref() != Some(result.entry.publication_status.as_str()) {
        let pub_event = if result.entry.publication_status == "published" {
            opendash_core::hooks::HookEvent::ContentAfterPublish
        } else {
            opendash_core::hooks::HookEvent::ContentAfterUnpublish
        };
        hooks.enqueue_async(crate::hooks::AsyncHookJob {
            event: pub_event,
            principal,
            locale: Some(result.entry.locale.clone()),
            type_key: Some(type_key.clone()),
            payload: json!({
                "type_key": &type_key,
                "id": result.entry.id,
                "entry_id": result.entry.id,
                "version": result.entry.version,
                "locale": &result.entry.locale,
                "publication_status": &result.entry.publication_status,
                "translation_group_id": &result.entry.translation_group_id,
            }),
            dispatch_depth: 0,
            lease: lease.clone(),
        });
    }
    hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event: opendash_core::hooks::HookEvent::ContentAfterSave,
        principal,
        locale: Some(result.entry.locale.clone()),
        type_key: Some(type_key.clone()),
        payload: json!({
            "type_key": &type_key,
            "id": result.entry.id,
            "entry_id": result.entry.id,
            "operation": "update",
            "version": result.entry.version,
            "locale": &result.entry.locale,
            "translation_group_id": &result.entry.translation_group_id,
        }),
        dispatch_depth: 0,
        lease,
    });
    hooks.notify_hub_cpt_if_applicable(&type_key);
    Ok(([(header::ETAG, etag(result.entry.version))], Json(result)).into_response())
}
