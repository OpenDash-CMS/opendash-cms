//! A preview receipt binds the exact candidate AST and its newly introduced dependencies.
use super::*;
use sha2::{Digest, Sha256};

pub(in crate::storage) async fn candidate_fence_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    active: Option<&ActiveTheme>,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    snapshot: &TemplateDocumentResponse,
) -> ApiResult<String> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let source = effective_layout_source_for_candidate(target, &key, active).map(|(html, _)| html);
    let dependencies = dependency_fingerprint(tx, active, Some(document), source, target).await?;
    let bytes = serde_json::to_vec(&(1, &snapshot.source_token, document, dependencies))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
