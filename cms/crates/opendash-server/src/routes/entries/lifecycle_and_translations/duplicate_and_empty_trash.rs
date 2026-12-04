//! Convenience entry actions reuse the authoritative composite/lifecycle paths.
use super::*;
use crate::l10n::host_extractors::{HostJson, HostPath};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuplicateInput {
    #[serde(default)]
    confirm_immediate_duplicate: bool,
}

pub async fn entry_duplicate(
    admission: crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    headers: HeaderMap,
    HostPath((type_key, id)): HostPath<(String, i64)>,
    HostJson(input): HostJson<DuplicateInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    if matches!(type_key.as_str(), "pattern" | "section") {
        return Err(ApiError::forbidden(
            "Entry duplication is unavailable for this type.",
        ));
    }
    let effective = crate::storage::content::load_effective_content_schema(&db, &type_key)
        .await?
        .ok_or_else(|| ApiError::not_found("Content type not found."))?;
    let mut entry = entry_storage::get_entry(&db, &type_key, id)
        .await?
        .ok_or_else(|| ApiError::conflict("Source entry is unavailable or trashed."))?;
    entry_storage::filter_entry_values_for_role(&mut entry, &effective, actor_field_role(&actor));
    let role = actor_field_role(&actor);
    entry.values.retain(|key, _| {
        effective
            .effective_fields
            .get(key)
            .is_some_and(|field| role >= field.definition.effective_acl().1)
    });
    let immediate = effective.base.descriptor.settings.publication
        == opendash_core::content::ContentPublication::Immediate;
    if immediate && !input.confirm_immediate_duplicate {
        return Err(ApiError::conflict(
            "Confirm immediate publication of the duplicate.",
        ));
    }
    let seo = crate::storage::seo::get_entry_seo(&db, &type_key, id).await?;
    let title = format!(
        "{} (Copy)",
        entry.title.chars().take(193).collect::<String>()
    );
    let slug = entry
        .slug
        .chars()
        .take(54)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
        + "-copy";
    let mut payload = json!({
        "expected_schema_token": effective.schema_token, "title": title, "slug": slug, "locale": entry.locale,
        "publication_status": if immediate { "published" } else { "draft" },
        "values": entry.values, "term_ids": entry.term_ids,
        "primary_category_term_id": entry.primary_category_term_id,
        "auto_unique_slug": true, "custom_path": null,
        "page_layout_key": entry.page_layout_key, "custom_template_key": entry.custom_template_key,
        "content_mode": entry.content_mode, "parent_id": entry.parent_id, "menu_order": entry.menu_order,
        "seo": { "title": seo.title, "description": seo.description, "og_image_id": seo.og_image_id, "canonical_url": null, "noindex": seo.noindex }
    });
    if let Some(object) = payload.as_object_mut() {
        object.remove(if type_key == "page" {
            "custom_template_key"
        } else {
            "page_layout_key"
        });
    }
    let composite = serde_json::from_value(payload)
        .map_err(|_| ApiError::internal("Could not prepare duplicate."))?;
    let response = super::entry_composite_create(
        admission,
        State(db),
        State(hooks),
        headers,
        HostPath(type_key),
        HostJson(composite),
    )
    .await?;
    if response.status() != StatusCode::CREATED {
        return Ok(response);
    }
    let (parts, body) = response.into_parts();
    let bytes = axum::body::to_bytes(body, 1024 * 1024)
        .await
        .map_err(|_| ApiError::internal("Could not read duplication result."))?;
    let result: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|_| ApiError::internal("Invalid duplication result."))?;
    let record = result
        .get("entry")
        .cloned()
        .ok_or_else(|| ApiError::internal("Missing duplicate entry."))?;
    Ok((parts.status, parts.headers, Json(record)).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyTrashInput {
    locale: Option<String>,
    #[serde(default)]
    retained_trash: bool,
}

pub async fn entry_empty_trash(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(plugins): State<Arc<crate::plugin::PluginManager>>,
    headers: HeaderMap,
    HostPath(type_key): HostPath<String>,
    HostJson(input): HostJson<EmptyTrashInput>,
) -> ApiResult<Response> {
    let actor = crate::auth::require_admin_with_csrf(&headers, &db).await?;
    crate::auth::forbid_bearer_token(&actor)?;
    valid_type_key(&type_key)?;
    if matches!(type_key.as_str(), "pattern" | "section") {
        return Err(ApiError::forbidden("Unsupported content type."));
    }
    if headers.get("x-confirm-purge").and_then(|h| h.to_str().ok()) != Some("true") {
        return Err(ApiError::bad_request(
            "Explicit purge confirmation required.",
        ));
    }
    let locale = match input.locale.as_deref() {
        None | Some("all") => None,
        Some(raw) => {
            Some(crate::storage::settings::resolve_requested_locale(&db, Some(raw)).await?)
        }
    };
    let candidates =
        crate::storage::entry_lifecycle::empty_trash_candidates(&db, &type_key, locale.as_deref())
            .await?;
    let mut purged_count = 0;
    let mut skipped = Vec::new();
    for batch in candidates.chunks(50) {
        for (id, version) in batch {
            use crate::storage::entry_lifecycle::*;
            let cmd = LifecycleCommand {
                operation: LifecycleOperation::Purge,
                type_key: type_key.clone(),
                entry_id: *id,
                expected_version: *version,
            };
            let authority = LifecycleAuthority {
                session: &actor,
                plugin_fence: None,
                confirmation: LifecycleConfirmationEvidence::ExplicitPurge {
                    type_key: type_key.clone(),
                    entry_id: *id,
                    expected_version: *version,
                    session_token_hash: actor.token_hash.clone(),
                },
                scope: if input.retained_trash {
                    LifecycleScope::RetainedAdmin
                } else {
                    LifecycleScope::Ordinary
                },
            };
            match purge_empty_trash_entry(&db, &cmd, &authority, &plugins).await {
                Ok(receipt) => {
                    purged_count += 1;
                    hooks.enqueue_entry_lifecycle_hooks(
                        execution_principal_for_actor(&actor),
                        &receipt,
                        lease.clone(),
                    );
                }
                Err(err) => skipped.push(json!({"id": id, "reason": err.1})),
            }
        }
    }
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"purged_count": purged_count, "skipped": skipped})),
    )
        .into_response())
}
