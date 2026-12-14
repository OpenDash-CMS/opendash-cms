//! Reuse Studio validation without opening a transaction or committing individual targets.
use super::*;

pub(in crate::storage) async fn demo_baseline(
    tx: &mut Transaction<'_, Sqlite>,
    root: &Path,
    active: &ActiveTheme,
    key: &str,
    export: bool,
) -> ApiResult<TemplateDocumentResponse> {
    let target = target_from_key(key)?;
    if target.entry_id.is_some()
        || target.term_id.is_some()
        || target.canonical_key().map_err(ApiError::bad_request)? != key
    {
        return Err(ApiError::bad_request("Invalid portable target"));
    }
    let baseline = template_document_in_tx(tx, root, &target).await?;
    if !baseline.editable
        || !baseline.diagnostics.is_empty()
        || baseline.resolved_root_key.as_deref() != Some(key)
        || baseline.active_theme_id.as_deref() != Some(active.manifest.theme_id.as_str())
        || baseline.revision_digest.as_deref() != Some(active.revision_digest.as_str())
        || export != baseline.override_id.is_some()
        || (export && baseline.effective_source.kind != "db_override")
        || base_theme_document_in_conn(tx, &target, Some(active))
            .await?
            .is_none()
    {
        return Err(ApiError::bad_request("Unavailable or conflicting layout"));
    }
    Ok(baseline)
}

pub(in crate::storage) async fn demo_candidate(
    tx: &mut Transaction<'_, Sqlite>,
    active: &ActiveTheme,
    snapshot: &TemplateDocumentResponse,
    document: &BuilderDocument,
) -> ApiResult<String> {
    candidate_fence_in_tx(tx, Some(active), &snapshot.target, document, snapshot).await
}

pub(in crate::storage) async fn demo_validate(
    tx: &mut Transaction<'_, Sqlite>,
    active: &ActiveTheme,
    snapshot: &TemplateDocumentResponse,
    document: &BuilderDocument,
) -> ApiResult<()> {
    builder::validate_media_refs_in_tx(tx, document).await?;
    let issues = document_issues_in_tx(
        tx,
        &snapshot.target,
        document,
        snapshot.document.as_ref(),
        Some(active),
    )
    .await?;
    if !issues.is_empty() {
        return Err(ApiError::bad_request("Invalid Studio layout"));
    }
    validate_effective_part_graph_in_tx(tx, &snapshot.target, document, Some(active)).await?;
    validate_effective_roles_in_tx(tx, &snapshot.target, document, Some(active)).await
}
