use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    seo::SeoMetadataInput,
};
use opendash_core::{
    content::PatchField,
    seo::{SeoAuthoringPatch, SeoProposalAcceptance},
};
use sqlx::SqliteConnection;
use std::collections::BTreeSet;

/// Validates the exact staged values, then resolves the proposal inside the
/// composite writer. Any later validation failure rolls both changes back.
pub async fn accept_proposal_in_conn(
    conn: &mut SqliteConnection,
    actor: &SessionContext,
    id: i64,
    expected: i64,
    schema_token: &str,
    acceptance: &SeoProposalAcceptance,
    metadata_patch: &PatchField<SeoMetadataInput>,
    authoring_patch: &PatchField<SeoAuthoringPatch>,
) -> ApiResult<()> {
    super::require_seo_editor(actor)?;
    let proposal = super::load_proposal_in_conn(conn, &acceptance.id).await?;
    if proposal.entry_id != id {
        return Err(ApiError::not_found("Proposal not found."));
    }
    if proposal.version != acceptance.version {
        return Err(ApiError::precondition_failed("Proposal changed."));
    }
    if proposal.status != "pending" || !proposal.creator_available {
        return Err(ApiError::conflict("Proposal is no longer available."));
    }
    let digest = super::context_digest_in_conn(conn, id, schema_token).await?;
    if proposal.base_entry_version != expected
        || proposal.base_context_digest != digest
        || acceptance.base_context_digest != digest
    {
        return Err(ApiError::conflict("SEO proposal is stale. Refresh."));
    }
    let fields: BTreeSet<&str> = acceptance
        .selected_fields
        .iter()
        .map(String::as_str)
        .collect();
    if fields.is_empty() || fields.len() != acceptance.selected_fields.len() || fields.len() > 7 {
        return Err(ApiError::unprocessable("Select distinct proposed fields."));
    }
    let old = super::metadata_in_conn(conn, id).await?;
    let authoring = super::authoring_in_conn(conn, id).await?;
    let current = super::seo_state_json(&old, &authoring);
    let (suggested_metadata, suggested_authoring) =
        super::merge_metadata(old.clone(), authoring.clone(), &proposal.patch)?;
    let suggested = super::seo_state_json(&suggested_metadata, &suggested_authoring);
    let next_metadata = match metadata_patch {
        PatchField::Omitted => old,
        PatchField::Clear => SeoMetadataInput::default(),
        PatchField::Set(v) => crate::seo::validate_seo_input(v)?,
    };
    let next_authoring = super::merge_authoring(authoring, authoring_patch)?;
    let next = super::seo_state_json(&next_metadata, &next_authoring);
    let patch = serde_json::to_value(&proposal.patch)?;
    for key in fields {
        if patch.get(key).is_none() {
            return Err(ApiError::unprocessable(
                "Selected field is absent from proposal.",
            ));
        }
        if current.get(key) != proposal.before.get(key) {
            return Err(ApiError::conflict("Proposal baseline changed."));
        }
        if suggested.get(key) != next.get(key) {
            return Err(ApiError::unprocessable(
                "Saved SEO differs from the staged proposal. Remove changed fields from acceptance.",
            ));
        }
    }
    sqlx::query("UPDATE seo_proposals SET status='accepted',version=version+1,resolved_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),accepted_fields_json=? WHERE id=? AND version=? AND status='pending'")
        .bind(serde_json::to_string(&acceptance.selected_fields)?).bind(&acceptance.id).bind(acceptance.version).execute(conn).await?;
    Ok(())
}
