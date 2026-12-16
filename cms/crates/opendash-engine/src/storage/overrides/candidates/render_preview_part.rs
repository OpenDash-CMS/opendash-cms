use super::*;

pub(in crate::storage) async fn render_preview_part(
    db: &SqlitePool,
    key: &str,
    ctx: &PreviewRenderContext<'_>,
    budget: &mut PreviewCompositionBudget,
) -> ApiResult<Option<RenderedLayout>> {
    match ctx.graph.get(key) {
        Some(PreviewPartSource::Builder(doc)) => {
            let scope = part_scope_prefix(key, budget.expansions);
            let annotations = if budget.editable_part_key.as_deref() == Some(key) {
                RenderAnnotationScope::TemplateAll
            } else {
                RenderAnnotationScope::None
            };
            Ok(Some(
                Box::pin(render_preview_builder(
                    db,
                    doc,
                    None,
                    ctx,
                    budget,
                    annotations,
                    &scope,
                ))
                .await?,
            ))
        }
        Some(PreviewPartSource::Theme(source)) => {
            // Flatten only contiguous Theme-to-Theme edges. Builder boundaries
            // use the server snapshot rather than the surrounding lexical scope.
            let mut theme_sources = BTreeMap::new();
            let mut boundaries = BTreeSet::new();
            let empty_loader = BTreeMap::new();
            let loader_templates = ctx.loader_templates.unwrap_or(&empty_loader);
            let mut todo = template_sec::preview_template_part_keys_with_loader(
                key,
                source,
                loader_templates,
                ctx.url_policy,
            )
            .map_err(ApiError::bad_request)?;
            while let Some(child) = todo.pop() {
                match ctx.graph.get(&child) {
                    Some(PreviewPartSource::Theme(child_source)) => {
                        if !theme_sources.contains_key(&child) {
                            todo.extend(
                                template_sec::preview_template_part_keys_with_loader(
                                    &child,
                                    child_source,
                                    loader_templates,
                                    ctx.url_policy,
                                )
                                .map_err(ApiError::bad_request)?,
                            );
                            theme_sources.insert(child, child_source.clone());
                        }
                    }
                    _ => {
                        boundaries.insert(child);
                    }
                }
            }
            let mut trusted = BTreeMap::new();
            let mut diagnostics = Vec::new();
            let (mut child_forms, mut child_popup) = (false, false);
            for child in boundaries {
                if let Some(mut rendered) =
                    Box::pin(render_preview_part(db, &child, ctx, budget)).await?
                {
                    child_forms |= rendered.has_active_contact_form;
                    child_popup |= rendered.has_popup;
                    trusted.insert(child, rendered.html);
                    diagnostics.append(&mut rendered.diagnostics);
                } else {
                    diagnostics.push(page::BuilderDiagnostic::basic(
                        child.clone(),
                        "template_part_unavailable",
                    ));
                    trusted.insert(child, String::new());
                }
            }
            let qb = ctx
                .query_bridge
                .as_ref()
                .or_else(|| ctx.template_data.and_then(|td| td.query_bridge.as_ref()));
            let html =
                template_sec::render_preview_template_fragment_with_loader_config_and_queries(
                    key,
                    source,
                    template_sec::json_to_safe_value(ctx.theme_context),
                    &theme_sources,
                    &trusted,
                    loader_templates,
                    budget,
                    ctx.url_policy,
                    ctx.fmt_cfg,
                    qb,
                )
                .map_err(ApiError::bad_request)?;
            Ok(Some(RenderedLayout {
                html,
                diagnostics,
                has_active_contact_form: child_forms,
                needs_blocks_js: budget.needs_blocks_js,
                used_entry_content: false,
                has_popup: child_popup,
            }))
        }
        _ => Ok(None),
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn render_preview_named_part(
    db: &SqlitePool,
    key: &str,
    state: &BuilderRenderContext,
    active: Option<&ActiveTheme>,
    theme_context: &serde_json::Value,
    route: Option<(&str, &str)>,
    render_locale: &str,
    template_data: Option<&content_render::TemplateRenderData<'_>>,
    query_bridge: Option<Arc<dyn template_sec::TemplateQueryExecutor>>,
    budget: &mut PreviewCompositionBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<Option<RenderedLayout>> {
    let fmt_cfg = template_sec::RenderFormattingConfig {
        timezone: state.timezone.clone(),
        date_format: state.date_format.clone(),
        time_format: state.time_format.clone(),
        l10n_locale: Some(render_locale.to_owned()),
        l10n_domain: active.map(|a| {
            a.manifest
                .text_domain
                .clone()
                .unwrap_or_else(|| a.manifest.theme_id.clone())
        }),
        l10n_catalogs: active
            .map(|a| a.l10n_catalog_map(render_locale))
            .unwrap_or_default(),
    };
    let part_target = TemplateCandidate {
        part_key: Some(key.to_owned()),
        ..candidate(TemplateCandidateKind::Part)
    };
    let canonical = part_target.canonical_key().map_err(ApiError::bad_request)?;
    let schemas = state.unified_block_schemas()?;
    let (url_policy, document, doc_graph, theme_graph) = {
        let mut tx = db.begin().await?;
        let url_policy =
            active_theme_url_policy_in_conn(&mut *tx, active, None, None, None).await?;
        let saved = get_typed_override_on_connection(&mut *tx, &canonical).await?;
        let document = budget
            .transient_part_documents
            .get(key)
            .cloned()
            .or_else(|| saved.as_ref().map(|r| r.document.clone()))
            .or(theme_part_document(active, &part_target, &schemas)?);
        let doc_graph = if let Some(ref doc) = document {
            Some(preview_part_graph(&mut tx, &part_target, doc, active, budget).await?)
        } else {
            None
        };
        let theme_graph = if doc_graph.is_none()
            && let Some(source) = active.and_then(|a| a.parts.get(key))
        {
            let empty_loader = BTreeMap::new();
            let loader_templates = active.map_or(&empty_loader, |a| &a.loader_templates);
            let edges = template_sec::preview_template_part_keys_with_loader(
                key,
                source,
                loader_templates,
                &url_policy,
            )
            .map_err(ApiError::bad_request)?;
            let mut graph =
                preview_part_graph_from_edges(&mut tx, &canonical, edges, active, budget).await?;
            graph.insert(key.to_owned(), PreviewPartSource::Theme(source.clone()));
            Some(graph)
        } else {
            None
        };
        tx.rollback().await?;
        (url_policy, document, doc_graph, theme_graph)
    };
    if let (Some(document), Some(graph)) = (document.as_ref(), doc_graph.as_ref()) {
        let ctx = PreviewRenderContext {
            state,
            graph,
            theme_context,
            _route: route,
            render_locale,
            cache,
            url_policy: &url_policy,
            fmt_cfg: &fmt_cfg,
            search: None,
            template_data,
            loader_templates: active.map(|a| &a.loader_templates),
            query_bridge,
        };
        let scope = part_scope_prefix(key, budget.expansions);
        let annotations = if budget.editable_part_key.as_deref() == Some(key) {
            RenderAnnotationScope::TemplateAll
        } else {
            RenderAnnotationScope::None
        };
        return render_preview_builder(db, document, None, &ctx, budget, annotations, &scope)
            .await
            .map(Some);
    }
    if let Some(graph) = theme_graph.as_ref() {
        let ctx = PreviewRenderContext {
            state,
            graph,
            theme_context,
            _route: route,
            render_locale,
            cache,
            url_policy: &url_policy,
            fmt_cfg: &fmt_cfg,
            search: None,
            template_data,
            loader_templates: active.map(|a| &a.loader_templates),
            query_bridge,
        };
        return render_preview_part(db, key, &ctx, budget).await;
    }
    Ok(None)
}
