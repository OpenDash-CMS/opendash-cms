//! Server-owned editor context; database access stays within storage.
use super::*;
use opendash_core::builder::{TemplateEditIssue, TemplateEditPolicy};

pub(in crate::storage) async fn current_editor_context(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
) -> ApiResult<BuilderContextTarget> {
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
        && let Ok(Some(snapshot)) = dev.load_dev_theme()
    {
        return Ok(crate::theme::builder_context_for_manifest(
            target,
            Some(&snapshot.manifest),
        ));
    }
    let Some(resolved) =
        crate::storage::theme::resolve_live_manifest_in_conn(&mut **tx, None).await?
    else {
        return Ok(crate::theme::builder_context_for_manifest(target, None));
    };
    Ok(crate::theme::builder_context_for_manifest(
        target,
        resolved.manifest.as_ref(),
    ))
}

pub(in crate::storage) fn edit_policy(
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
) -> TemplateEditPolicy {
    let context = crate::theme::builder_context_for_manifest(target, active.map(|a| &a.manifest));
    let role = match context {
        BuilderContextTarget::Part { data_context, .. } => data_context,
        _ => crate::theme::target_data_context(target).into(),
    };
    let mut policy = TemplateEditPolicy::for_target(target.kind, &role);
    if target.kind == TemplateCandidateKind::Part
        && let Some(key @ ("header" | "footer")) = target.part_key.as_deref()
    {
        policy.allowed_root_tags.push(key.into());
    }
    policy
}

pub(in crate::storage) async fn document_issues_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    prior: Option<&BuilderDocument>,
    active: Option<&ActiveTheme>,
) -> ApiResult<Vec<TemplateEditIssue>> {
    let catalog = crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
    let ctx = current_editor_context(tx, target).await?;
    let html_policy = crate::storage::settings::effective_unfiltered_html_policy_in_conn(
        &mut **tx,
        &opendash_core::backup::PortableRuntimeConfigV1::default(),
        false,
    )
    .await;
    Ok(
        opendash_core::builder::validate_template_edit_with_html_policy(
            document,
            &edit_policy(target, active),
            &catalog,
            &ctx,
            prior,
            html_policy.allows_admin_role(true),
        ),
    )
}

/// Check the active root and every effective caller when changing a shared part.
pub(in crate::storage) async fn validate_effective_roles_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    active: Option<&ActiveTheme>,
) -> ApiResult<()> {
    let Some(active) = active else {
        return Ok(());
    };
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
    let records = list_overrides_in_conn(&mut **tx).await?;
    let mut overrides: BTreeMap<String, BuilderDocument> = records
        .into_iter()
        .map(|r| (r.canonical_target_key, r.document))
        .collect();
    overrides.insert(
        target.canonical_key().map_err(ApiError::bad_request)?,
        document.clone(),
    );
    let url_policy = active_theme_url_policy(Some(active))?;
    let mut edges = BTreeMap::new();
    let mut docs = BTreeMap::new();
    for (key, source) in &active.parts {
        let part_target = TemplateCandidate {
            part_key: Some(key.clone()),
            ..candidate(TemplateCandidateKind::Part)
        };
        let doc = overrides
            .get(&format!("part:{key}"))
            .cloned()
            .or(theme_part_document(Some(active), &part_target, &schemas)?);
        let children = if let Some(doc) = &doc {
            document_parts_and_slot_count_with_schemas(doc, &schemas)?.0
        } else {
            template_sec::preview_template_part_keys_with_loader(
                key,
                source,
                &active.loader_templates,
                &url_policy,
            )
            .map_err(ApiError::bad_request)?
        };
        edges.insert(key.clone(), children);
        if let Some(doc) = doc {
            docs.insert(key.clone(), doc);
        }
    }
    let mut roots = Vec::new();
    for decl in &active.manifest.templates {
        let key = decl.canonical_key().map_err(ApiError::bad_request)?;
        if let Some(source) = active.templates.get(&key) {
            roots.push((decl.candidate(), source.as_str()));
        }
    }
    for layout in opendash_core::theme::merged_page_layouts(Some(&active.manifest)) {
        let target_candidate = TemplateCandidate {
            layout_key: Some(layout.key),
            ..candidate(TemplateCandidateKind::PageLayout)
        };
        let key = target_candidate
            .canonical_key()
            .map_err(ApiError::bad_request)?;
        if let Some((source, _)) =
            effective_layout_source_for_candidate(&target_candidate, &key, Some(active))
        {
            roots.push((target_candidate, source));
        }
    }
    for (root, source) in roots {
        let key = root.canonical_key().map_err(ApiError::bad_request)?;
        let root_ctx = crate::theme::builder_context_for_target(&root);
        let doc = if let Some(doc) = overrides.get(&key) {
            Some(doc.clone())
        } else {
            crate::theme::parse_optional_layout_region_preserving_inactive(
                source, &schemas, &root_ctx,
            )
            .map_err(|e| ApiError::bad_request(e.to_string()))?
            .map(|p| p.document)
        };
        let mut children = doc
            .as_ref()
            .map(|d| document_parts_and_slot_count_with_schemas(d, &schemas))
            .transpose()?
            .map_or_else(Vec::new, |(edges, _)| edges);
        // Shell calls remain real graph edges although they are outside main.
        children.extend(
            template_sec::preview_template_part_keys_with_loader(
                &key,
                &crate::theme::prepare_template_root_for_compile(source)
                    .map_err(ApiError::bad_request)?
                    .replace("{{ od_content() }}", ""),
                &active.loader_templates,
                &url_policy,
            )
            .map_err(ApiError::bad_request)?,
        );
        let mut pending = vec![(
            crate::theme::target_data_context(&root).to_owned(),
            children,
            0,
        )];
        let mut count = 0;
        while let Some((role, children, depth)) = pending.pop() {
            for child in children {
                count += 1;
                if depth >= 8 || count > 128 {
                    return Err(ApiError::bad_request("Part context graph limit exceeded"));
                }
                let role = crate::theme::validate_part_role_edge(&active.manifest, &role, &child)
                    .map_err(ApiError::bad_request)?;
                if let Some(doc) = docs.get(&child) {
                    let ctx = BuilderContextTarget::Part {
                        part_key: child.clone(),
                        data_context: role.clone(),
                        caller_tokens: crate::theme::caller_tokens(&root_ctx),
                    };
                    let html_policy =
                        crate::storage::settings::effective_unfiltered_html_policy_in_conn(
                            &mut **tx,
                            &opendash_core::backup::PortableRuntimeConfigV1::default(),
                            false,
                        )
                        .await;
                    doc.validate_for_save_with_html_policy(
                        &schemas,
                        &ctx,
                        Some(doc),
                        html_policy.allows_admin_role(true),
                    )
                    .map_err(|e| ApiError::bad_request(e.to_string()))?;
                }
                pending.push((
                    role,
                    edges.get(&child).cloned().unwrap_or_default(),
                    depth + 1,
                ));
            }
        }
    }
    Ok(())
}

pub(in crate::storage) async fn dependency_fingerprint(
    tx: &mut Transaction<'_, Sqlite>,
    active: Option<&ActiveTheme>,
    document: Option<&BuilderDocument>,
    source: Option<&str>,
    target: &TemplateCandidate,
) -> ApiResult<String> {
    use sha2::{Digest, Sha256};
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(&schemas)?);
    let mut initial = match document {
        Some(doc) => document_parts_and_slot_count_with_schemas(doc, &schemas)?.0,
        None => Vec::new(),
    };
    if let Some(source) = source {
        let policy = active_theme_url_policy_for_target(
            active,
            Some(&target.canonical_key().map_err(ApiError::bad_request)?),
            None,
        )?;
        let source = if target.kind == TemplateCandidateKind::Part {
            if document.is_none() {
                Some(source.to_owned())
            } else {
                None
            }
        } else {
            Some(
                crate::theme::prepare_template_root_for_compile(source)
                    .map_err(ApiError::bad_request)?
                    .replace("{{ od_content() }}", ""),
            )
        };
        if let Some(source) = source {
            initial.extend(
                template_sec::preview_template_part_keys_with_loader(
                    &target.canonical_key().map_err(ApiError::bad_request)?,
                    &source,
                    &active.map_or_else(BTreeMap::new, |a| a.loader_templates.clone()),
                    &policy,
                )
                .map_err(ApiError::bad_request)?,
            );
        }
    }
    let mut pending = vec![(initial, 0)];
    let mut dependencies = BTreeMap::new();
    let mut count = 0;
    while let Some((keys, depth)) = pending.pop() {
        for key in keys {
            count += 1;
            if count > 128 || depth >= 8 {
                return Err(ApiError::bad_request(
                    "Template dependency graph limit exceeded",
                ));
            }
            let target = TemplateCandidate {
                part_key: Some(key.clone()),
                ..candidate(TemplateCandidateKind::Part)
            };
            let saved = get_typed_override_on_connection(&mut **tx, &format!("part:{key}")).await?;
            let doc = saved
                .as_ref()
                .map(|r| r.document.clone())
                .or(theme_part_document(active, &target, &schemas)?);
            dependencies.insert(key.clone(), saved.map(|r| (r.id, r.version)));
            if let Some(doc) = doc {
                pending.push((
                    document_parts_and_slot_count_with_schemas(&doc, &schemas)?.0,
                    depth + 1,
                ));
            } else if let Some(source) = active.and_then(|a| a.parts.get(&key)) {
                let policy = active_theme_url_policy(active)?;
                let empty_loader = BTreeMap::new();
                let loader = active.map_or(&empty_loader, |a| &a.loader_templates);
                let children = template_sec::preview_template_part_keys_with_loader(
                    &key, source, loader, &policy,
                )
                .map_err(ApiError::bad_request)?;
                pending.push((children, depth + 1));
            }
        }
    }
    hash.update(serde_json::to_vec(&dependencies)?);
    Ok(format!("{:x}", hash.finalize()))
}

/// Read-only preflight for preview; persistence repeats it inside its write snapshot.
pub async fn studio_document_issues(
    db: &SqlitePool,
    themes_root: &Path,
    target: &TemplateCandidate,
    document: &BuilderDocument,
) -> ApiResult<Vec<TemplateEditIssue>> {
    let mut tx = db.begin().await?;
    let active = theme::load_render_theme_in_conn(&mut tx, themes_root).await?;
    let prior = template_document_in_tx(&mut tx, themes_root, target).await?;
    let mut issues = document_issues_in_tx(
        &mut tx,
        target,
        document,
        prior.document.as_ref(),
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
                    issues.push(TemplateEditIssue::blocking(
                        "template_part_graph_invalid",
                        None,
                        message.to_string(),
                    ))
                }
                Err(error) => return Err(error),
            }
        }
    }
    Ok(issues)
}
