//! Shared immutable theme defaults and asynchronous HTML/Builder boundaries.
use super::*;

pub(in crate::storage) fn theme_part_document(
    active: Option<&ActiveTheme>,
    target: &TemplateCandidate,
    schemas: &opendash_core::registry::RegistryCatalog<
        opendash_core::block_schema::RegisteredBlockSchema,
    >,
) -> ApiResult<Option<BuilderDocument>> {
    let Some(active) = active else {
        return Ok(None);
    };
    let Some(key) = target.part_key.as_deref() else {
        return Ok(None);
    };
    if !crate::theme::is_builder_part(active, key) {
        return Ok(None);
    }
    let Some(source) = active.parts.get(key) else {
        return Ok(None);
    };
    crate::theme::parse_theme_block_part_preserving_inactive(
        source,
        schemas,
        &crate::theme::builder_context_for_manifest(target, Some(&active.manifest)),
    )
    .map(Some)
    .map_err(|e| ApiError::bad_request(e.to_string()))
}

pub(in crate::storage) fn target_from_key(key: &str) -> ApiResult<TemplateCandidate> {
    // Canonical keys are generated from typed declarations, never inferred
    // from a user-provided composite theme prefix.
    if let Some(k) = key.strip_prefix("page_layout:") {
        return Ok(TemplateCandidate {
            layout_key: Some(k.into()),
            ..candidate(TemplateCandidateKind::PageLayout)
        });
    }
    if let Some(k) = key.strip_prefix("part:") {
        return Ok(TemplateCandidate {
            part_key: Some(k.into()),
            ..candidate(TemplateCandidateKind::Part)
        });
    }
    if let Some(k) = key.strip_prefix("single_custom:") {
        return Ok(TemplateCandidate {
            custom_key: Some(k.into()),
            ..candidate(TemplateCandidateKind::SingleCustom)
        });
    }
    let kind = match key.split(':').next().unwrap_or("") {
        "page" => TemplateCandidateKind::Page,
        "single" => TemplateCandidateKind::Single,
        "singular" => TemplateCandidateKind::Singular,
        "index" => TemplateCandidateKind::Index,
        "archive" => TemplateCandidateKind::Archive,
        "taxonomy" => TemplateCandidateKind::Taxonomy,
        "search" => TemplateCandidateKind::Search,
        "not_found" => TemplateCandidateKind::NotFound,
        _ => return Err(ApiError::bad_request("Unknown template target key.")),
    };
    let mut target = candidate(kind);
    let dims: Vec<&str> = key.split(':').collect();
    let mut i = 1;
    while i + 1 < dims.len() {
        match dims[i] {
            "type" => target.content_type = Some(dims[i + 1].into()),
            "key" => target.taxonomy = Some(dims[i + 1].into()),
            "slug" => target.selector_slug = Some(dims[i + 1].into()),
            "id" => {
                let id = dims[i + 1]
                    .parse()
                    .map_err(|_| ApiError::bad_request("Invalid target id."))?;
                if kind == TemplateCandidateKind::Taxonomy {
                    target.term_id = Some(id)
                } else {
                    target.entry_id = Some(id)
                }
            }
            _ => return Err(ApiError::bad_request("Unknown template target dimension.")),
        };
        i += 2;
    }
    if target.canonical_key().map_err(ApiError::bad_request)? != key {
        return Err(ApiError::bad_request("Noncanonical target key."));
    }
    Ok(target)
}

/// Render one contiguous HTML segment. Only core-rendered graph children may
/// cross into its opaque fragment map. Shared source stays in lexical scope.
#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn render_public_theme_segment(
    db: &SqlitePool,
    name: &str,
    source: &str,
    depth: usize,
    stack: &[String],
    ctx: &PublicBuilderContext<'_>,
    budget: &mut PublicCompositionBudget,
    main: Option<&str>,
) -> ApiResult<RenderedLayout> {
    let prepared;
    let source = if main.is_some() {
        let no_region = crate::theme::replace_optional_layout_region(source)
            .map_err(|e| ApiError::bad_request(e.to_string()))?
            .unwrap_or_else(|| source.to_owned());
        prepared = crate::document::prepare_full_document_source_for_template(&no_region)
            .map_err(ApiError::bad_request)?
            .replace("{{ od_content() }}", "{{ od_part(\"__od_main\") }}");
        prepared.as_str()
    } else {
        source
    };
    let mut theme_sources = BTreeMap::new();
    let mut boundaries = Vec::new();
    let empty_loader = BTreeMap::new();
    let loader_templates = ctx.active.map_or(&empty_loader, |a| &a.loader_templates);
    let initial = template_sec::preview_template_part_keys_with_loader(
        name,
        source,
        loader_templates,
        ctx.url_policy,
    )
    .map_err(ApiError::bad_request)?;
    {
        let mut conn = db.acquire().await?;
        let mut pending = vec![(initial, depth, stack.to_vec())];
        while let Some((edges, d, path)) = pending.pop() {
            for key in edges {
                if key == "__od_main" {
                    continue;
                }
                budget.charge(1)?;
                let target = TemplateCandidate {
                    part_key: Some(key.clone()),
                    ..candidate(TemplateCandidateKind::Part)
                };
                let canonical = target.canonical_key().map_err(ApiError::bad_request)?;
                if d >= 8 || path.contains(&canonical) {
                    return Err(ApiError::bad_request("Template part cycle or depth limit."));
                }
                let schemas = ctx.state.unified_block_schemas()?;
                let row = get_typed_override_on_connection(&mut conn, &canonical).await?;
                if row.is_some() || theme_part_document(ctx.active, &target, &schemas)?.is_some() {
                    boundaries.push((key, d + 1, path.clone()));
                    continue;
                }
                if let Some(child) = ctx.active.and_then(|a| a.parts.get(&key)) {
                    budget.record_rendered_part(&key);
                    let edges = template_sec::preview_template_part_keys_with_loader(
                        &key,
                        child,
                        loader_templates,
                        ctx.url_policy,
                    )
                    .map_err(ApiError::bad_request)?;
                    theme_sources.insert(key, child.clone());
                    let mut next = path.clone();
                    next.push(canonical);
                    pending.push((edges, d + 1, next));
                } else {
                    boundaries.push((key, d + 1, path.clone()));
                }
            }
        }
    }
    let mut trusted = BTreeMap::new();
    if let Some(main) = main {
        trusted.insert("__od_main".into(), main.to_owned());
    }
    let mut rendered = RenderedLayout {
        html: String::new(),
        diagnostics: Vec::new(),
        has_active_contact_form: false,
        needs_blocks_js: false,
        used_entry_content: false,
        has_popup: false,
    };
    for (key, d, path) in boundaries {
        if let Some(mut child) =
            Box::pin(render_public_part(db, &key, d, &path, ctx, budget)).await?
        {
            rendered.has_active_contact_form |= child.has_active_contact_form;
            rendered.needs_blocks_js |= child.needs_blocks_js;
            rendered.used_entry_content |= child.used_entry_content;
            rendered.has_popup |= child.has_popup;
            rendered.diagnostics.append(&mut child.diagnostics);
            trusted.insert(key, child.html);
        } else {
            trusted.insert(key, String::new());
        }
    }
    let mut preview = PreviewCompositionBudget::with_render_budget(budget.render_budget.clone());
    preview.expansions = budget.expansions;
    let qb = ctx
        .query_bridge
        .as_ref()
        .or_else(|| ctx.template_data.and_then(|td| td.query_bridge.as_ref()));
    let result = template_sec::render_preview_template_fragment_with_loader_config_and_queries(
        name,
        source,
        template_sec::json_to_safe_value(ctx.theme_context),
        &theme_sources,
        &trusted,
        loader_templates,
        &mut preview,
        ctx.url_policy,
        ctx.fmt_cfg,
        qb,
    );
    budget.render_budget = preview.as_render_budget();
    budget.expansions = preview.expansions;
    rendered.html = result.map_err(ApiError::bad_request)?;
    rendered.needs_blocks_js |= budget.render_budget.needs_blocks_js;
    Ok(rendered)
}

pub(in crate::storage) async fn validate_effective_part_graph_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    active: Option<&ActiveTheme>,
) -> ApiResult<()> {
    let mut schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
    overlay_preview_theme_catalog(&mut schemas, active);
    let root = target.canonical_key().map_err(ApiError::bad_request)?;
    let edges = document_parts_and_slot_count_with_schemas(document, &schemas)?.0;
    let policy = active_theme_url_policy_in_conn(&mut **tx, active, None, None, None).await?;
    let mut pending = vec![(edges, 0, vec![root.clone()])];
    let mut count = 0;
    while let Some((edges, depth, path)) = pending.pop() {
        for part_key in edges {
            let target = TemplateCandidate {
                part_key: Some(part_key.clone()),
                ..candidate(TemplateCandidateKind::Part)
            };
            let key = target.canonical_key().map_err(ApiError::bad_request)?;
            count += 1;
            if depth >= 8 || count > 128 || path.contains(&key) {
                return Err(ApiError::bad_request(
                    "Template part graph exceeds cycle/depth/expansion limits.",
                ));
            }
            let doc = if key == root {
                Some(document.clone())
            } else if let Some(row) = get_typed_override_on_connection(&mut **tx, &key).await? {
                Some(row.document)
            } else {
                theme_part_document(active, &target, &schemas)?
            };
            let children = if let Some(doc) = doc {
                document_parts_and_slot_count_with_schemas(&doc, &schemas)?.0
            } else if let Some(source) = active.and_then(|a| a.parts.get(&part_key)) {
                let empty_loader = BTreeMap::new();
                let loader = active.map_or(&empty_loader, |a| &a.loader_templates);
                template_sec::preview_template_part_keys_with_loader(&key, source, loader, &policy)
                    .map_err(ApiError::bad_request)?
            } else {
                Vec::new()
            };
            let mut next = path.clone();
            next.push(key);
            pending.push((children, depth + 1, next));
        }
    }
    Ok(())
}

pub(in crate::storage) async fn collect_effective_docs_and_hydrate_state_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    state: &mut BuilderRenderContext,
    roots: &[&BuilderDocument],
    active: Option<&ActiveTheme>,
    is_preview: bool,
) -> ApiResult<()> {
    let schemas = state.unified_block_schemas()?;
    let mut documents = Vec::new();
    if let Some(active) = active {
        for key in active.parts.keys() {
            let target = TemplateCandidate {
                part_key: Some(key.clone()),
                ..candidate(TemplateCandidateKind::Part)
            };
            let canonical = target.canonical_key().map_err(ApiError::bad_request)?;
            if let Some(row) =
                get_typed_override_for_theme_on_connection(&mut **tx, &canonical, Some(active))
                    .await?
            {
                documents.push(row.document);
            } else if let Some(doc) = theme_part_document(Some(active), &target, &schemas)? {
                documents.push(doc);
            }
        }
    }
    let mut refs = roots.to_vec();
    refs.extend(documents.iter());
    collect_db_docs_and_hydrate_state_for_theme_in_tx(tx, state, &refs, active, is_preview).await
}
