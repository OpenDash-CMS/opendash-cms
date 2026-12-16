//! Atomic template layout persistence and media projection.
use super::*;

pub(in crate::storage) async fn refresh_override_media_refs_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    override_id: i64,
    document: &BuilderDocument,
) -> ApiResult<()> {
    let refs = builder::resolve_document_media_refs_in_conn(&mut **tx, document).await?;
    sqlx::query("DELETE FROM template_override_media_refs WHERE override_id = ?")
        .bind(override_id)
        .execute(&mut **tx)
        .await?;
    for (role, ids) in [
        ("image", refs.image_ids),
        ("video", refs.video_ids),
        ("poster", refs.poster_image_ids),
    ] {
        for media_id in ids {
            sqlx::query(
                "INSERT INTO template_override_media_refs (override_id, media_id, ref_role)
                 VALUES (?, ?, ?)",
            )
            .bind(override_id)
            .bind(media_id)
            .bind(role)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(in crate::storage) async fn save_typed_override_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    expected_version: Option<i64>,
) -> ApiResult<TemplateOverrideRecord> {
    save_typed_override_with_prior_in_tx(tx, target, document, expected_version, None, false).await
}

pub(in crate::storage) async fn save_typed_override_with_prior_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    expected_version: Option<i64>,
    prior: Option<&BuilderDocument>,
    policy_only: bool,
) -> ApiResult<TemplateOverrideRecord> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let raw = get_raw_override_on_connection(tx, &key).await?;
    let incompatible = raw
        .as_ref()
        .is_some_and(|r| row_to_record(r.clone()).is_err());
    let existing = raw.map(row_for_replacement).transpose()?;
    match (existing.as_ref(), expected_version) {
        (Some(_), None) => {
            return Err(ApiError::precondition_required(
                "If-Match required for existing override.",
            ));
        }
        (Some(row), Some(version)) if row.version != version => {
            return Err(ApiError::precondition_failed("Template override changed."));
        }
        (None, Some(_)) => {
            return Err(ApiError::precondition_failed(
                "Template override no longer exists.",
            ));
        }
        _ => {}
    }
    let effective_prior = existing
        .as_ref()
        .filter(|_| !incompatible)
        .map(|row| &row.document)
        .or_else(|| prior.filter(|_| !incompatible));
    let state = validate_typed_document_in_tx(tx, target, document, effective_prior).await?;
    validate_part_graph_in_tx(tx, target, document).await?;

    let normalized = normalize_template_ast_json(&state, document)?;
    let normalized = BuilderDocument::from_json(normalized.as_bytes())
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    use opendash_core::builder::PolicyIntent;
    let previous = effective_prior
        .map(|p| normalize_template_ast_json(&state, p))
        .transpose()?
        .map(|s| BuilderDocument::from_json(s.as_bytes()))
        .transpose()
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    crate::storage::builder::policy_guard::guard(
        previous.as_ref(),
        Some(&normalized),
        if policy_only {
            PolicyIntent::AdminPolicyOnly
        } else {
            PolicyIntent::Preserve
        },
    )?;
    let ast_json = encode_layout_payload(&normalized, layout_region(target))?;
    let target_json = serde_json::to_string(target)?;
    let active: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT r.theme_id, r.revision_digest
           FROM runtime_theme_selection a
           LEFT JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let scope = active_theme_scope_in_conn(tx).await?;
    if scope.is_empty() {
        return Err(ApiError::bad_request(
            "Studio layouts require an active theme namespace.",
        ));
    }
    let (base_theme_id, base_revision_digest) = if scope.is_empty() {
        active.unwrap_or((None, None))
    } else {
        (Some(scope.clone()), active.and_then(|(_, d)| d))
    };
    let existing_is_same_scope = if let Some(ref row) = existing {
        let row_scope: Option<String> =
            sqlx::query_scalar("SELECT base_theme_scope FROM template_overrides WHERE id = ?")
                .bind(row.id)
                .fetch_optional(&mut **tx)
                .await?;
        row_scope.as_deref() == Some(scope.as_str())
    } else {
        false
    };

    if let Some(ref row) = existing
        && existing_is_same_scope
    {
        let affected = sqlx::query(
            "UPDATE template_overrides SET ast_json = ?, target_json = ?, version = version + 1,
                   base_theme_id = COALESCE(base_theme_id, ?),
                   base_revision_digest = COALESCE(base_revision_digest, ?),
                   updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ? AND version = ? AND base_theme_scope = ?",
        )
        .bind(&ast_json)
        .bind(&target_json)
        .bind(base_theme_id.as_deref())
        .bind(base_revision_digest.as_deref())
        .bind(row.id)
        .bind(row.version)
        .bind(&scope)
        .execute(&mut **tx)
        .await?
        .rows_affected();
        if affected != 1 {
            return Err(ApiError::precondition_failed(
                "Template override changed concurrently.",
            ));
        }
    } else {
        sqlx::query(
            "INSERT INTO template_overrides (
                target_kind, canonical_target_key, base_theme_scope, target_json, ast_json,
                base_theme_id, base_revision_digest, version
             ) VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
        )
        .bind(template_kind_str(target.kind))
        .bind(&key)
        .bind(&scope)
        .bind(&target_json)
        .bind(&ast_json)
        .bind(base_theme_id.as_deref())
        .bind(base_revision_digest.as_deref())
        .execute(&mut **tx)
        .await?;
    }
    let saved = get_typed_override_on_connection(tx, &key)
        .await?
        .ok_or_else(|| ApiError::internal("Template override not readable after save."))?;
    refresh_override_media_refs_in_tx(tx, saved.id, document).await?;
    Box::pin(crate::storage::theme::source_media::replay(tx)).await?;
    Ok(saved)
}
