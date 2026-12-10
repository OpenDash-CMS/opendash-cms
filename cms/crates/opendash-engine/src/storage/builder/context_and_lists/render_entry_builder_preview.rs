use super::*;

/// Used only by in-transaction preflight validation (`restore_preflight.rs`)
/// with `query_bridge: None` so no second pool connection is needed.
pub(in crate::storage) async fn render_entry_builder_preview(
    tx: &mut Transaction<'_, Sqlite>,
    current: &EntryBuilderSnapshot,
    state: &mut BuilderRenderContext,
    document: &BuilderDocument,
    shared_preview: bool,
) -> ApiResult<RenderedLayout> {
    let mut budget = page::RenderBudget::new();
    budget.locale = current.locale.clone();
    state.current_entry_id = Some(current.opened.entry_id);
    hydrate_render_context_for_documents_in_conn(&mut **tx, state, &[document], shared_preview)
        .await?;
    let lists = resolve_lists_in_tx_for_locale_with_context(
        tx,
        document,
        &BTreeMap::new(),
        Some(current.locale.as_str()),
        shared_preview,
        Some(current.opened.entry_id),
        &mut budget,
    )
    .await?;
    let forms = resolve_contact_forms_in_tx(tx, document).await?;
    let patterns = resolve_patterns_in_tx_with_budget(
        tx,
        state,
        document,
        shared_preview,
        &mut budget,
        page::BlockTemplateCache::global(),
    )
    .await?;
    let parts = BTreeMap::new();
    let context = Some(page::BuilderTemplateContext {
        fmt_cfg: None,
        content_html: None,
        parts: &parts,
        search: None,
        template_data: None,
        route_context: None,
        query_bridge: None,
    });
    let scope = if current.opened.type_key == "pattern" {
        format!("pat_{}", current.opened.entry_id)
    } else {
        "entry".to_owned()
    };
    let mut rendered = page::render_builder_with_budget(
        state,
        document,
        shared_preview,
        &lists,
        &forms,
        context.as_ref(),
        &patterns,
        false,
        RenderAnnotationScope::None,
        &scope,
        &mut budget,
        page::BlockTemplateCache::global(),
    )?;
    rendered.html =
        crate::content_render::finalize_document_icons(rendered.html, &budget.icon_nonces)?;
    rendered.html =
        crate::content_render::finalize_document_images(rendered.html, &budget.image_nonces)?;
    rendered.html =
        crate::content_render::finalize_document_richtext(rendered.html, &budget.richtext_nonces)?;
    Ok(rendered)
}

/// Resolve references once for the entire parent AST. Missing IDs (for
/// example after an explicit force-delete) produce safe public omissions and
/// preview diagnostics. A Pattern cannot pull a second Pattern or ContentList.
pub async fn resolve_patterns_in_tx_with_budget(
    tx: &mut Transaction<'_, Sqlite>,
    state: &mut BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    budget: &mut page::RenderBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<page::PatternResults> {
    let schemas = state.unified_block_schemas()?;
    let instances = pattern_ref_instances_with_schemas(document, &schemas);
    if instances.len() > opendash_core::builder::MAX_BUILDER_PATTERN_INSTANCES {
        return Err(ApiError::bad_request(
            "Builder exceeds 16 Pattern references.",
        ));
    }
    let ids: BTreeSet<i64> = instances.iter().map(|(_, pid)| *pid).collect();
    let rows = load_pattern_rows_in_tx(tx, &ids).await?;
    let mut results = page::PatternResults::new();
    let mut parsed = BTreeMap::new();
    for (id, _slug, raw) in rows {
        let Some(raw) = raw else { continue };
        let Ok(doc) = BuilderDocument::from_json(raw.as_bytes()) else {
            continue;
        };
        if has_nested_pattern_or_list_with_schemas(&doc, &schemas) {
            continue;
        }
        parsed.insert(id, doc);
    }
    let mut expanded_count = node_count(document);
    for (_, pid) in &instances {
        if let Some(doc) = parsed.get(pid) {
            expanded_count = expanded_count.saturating_add(node_count(doc));
        }
    }
    if expanded_count > opendash_core::builder::MAX_EXPANDED_BUILDER_NODES {
        return Err(ApiError::bad_request(
            "Expanded Pattern exceeds 1024 Builder nodes.",
        ));
    }
    let pattern_doc_refs: Vec<&BuilderDocument> = parsed.values().collect();
    if !pattern_doc_refs.is_empty() {
        hydrate_render_context_for_documents_in_conn(
            &mut **tx,
            state,
            &pattern_doc_refs,
            is_preview,
        )
        .await?;
    }
    for (node_id, pid) in instances {
        let Some(doc) = parsed.get(&pid) else {
            continue;
        };
        let forms = resolve_contact_forms_in_tx(tx, doc).await?;
        let scope = format!("pat-{pid}-{node_id}");
        let rendered = page::render_builder_with_budget(
            state,
            doc,
            is_preview,
            &ListResults::new(),
            &forms,
            None,
            &page::PatternResults::new(),
            true,
            RenderAnnotationScope::None,
            &scope,
            budget,
            cache,
        )?;
        results.insert(node_id, rendered);
    }
    Ok(results)
}

pub async fn resolve_patterns_with_pool_and_budget(
    db: &SqlitePool,
    state: &mut BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    budget: &mut page::RenderBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<page::PatternResults> {
    let schemas = state.unified_block_schemas()?;
    let instances = pattern_ref_instances_with_schemas(document, &schemas);
    if instances.len() > opendash_core::builder::MAX_BUILDER_PATTERN_INSTANCES {
        return Err(ApiError::bad_request(
            "Builder exceeds 16 Pattern references.",
        ));
    }
    let ids: BTreeSet<i64> = instances.iter().map(|(_, pid)| *pid).collect();
    let mut resolved_items: Vec<(String, i64, BuilderDocument, page::ContactFormResults)> =
        Vec::new();
    {
        let mut tx = db.begin().await?;
        let rows = load_pattern_rows_in_tx(&mut tx, &ids).await?;
        let mut parsed = BTreeMap::new();
        for (id, _slug, raw) in rows {
            let Some(raw) = raw else { continue };
            let Ok(doc) = BuilderDocument::from_json(raw.as_bytes()) else {
                continue;
            };
            if has_nested_pattern_or_list_with_schemas(&doc, &schemas) {
                continue;
            }
            parsed.insert(id, doc);
        }
        let mut expanded_count = node_count(document);
        for (_, pid) in &instances {
            if let Some(doc) = parsed.get(pid) {
                expanded_count = expanded_count.saturating_add(node_count(doc));
            }
        }
        if expanded_count > opendash_core::builder::MAX_EXPANDED_BUILDER_NODES {
            return Err(ApiError::bad_request(
                "Expanded Pattern exceeds 1024 Builder nodes.",
            ));
        }
        let pattern_doc_refs: Vec<&BuilderDocument> = parsed.values().collect();
        if !pattern_doc_refs.is_empty() {
            hydrate_render_context_for_documents_in_conn(
                &mut *tx,
                state,
                &pattern_doc_refs,
                is_preview,
            )
            .await?;
        }
        for (node_id, pid) in instances {
            let Some(doc) = parsed.get(&pid) else {
                continue;
            };
            let forms = resolve_contact_forms_in_tx(&mut tx, doc).await?;
            resolved_items.push((node_id, pid, doc.clone(), forms));
        }
        tx.commit().await?;
    }
    let mut results = page::PatternResults::new();
    for (node_id, pid, doc, forms) in resolved_items {
        let scope = format!("pat-{pid}-{node_id}");
        let rendered = page::render_builder_with_budget(
            state,
            &doc,
            is_preview,
            &ListResults::new(),
            &forms,
            None,
            &page::PatternResults::new(),
            true,
            RenderAnnotationScope::None,
            &scope,
            budget,
            cache,
        )?;
        results.insert(node_id, rendered);
    }
    Ok(results)
}

pub(in crate::storage) async fn render_entry_builder_preview_with_pool(
    db: &SqlitePool,
    current: &EntryBuilderSnapshot,
    state: &mut BuilderRenderContext,
    document: &BuilderDocument,
    shared_preview: bool,
) -> ApiResult<RenderedLayout> {
    let mut budget = page::RenderBudget::new();
    budget.locale = current.locale.clone();
    let mut rendered = render_entry_builder_preview_with_theme_and_budget(
        db,
        current,
        state,
        document,
        shared_preview,
        None,
        RenderAnnotationScope::None,
        None,
        &mut budget,
        page::BlockTemplateCache::global(),
    )
    .await?;
    rendered.html =
        crate::content_render::finalize_document_icons(rendered.html, &budget.icon_nonces)?;
    rendered.html =
        crate::content_render::finalize_document_images(rendered.html, &budget.image_nonces)?;
    rendered.html =
        crate::content_render::finalize_document_richtext(rendered.html, &budget.richtext_nonces)?;
    Ok(rendered)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn render_entry_builder_preview_with_theme_and_budget(
    db: &SqlitePool,
    current: &EntryBuilderSnapshot,
    state: &mut BuilderRenderContext,
    document: &BuilderDocument,
    _shared_preview: bool,
    active: Option<&crate::storage::theme::ActiveTheme>,
    annotation_scope: RenderAnnotationScope,
    query_bridge: Option<std::sync::Arc<dyn crate::template_sec::TemplateQueryExecutor>>,
    budget: &mut page::RenderBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    if let Some(act) = active {
        budget
            .icon_nonces
            .set_custom_icons(act.custom_icons.clone());
    }
    let (lists, forms) = {
        let mut tx = db.begin().await?;
        hydrate_render_context_for_documents_in_conn(&mut *tx, state, &[document], true).await?;
        let lists = resolve_lists_in_tx_for_locale_with_context(
            &mut tx,
            document,
            &BTreeMap::new(),
            Some(current.locale.as_str()),
            true,
            Some(current.opened.entry_id),
            budget,
        )
        .await?;
        let forms = resolve_contact_forms_in_tx(&mut tx, document).await?;
        tx.commit().await?;
        (lists, forms)
    };
    let patterns =
        resolve_patterns_with_pool_and_budget(db, state, document, true, budget, cache).await?;
    let (parts, part_forms, part_js, part_popup, mut part_diags) =
        crate::storage::overrides::resolve_entry_builder_parts(
            db,
            document,
            state,
            active,
            current.locale.as_str(),
            &BTreeMap::new(),
            "/",
            true,
            query_bridge.clone(),
            budget,
            cache,
        )
        .await?;
    let context = Some(page::BuilderTemplateContext {
        fmt_cfg: None,
        content_html: None,
        parts: &parts,
        search: None,
        template_data: None,
        route_context: None,
        query_bridge,
    });
    let scope = if current.opened.type_key == "pattern" {
        format!("pat_{}", current.opened.entry_id)
    } else {
        "entry".to_owned()
    };
    let mut rendered = page::render_builder_with_budget(
        state,
        document,
        true,
        &lists,
        &forms,
        context.as_ref(),
        &patterns,
        false,
        annotation_scope,
        &scope,
        budget,
        cache,
    )?;
    rendered.has_active_contact_form |= part_forms;
    rendered.needs_blocks_js |= part_js;
    rendered.has_popup |= part_popup;
    rendered.diagnostics.append(&mut part_diags);
    Ok(rendered)
}

impl BuilderRenderContext {
    pub fn unified_block_schemas(
        &self,
    ) -> ApiResult<RegistryCatalog<opendash_core::block_schema::RegisteredBlockSchema>> {
        use opendash_core::registry::OwnedDescriptor;
        let mut catalog = RegistryCatalog::new();
        for (block_id, def) in &self.declared_blocks {
            if !valid_namespaced_block_id(block_id) {
                return Err(ApiError::internal("Invalid declared block ID"));
            }
            catalog.insert_loaded(
                block_id.clone(),
                OwnedDescriptor {
                    owner: def.owner.clone(),
                    status: def.status,
                    declaration_state: def.declaration_state,
                    descriptor: def.schema.clone(),
                },
            );
        }
        Ok(catalog)
    }

    #[cfg(test)]
    pub fn validate(&self, document: &BuilderDocument) -> ApiResult<()> {
        document
            .validate_for_save_with_html_policy(
                &self.unified_block_schemas()?,
                &BuilderContextTarget::EntryBody {
                    content_type: "page".to_owned(),
                },
                None,
                self.allow_unfiltered_html,
            )
            .map_err(|error| ApiError::bad_request(error.to_string()))
    }
}
