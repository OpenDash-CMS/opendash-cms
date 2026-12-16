use super::*;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize)]
pub struct TemplateDocumentResponse {
    pub target: TemplateCandidate,
    pub canonical_target_key: String,
    pub resolved_root_key: Option<String>,
    pub region_key: Option<String>,
    pub effective_source: EffectiveSourceDescriptor,
    pub editable: bool,
    pub document: Option<BuilderDocument>,
    pub override_id: Option<i64>,
    pub version: Option<i64>,
    pub active_theme_id: Option<String>,
    pub revision_digest: Option<String>,
    pub source_token: String,
    pub own_source_token: String,
    pub diagnostics: Vec<String>,
    pub references: Vec<PartReference>,
    pub edit_policy: opendash_core::builder::TemplateEditPolicy,
    pub part_editor: Option<opendash_core::theme::ThemePartEditor>,
    pub inherited_target_key: Option<String>,
    pub parent_usage: Option<PartUsage>,
    pub resolution: Option<TemplateResolutionDetails>,
}

fn hex_digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn source_token(
    target: &str,
    region: Option<&str>,
    source: Option<&str>,
    active: Option<&ActiveTheme>,
    kind: &str,
    row: Option<&TemplateOverrideRecord>,
    scope: &str,
) -> String {
    // JSON array is an unambiguous canonical versioned tuple. Absent markers
    // remain JSON null, including the initial row identity/version.
    let tuple = serde_json::json!([
        2,
        target,
        region,
        source.map(|s| hex_digest(s.as_bytes())),
        (!scope.is_empty()).then_some(scope),
        active.map(|a| a.revision_digest.as_str()),
        kind,
        row.map(|r| r.id),
        row.map(|r| r.version)
    ]);
    hex_digest(
        serde_json::to_string(&tuple)
            .expect("JSON tuple")
            .as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_token_is_canonical_and_fences_region_source_and_unavailable_scope() {
        let token = |region, source, scope| {
            source_token("single", region, source, None, "active_theme", None, scope)
        };
        let a = token(Some("main"), Some("root-a"), "theme-a");
        assert_eq!(a.len(), 64);
        assert!(
            a.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_ne!(a, token(None, Some("root-a"), "theme-a"));
        assert_ne!(a, token(Some("main"), Some("root-b"), "theme-a"));
        assert_ne!(
            token(Some("main"), None, "theme-a"),
            token(Some("main"), None, "theme-b")
        );
    }
}

pub(in crate::storage) async fn base_theme_document_in_conn(
    conn: &mut SqliteConnection,
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
) -> ApiResult<Option<BuilderDocument>> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let Some((source, _)) = effective_layout_source_for_candidate(target, &key, active) else {
        if active.is_some()
            && is_commerce_shop_target(target)
            && crate::storage::settings::is_commerce_enabled_in_conn(conn).await?
        {
            return Ok(Some(default_commerce_shop_document()));
        }
        return Ok(None);
    };
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(conn).await?;
    let ctx = crate::theme::builder_context_for_manifest(target, active.map(|a| &a.manifest));
    if target.kind == TemplateCandidateKind::Part {
        if active.is_some_and(|a| {
            crate::theme::is_builder_part(a, target.part_key.as_deref().unwrap_or(""))
        }) {
            Ok(
                crate::theme::parse_theme_block_part_preserving_inactive(source, &schemas, &ctx)
                    .ok(),
            )
        } else {
            Ok(None)
        }
    } else {
        Ok(
            crate::theme::parse_optional_layout_region_preserving_inactive(source, &schemas, &ctx)
                .ok()
                .flatten()
                .map(|parsed| parsed.document),
        )
    }
}

pub(in crate::storage) async fn effective_prior_document_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
) -> ApiResult<Option<BuilderDocument>> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    if let Some(existing) = get_typed_override_on_connection(tx, &key).await? {
        return Ok(Some(existing.document));
    }
    base_theme_document_in_conn(&mut **tx, target, active).await
}

pub(in crate::storage) async fn template_document_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    themes_root: &Path,
    target: &TemplateCandidate,
) -> ApiResult<TemplateDocumentResponse> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let active = theme::load_active_theme_in_conn(&mut **tx, themes_root).await?;
    let scope = active_theme_scope_in_conn(&mut **tx).await?;
    let active = active
        .filter(|a| a.manifest.theme_id == scope && !scope.is_empty() && a.is_render_source());
    let effective_pair = effective_layout_source_for_candidate(target, &key, active.as_ref());
    let is_theme_source = effective_pair.is_some_and(|(_, from_theme)| from_theme);
    let is_core_layout = effective_pair.is_some_and(|(_, from_theme)| !from_theme);
    let has_layout_source = effective_pair.is_some();
    let source = effective_pair.map(|(html, _)| html);
    let virtual_shop = !has_layout_source
        && active.is_some()
        && is_commerce_shop_target(target)
        && crate::storage::settings::is_commerce_enabled_in_conn(&mut **tx).await?;
    let effective_source_html = source.or_else(|| virtual_shop.then(|| commerce_shop_shell_html()));
    let raw = get_raw_override_on_connection(&mut **tx, &key).await?;
    let incompatible = raw
        .as_ref()
        .is_some_and(|r| row_to_record(r.clone()).is_err());
    let identity = raw.clone().map(row_for_replacement).transpose()?;
    let row = if active.is_some()
        && (has_layout_source || virtual_shop || target.kind == TemplateCandidateKind::Part)
    {
        raw.and_then(|r| row_to_record(r).ok())
    } else {
        None
    };
    let kind = if incompatible {
        "incompatible_override"
    } else if row.is_some() {
        "db_override"
    } else if is_theme_source {
        "active_theme"
    } else {
        "core_fallback"
    };
    let token = source_token(
        &key,
        layout_region(target),
        effective_source_html,
        active.as_ref(),
        kind,
        identity.as_ref(),
        &scope,
    );
    let mut diagnostics = Vec::new();
    if incompatible {
        diagnostics.push("Stored template override is incompatible with layout version 2; explicit replacement or reset is required.".into());
    }
    let document = if let Some(row) = &row {
        Some(row.document.clone())
    } else if let Some(source) = source {
        let schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
        let ctx = crate::theme::builder_context_for_manifest(
            target,
            active.as_ref().map(|a| &a.manifest),
        );
        if target.kind == TemplateCandidateKind::Part {
            if active.as_ref().is_some_and(|a| {
                crate::theme::is_builder_part(a, target.part_key.as_deref().unwrap_or(""))
            }) {
                match crate::theme::parse_theme_block_part_preserving_inactive(
                    source, &schemas, &ctx,
                ) {
                    Ok(doc) => Some(doc),
                    Err(e) => {
                        diagnostics.push(e.to_string());
                        None
                    }
                }
            } else {
                diagnostics.push("Theme part has no editable block definition.".into());
                None
            }
        } else {
            match crate::theme::parse_optional_layout_region_preserving_inactive(
                source, &schemas, &ctx,
            ) {
                Ok(Some(parsed)) => Some(parsed.document),
                Ok(None) => {
                    diagnostics.push(
                        "Template uses pure MiniJinja without od:layout region; visual layout editing is unavailable."
                            .into(),
                    );
                    None
                }
                Err(e) => {
                    diagnostics.push(e.to_string());
                    None
                }
            }
        }
    } else if virtual_shop {
        Some(default_commerce_shop_document())
    } else {
        diagnostics.push("No declared full theme root; core fallback is read-only.".into());
        None
    };
    let own_source_token = token.clone();
    let dependencies = dependency_fingerprint(
        tx,
        active.as_ref(),
        document.as_ref(),
        effective_source_html,
        target,
    )
    .await?;
    let token = hex_digest(serde_json::to_string(&(3, token, dependencies))?.as_bytes());
    let references = template_references(
        target,
        effective_source_html,
        document.as_ref(),
        active.as_ref(),
    )?;
    let mut effective_source = if let Some(r) = &row {
        TemplateResolution::DbOverride(r.clone()).effective_source()
    } else if is_theme_source {
        TemplateResolution::ActiveTheme {
            target_key: key.clone(),
            html: String::new(),
        }
        .effective_source()
    } else if is_core_layout {
        TemplateResolution::CorePageLayout {
            target_key: key.clone(),
            html: String::new(),
        }
        .effective_source()
    } else {
        TemplateResolution::CoreFallback.effective_source()
    };
    let mut inherited_target_key = None;
    if !has_layout_source && !virtual_shop && target.kind != TemplateCandidateKind::Part {
        let chain = build_reset_candidate_chain_in_conn(&mut **tx, target).await?;
        let resolution = resolve_template_2axis_on_connection(
            &mut **tx,
            &chain,
            active.as_ref().map(|a| &a.templates),
            active.as_ref().map(|a| &a.parts),
            active.as_ref().map(|a| &a.page_layouts),
        )
        .await?;
        let winner = resolution.effective_source();
        if winner
            .target_key
            .as_ref()
            .is_some_and(|winner| winner != &key)
        {
            inherited_target_key = winner.target_key.clone();
            effective_source = winner;
        }
    }
    Ok(TemplateDocumentResponse {
        target: target.clone(),
        canonical_target_key: key.clone(),
        resolved_root_key: effective_source_html.map(|_| key),
        region_key: layout_region(target).map(str::to_owned),
        editable: document.is_some(),
        document,
        effective_source,
        override_id: identity.as_ref().map(|r| r.id),
        version: identity.as_ref().map(|r| r.version),
        active_theme_id: (!scope.is_empty()).then_some(scope),
        revision_digest: active.as_ref().map(|a| a.revision_digest.clone()),
        source_token: token,
        own_source_token,
        diagnostics,
        references,
        inherited_target_key,
        parent_usage: None,
        resolution: None,
        edit_policy: edit_policy(target, active.as_ref()),
        part_editor: active
            .as_ref()
            .and_then(|a| {
                target
                    .part_key
                    .as_ref()
                    .and_then(|k| a.manifest.part_editor.get(k))
            })
            .cloned(),
    })
}

pub async fn get_template_document(
    db: &SqlitePool,
    themes_root: &Path,
    target: &TemplateCandidate,
    preview_locale: Option<&str>,
) -> ApiResult<TemplateDocumentResponse> {
    let mut tx = db.begin().await?;
    settings::resolve_requested_locale_in_conn(&mut *tx, preview_locale).await?;
    let mut response = template_document_in_tx(&mut tx, themes_root, target).await?;
    response.resolution = Some(document_resolution_in_tx(&mut tx, &response).await?);
    if target.kind == TemplateCandidateKind::Part {
        let active = theme::load_active_theme_in_conn(&mut tx, themes_root).await?;
        let active = active.filter(|theme| {
            theme.is_render_source()
                && response.active_theme_id.as_deref() == Some(theme.manifest.theme_id.as_str())
        });
        response.parent_usage = part_usage_in_tx(&mut tx, target, active.as_ref()).await?;
    }
    tx.commit().await?;
    Ok(response)
}
fn validate_token(token: &str, expected: &str) -> ApiResult<()> {
    if token.is_empty() {
        return Err(ApiError::precondition_required("source_token required."));
    }
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(ApiError::bad_request("Malformed source_token."));
    }
    if token != expected {
        return Err(ApiError::precondition_failed(
            "Template source changed; reload while keeping the local draft.",
        ));
    }
    Ok(())
}
pub enum TemplateOverrideWriteOutcome {
    Saved(TemplateOverrideRecord),
    Invalid(Vec<opendash_core::builder::TemplateEditIssue>),
}
/// Compatibility for internal callers; HTTP uses the structured outcome below.
#[allow(clippy::too_many_arguments)]
pub async fn save_typed_override_fenced(
    db: &SqlitePool,
    themes_root: &Path,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    expected_version: Option<i64>,
    token: &str,
    region_key: Option<&str>,
) -> ApiResult<TemplateOverrideRecord> {
    match save_typed_override_outcome_fenced(
        db,
        themes_root,
        target,
        document,
        expected_version,
        token,
        region_key,
        None,
        false,
    )
    .await?
    {
        TemplateOverrideWriteOutcome::Saved(record) => Ok(record),
        TemplateOverrideWriteOutcome::Invalid(issues) => Err(ApiError::bad_request(
            issues
                .first()
                .map(|issue| issue.message_key.clone())
                .unwrap_or_default(),
        )),
    }
}
#[allow(clippy::too_many_arguments)]
pub async fn save_typed_override_outcome_fenced(
    db: &SqlitePool,
    themes_root: &Path,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    expected_version: Option<i64>,
    token: &str,
    region_key: Option<&str>,
    candidate_token: Option<&str>,
    policy_only: bool,
) -> ApiResult<TemplateOverrideWriteOutcome> {
    if region_key != layout_region(target) {
        return Err(ApiError::bad_request(
            "Target does not own the submitted region.",
        ));
    }
    check_preview_images(db, document).await?;
    // Reserve the writer before reading the CAS/source snapshot. Derived
    // background commits must not invalidate a deferred write upgrade.
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let snapshot = template_document_in_tx(&mut tx, themes_root, target).await?;
    validate_token(token, &snapshot.source_token)?;
    if snapshot.revision_digest.is_none()
        || (target.kind != TemplateCandidateKind::Part && snapshot.resolved_root_key.is_none())
    {
        return Err(ApiError::bad_request(
            "Read-only core fallback cannot own a theme override.",
        ));
    }
    let active = theme::load_active_theme_in_conn(&mut *tx, themes_root).await?;
    let mut issues = document_issues_in_tx(
        &mut tx,
        target,
        document,
        snapshot.document.as_ref(),
        active.as_ref(),
    )
    .await?;
    if issues.is_empty() {
        for result in [
            validate_effective_part_graph_in_tx(&mut tx, target, document, active.as_ref()).await,
            validate_effective_roles_in_tx(&mut tx, target, document, active.as_ref()).await,
        ] {
            match result {
                Ok(()) => {}
                Err(ApiError(axum::http::StatusCode::BAD_REQUEST, message)) => {
                    issues.push(opendash_core::builder::TemplateEditIssue::blocking(
                        "template_part_graph_invalid",
                        None,
                        message.to_string(),
                    ))
                }
                Err(error) => return Err(error),
            }
        }
    }
    if !issues.is_empty() {
        return Ok(TemplateOverrideWriteOutcome::Invalid(issues));
    }
    if let Some(receipt) = candidate_token {
        let expected = candidate_fence_in_tx(
            &mut tx,
            active.as_ref(),
            target,
            if policy_only {
                snapshot.document.as_ref().ok_or_else(|| {
                    ApiError::precondition_failed("Missing template policy baseline.")
                })?
            } else {
                document
            },
            &snapshot,
        )
        .await?;
        validate_token(receipt, &expected)?;
    }
    let mut saved = save_typed_override_with_prior_in_tx(
        &mut tx,
        target,
        document,
        expected_version,
        snapshot.document.as_ref(),
        policy_only,
    )
    .await?;
    let saved_snapshot = template_document_in_tx(&mut tx, themes_root, target).await?;
    saved.source_token = Some(saved_snapshot.source_token);
    saved.own_source_token = Some(saved_snapshot.own_source_token);
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(TemplateOverrideWriteOutcome::Saved(saved))
}
pub async fn delete_override_fenced(
    db: &SqlitePool,
    themes_root: &Path,
    id: i64,
    expected_version: Option<i64>,
    token: &str,
) -> ApiResult<ResetTemplateOutcome> {
    let version = expected_version
        .ok_or_else(|| ApiError::precondition_required("If-Match required for reset."))?;
    // Reserve the writer before reading the CAS/source snapshot. Derived
    // background commits must not invalidate a deferred write upgrade.
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let scope = active_theme_scope_in_conn(&mut *tx).await?;
    let row:Option<OverrideRow>=sqlx::query_as("SELECT id,target_kind,canonical_target_key,target_json,ast_json,version,base_theme_id,base_revision_digest,updated_at FROM template_overrides WHERE id=? AND base_theme_scope=? AND base_theme_scope<>''")
        .bind(id).bind(&scope).fetch_optional(&mut *tx).await?;
    let row = row.map(row_for_replacement).transpose()?.ok_or_else(|| {
        ApiError::precondition_failed("Template override does not belong to active theme.")
    })?;
    let before = template_document_in_tx(&mut tx, themes_root, &row.target).await?;
    validate_token(token, &before.source_token)?;
    if row.version != version {
        return Err(ApiError::precondition_failed("Template override changed."));
    }
    let affected = sqlx::query(
        "DELETE FROM template_overrides WHERE id=? AND version=? AND base_theme_scope=?",
    )
    .bind(id)
    .bind(version)
    .bind(&scope)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if affected != 1 {
        return Err(ApiError::precondition_failed(
            "Template override changed concurrently.",
        ));
    }
    let next = template_document_in_tx(&mut tx, themes_root, &row.target).await?;
    crate::storage::builder::policy_guard::guard(
        before.document.as_ref(),
        next.document.as_ref(),
        opendash_core::builder::PolicyIntent::Preserve,
    )?;
    Box::pin(crate::storage::theme::source_media::replay(&mut tx)).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(ResetTemplateOutcome {
        reset_id: id,
        canonical_target_key: row.canonical_target_key,
        next_effective_source: next.effective_source,
    })
}
