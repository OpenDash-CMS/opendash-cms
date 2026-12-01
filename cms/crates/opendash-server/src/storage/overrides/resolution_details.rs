use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct CandidateExplanation {
    pub target_key: String,
    pub reason: &'static str,
}
#[derive(Debug, Clone, Serialize)]
pub struct TemplateResolutionDetails {
    pub requested_key: String,
    pub resolved_root_key: Option<String>,
    pub source_kind: String,
    pub read_only_reason: Option<String>,
    pub candidates: Vec<CandidateExplanation>,
}

pub(super) async fn document_resolution_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    snapshot: &TemplateDocumentResponse,
) -> ApiResult<TemplateResolutionDetails> {
    let chain = build_reset_candidate_chain_in_conn(tx, &snapshot.target).await?;
    let winner = snapshot.effective_source.target_key.as_deref();
    let mut selected = false;
    let mut candidates = Vec::new();
    for candidate in chain {
        let key = candidate.canonical_key().map_err(ApiError::bad_request)?;
        let reason = if winner == Some(key.as_str()) {
            selected = true;
            "selected"
        } else if selected {
            "lower_priority"
        } else if get_raw_override_on_connection(tx, &key)
            .await?
            .is_some_and(|row| row_to_record(row).is_err())
        {
            "incompatible_override"
        } else {
            "absent"
        };
        candidates.push(CandidateExplanation {
            target_key: key,
            reason,
        });
    }
    Ok(TemplateResolutionDetails {
        requested_key: snapshot.canonical_target_key.clone(),
        resolved_root_key: winner.map(str::to_owned),
        source_kind: snapshot.effective_source.kind.to_owned(),
        read_only_reason: (!snapshot.editable).then(|| {
            snapshot
                .diagnostics
                .first()
                .cloned()
                .unwrap_or_else(|| "Open the inherited layout to edit this source.".into())
        }),
        candidates,
    })
}
