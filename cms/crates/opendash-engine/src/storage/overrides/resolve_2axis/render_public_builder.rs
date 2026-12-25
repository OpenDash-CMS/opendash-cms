use super::*;

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn render_public_builder(
    db: &SqlitePool,
    document: &BuilderDocument,
    slot: Option<&str>,
    depth: usize,
    stack: &[String],
    ctx: &PublicBuilderContext<'_>,
    budget: &mut PublicCompositionBudget,
    scope: &str,
) -> ApiResult<RenderedLayout> {
    let effective = document.for_render();
    let document = effective.as_ref();
    let mut parts = BTreeMap::new();
    let mut child_diagnostics = Vec::new();
    let mut child_forms = false;
    let mut child_needs_js = false;
    let mut child_used_entry_content = false;
    let mut child_has_popup = false;
    let schemas = ctx.state.unified_block_schemas()?;
    // Count every occurrence, including repeated references. A stored Builder
    // part wins before consulting the immutable active-theme source.
    for key in document_parts_and_slot_count_with_schemas(document, &schemas)?.0 {
        budget.charge(1)?;
        if let Some(mut rendered) =
            Box::pin(render_public_part(db, &key, depth + 1, stack, ctx, budget)).await?
        {
            child_forms |= rendered.has_active_contact_form;
            child_needs_js |= rendered.needs_blocks_js;
            child_used_entry_content |= rendered.used_entry_content;
            child_has_popup |= rendered.has_popup;
            child_diagnostics.append(&mut rendered.diagnostics);
            parts.insert(key, rendered.html);
        }
    }
    let (lists, forms) = {
        let mut tx = db.begin().await?;
        let lists = builder::resolve_template_lists(
            &mut tx,
            document,
            ctx.list_pages,
            Some(ctx.render_locale),
            false,
            ctx.template_data,
            &mut budget.render_budget,
        )
        .await?;
        let forms = resolve_contact_forms_in_tx(&mut tx, document).await?;
        tx.commit().await?;
        (lists, forms)
    };
    let empty_patterns = page::PatternResults::new();
    let mut rendered = page::render_builder_with_budget_and_base_path(
        ctx.state,
        document,
        false,
        &lists,
        &forms,
        Some(&page::BuilderTemplateContext {
            content_html: slot,
            route_context: Some(ctx.theme_context),
            parts: &parts,
            search: ctx.search,
            template_data: ctx.template_data,
            fmt_cfg: Some(ctx.fmt_cfg),
            query_bridge: ctx
                .query_bridge
                .clone()
                .or_else(|| ctx.template_data.and_then(|td| td.query_bridge.clone())),
        }),
        &empty_patterns,
        false,
        RenderAnnotationScope::None,
        scope,
        ctx.list_base_path,
        &mut budget.render_budget,
        ctx.cache,
    )?;
    rendered.has_active_contact_form |= child_forms;
    rendered.needs_blocks_js |= child_needs_js;
    rendered.used_entry_content |= child_used_entry_content;
    rendered.has_popup |= child_has_popup;
    rendered.diagnostics.append(&mut child_diagnostics);
    Ok(rendered)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn inspect_part_slot_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
    depth: usize,
    stack: &[String],
    active: Option<&ActiveTheme>,
    url_policy: &template_sec::ThemeUrlPolicy,
    schemas: &opendash_core::registry::RegistryCatalog<
        opendash_core::block_schema::RegisteredBlockSchema,
    >,
    acc: &mut SurfaceScanAcc,
) -> ApiResult<(bool, Option<Arc<template_sec::CompiledTemplateComposition>>)> {
    let target = TemplateCandidate {
        part_key: Some(key.to_owned()),
        ..candidate(TemplateCandidateKind::Part)
    };
    let canonical = target.canonical_key().map_err(ApiError::internal)?;
    if stack.contains(&canonical) || depth > 8 {
        return Err(ApiError::internal("Template part cycle or depth limit."));
    }
    acc.part_expansions += 1;
    if acc.part_expansions > 128 {
        return Err(ApiError::internal("Template parts exceed 128 expansions."));
    }
    if let Some(cached) = acc.inspected_parts.get(&canonical) {
        return Ok((true, cached.clone()));
    }
    if let Some(row) =
        get_typed_override_for_theme_on_connection(&mut **tx, &canonical, active).await?
    {
        let (_, slots, entry_blocks) = document_slot_scan_with_schemas(&row.document, schemas)?;
        validate_content_slots(&target, slots, entry_blocks)?;
        let mut next_stack = stack.to_vec();
        next_stack.push(canonical.clone());
        Box::pin(inspect_db_document_surfaces_in_tx(
            tx,
            &row.document,
            depth,
            &next_stack,
            active,
            url_policy,
            schemas,
            acc,
        ))
        .await?;
        acc.inspected_parts.insert(canonical, None);
        return Ok((true, None));
    }
    let Some(active) = active else {
        return Ok((false, None));
    };
    let Some(source) = active.parts.get(key) else {
        return Ok((false, None));
    };
    if let Some(document) = theme_part_document(Some(active), &target, schemas)? {
        let mut next = stack.to_vec();
        next.push(canonical.clone());
        Box::pin(inspect_db_document_surfaces_in_tx(
            tx,
            &document,
            depth,
            &next,
            Some(active),
            url_policy,
            schemas,
            acc,
        ))
        .await?;
        acc.inspected_parts.insert(canonical, None);
        return Ok((true, None));
    }
    let edges = template_sec::preview_template_part_keys_with_loader(
        key,
        source,
        &active.loader_templates,
        url_policy,
    )
    .map_err(ApiError::bad_request)?;
    let mut next = stack.to_vec();
    next.push(canonical.clone());
    for child in edges {
        Box::pin(inspect_part_slot_in_tx(
            tx,
            &child,
            depth + 1,
            &next,
            Some(active),
            url_policy,
            schemas,
            acc,
        ))
        .await?;
    }
    // Query-field usage in ordinary HTML remains conservative. Its children
    // were inspected through effective DB/theme graph boundaries above.
    acc.loop_projection = opendash_core::builder::LoopProjection::all();
    acc.merge_theme_source_requirements(source);
    acc.inspected_parts.insert(canonical, None);
    Ok((true, None))
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn inspect_db_document_surfaces_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    depth: usize,
    stack: &[String],
    active: Option<&ActiveTheme>,
    url_policy: &template_sec::ThemeUrlPolicy,
    schemas: &opendash_core::registry::RegistryCatalog<
        opendash_core::block_schema::RegisteredBlockSchema,
    >,
    acc: &mut SurfaceScanAcc,
) -> ApiResult<()> {
    inspect_document_template_requirements(document, acc);
    for key in document_parts_and_slot_count_with_schemas(document, schemas)?.0 {
        Box::pin(inspect_part_slot_in_tx(
            tx,
            &key,
            depth + 1,
            stack,
            active,
            url_policy,
            schemas,
            acc,
        ))
        .await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn resolve_and_render_header_footer_with_context_for_locale(
    db: &SqlitePool,
    active_v3: Option<&ActiveTheme>,
    theme_context: &serde_json::Value,
    precompiled_shell: &PrecompiledPublicShell,
    locale: Option<&str>,
    fmt_cfg: &template_sec::RenderFormattingConfig,
    budget: &mut PublicCompositionBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<(Option<String>, Option<String>, bool)> {
    resolve_and_render_header_footer_with_template_data_for_locale(
        db,
        active_v3,
        theme_context,
        precompiled_shell,
        locale,
        fmt_cfg,
        None,
        budget,
        cache,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn resolve_and_render_header_footer_with_template_data_for_locale(
    db: &SqlitePool,
    active_v3: Option<&ActiveTheme>,
    theme_context: &serde_json::Value,
    precompiled_shell: &PrecompiledPublicShell,
    locale: Option<&str>,
    fmt_cfg: &template_sec::RenderFormattingConfig,
    template_data: Option<&content_render::TemplateRenderData<'_>>,
    budget: &mut PublicCompositionBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<(Option<String>, Option<String>, bool)> {
    let mut tx = db.begin().await?;
    let effective_locale = settings::resolve_requested_locale_in_conn(&mut *tx, locale).await?;
    let mut state =
        builder::read_render_context_for_locale_tx(&mut tx, Some(&effective_locale), false, None)
            .await?;
    overlay_preview_theme_blocks_on_state(&mut state, active_v3);
    let schemas = state.unified_block_schemas()?;
    let mut part_docs = Vec::new();
    for slot_key in ["header", "footer"] {
        budget.record_rendered_part(slot_key);
        let target = TemplateCandidate {
            part_key: Some(slot_key.to_owned()),
            ..candidate(TemplateCandidateKind::Part)
        };
        let canonical = target.canonical_key().map_err(ApiError::internal)?;
        if let Some(row) =
            get_typed_override_for_theme_on_connection(&mut *tx, &canonical, active_v3).await?
        {
            part_docs.push(row.document);
        } else if let Some(doc) = theme_part_document(active_v3, &target, &schemas)? {
            part_docs.push(doc);
        }
    }
    if !part_docs.is_empty() {
        let part_refs: Vec<&BuilderDocument> = part_docs.iter().collect();
        collect_db_docs_and_hydrate_state_for_theme_in_tx(
            &mut tx, &mut state, &part_refs, active_v3, false,
        )
        .await?;
    }
    populate_template_entry_schemas_in_conn(&mut tx, &mut state, template_data).await?;
    let url_policy = active_theme_url_policy_in_conn(&mut tx, active_v3, None, None, None).await?;
    let empty_pages = BTreeMap::new();
    let header_search_view: Option<content_render::SearchView> = theme_context
        .get("search")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .filter(|s: &content_render::SearchView| s.is_search_route)
        .map(|mut s| {
            s.is_search_route = false;
            s
        });
    let header_pagination = content_render::PaginationView::empty();
    let header_search = header_search_view
        .as_ref()
        .map(|view| page::BuilderSearchData {
            view,
            entries: &[],
            pagination: &header_pagination,
        });
    let query_bridge: Arc<dyn template_sec::TemplateQueryExecutor> =
        if let Some(qb) = template_data.and_then(|td| td.query_bridge.clone()) {
            qb
        } else {
            let slot_menus = menu::resolve_active_slot_menus_for_path_in_conn(
                &mut *tx,
                None,
                Some(&effective_locale),
            )
            .await?;
            let (_, policy) = settings::load_runtime_policies_in_conn(&mut *tx).await?;
            crate::storage::template_queries::TemplateQueryBridge::new(
                db.clone(),
                effective_locale.clone(),
                false,
                active_v3.map(|a| a.manifest.theme_id.clone()),
                None,
                &slot_menus,
                &state.options,
                &state.site_options,
                policy.unwrap_or_default(),
            )
            .with_current_entry_id(template_data.and_then(|td| td.entry.map(|e| e.id)))
        };
    tx.commit().await?;
    menu::overlay_filtered_menus(&mut state.menus, template_data);
    let context = PublicBuilderContext {
        state: &state,
        active: active_v3,
        theme_context,
        _route_entry: None,
        render_locale: &effective_locale,
        list_pages: &empty_pages,
        list_base_path: "/",
        cache,
        url_policy: &url_policy,
        fmt_cfg,
        search: header_search,
        template_data,
        query_bridge: Some(query_bridge),
    };

    async fn render_shell_slot(
        db: &SqlitePool,
        slot_key: &str,
        precompiled: Option<&template_sec::CompiledTemplateComposition>,
        context: &PublicBuilderContext<'_>,
        budget: &mut PublicCompositionBudget,
    ) -> ApiResult<Option<RenderedLayout>> {
        budget.record_rendered_part(slot_key);
        let target = TemplateCandidate {
            part_key: Some(slot_key.to_owned()),
            ..candidate(TemplateCandidateKind::Part)
        };
        let canonical = target.canonical_key().map_err(ApiError::internal)?;
        let row = {
            let mut conn = db.acquire().await?;
            get_typed_override_for_theme_on_connection(&mut conn, &canonical, context.active)
                .await?
        };
        if let Some(row) = row {
            let schemas = context.state.unified_block_schemas()?;
            let (_, slots, entry_blocks) =
                document_slot_scan_with_schemas(&row.document, &schemas)?;
            validate_content_slots(&target, slots, entry_blocks)?;
            let scope = part_scope_prefix(slot_key, budget.expansions);
            return Ok(Some(
                Box::pin(render_public_builder(
                    db,
                    &row.document,
                    None,
                    0,
                    &[canonical],
                    context,
                    budget,
                    &scope,
                ))
                .await?,
            ));
        }
        if let Some(compiled) = precompiled {
            let html = budget.render_theme_with_config_and_queries(
                compiled,
                context.theme_context,
                None,
                context.fmt_cfg,
                context.query_bridge.as_ref(),
            )?;
            return Ok(Some(RenderedLayout {
                html,
                diagnostics: Vec::new(),
                has_active_contact_form: false,
                needs_blocks_js: budget.render_budget.needs_blocks_js,
                used_entry_content: compiled.has_entry_content(),
                has_popup: false,
            }));
        }
        render_public_part(db, slot_key, 0, &[], context, budget).await
    }

    let header = render_shell_slot(
        db,
        "header",
        precompiled_shell.header.as_deref(),
        &context,
        budget,
    )
    .await?;
    let footer = render_shell_slot(
        db,
        "footer",
        precompiled_shell.footer.as_deref(),
        &context,
        budget,
    )
    .await?;
    let has_form = header.as_ref().is_some_and(|r| r.has_active_contact_form)
        || footer.as_ref().is_some_and(|r| r.has_active_contact_form);
    Ok((header.map(|r| r.html), footer.map(|r| r.html), has_form))
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn resolve_entry_builder_parts(
    db: &SqlitePool,
    document: &BuilderDocument,
    state: &mut BuilderRenderContext,
    active: Option<&ActiveTheme>,
    render_locale: &str,
    list_pages: &BTreeMap<String, i64>,
    list_base_path: &str,
    is_preview: bool,
    query_bridge: Option<Arc<dyn template_sec::TemplateQueryExecutor>>,
    render_budget: &mut page::RenderBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<(
    BTreeMap<String, String>,
    bool,
    bool,
    bool,
    Vec<page::BuilderDiagnostic>,
)> {
    let schemas = state.unified_block_schemas()?;
    let edges = document_parts_and_slot_count_with_schemas(document, &schemas)?.0;
    if edges.is_empty() {
        return Ok((BTreeMap::new(), false, false, false, Vec::new()));
    }
    let (url_policy, effective_bridge) = {
        let mut tx = db.begin().await?;
        collect_db_docs_and_hydrate_state_for_theme_in_tx(
            &mut tx,
            state,
            &[document],
            active,
            is_preview,
        )
        .await?;
        let url_policy =
            active_theme_url_policy_in_conn(&mut *tx, active, None, None, None).await?;
        let qb = if let Some(existing) = query_bridge {
            existing
        } else {
            let slot_menus = menu::resolve_active_slot_menus_for_path_in_conn(
                &mut *tx,
                Some(list_base_path),
                Some(render_locale),
            )
            .await?;
            let (_, policy) = settings::load_runtime_policies_in_conn(&mut *tx).await?;
            crate::storage::template_queries::TemplateQueryBridge::new(
                db.clone(),
                render_locale.to_owned(),
                is_preview,
                active.map(|a| a.manifest.theme_id.clone()),
                Some(list_base_path.to_owned()),
                &slot_menus,
                &state.options,
                &state.site_options,
                policy.unwrap_or_default(),
            )
        };
        tx.commit().await?;
        (url_policy, qb)
    };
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
    let theme_context = serde_json::json!({
        "locale": { "code": render_locale, "search_url": state.locale_search_url },
        "options": state.options,
        "site_options": state.site_options,
        "menus": state.menus,
    });
    let mut parts = BTreeMap::new();
    let mut has_form = false;
    let mut needs_js = render_budget.needs_blocks_js;
    let mut has_popup = false;
    let mut diagnostics = Vec::new();
    if is_preview {
        let mut p_budget = crate::template_sec::PreviewCompositionBudget::with_render_budget(
            std::mem::take(render_budget),
        );
        for key in edges {
            if parts.contains_key(&key) {
                continue;
            }
            p_budget.expansions = p_budget.expansions.saturating_add(1);
            if p_budget.expansions > 128 {
                return Err(ApiError::bad_request(
                    "Template parts exceed 128 expansions.",
                ));
            }
            if let Some(mut rendered) = render_preview_named_part(
                db,
                &key,
                state,
                active,
                &theme_context,
                None,
                render_locale,
                None,
                Some(effective_bridge.clone()),
                &mut p_budget,
                cache,
            )
            .await?
            {
                has_form |= rendered.has_active_contact_form;
                needs_js |= rendered.needs_blocks_js;
                has_popup |= rendered.has_popup;
                diagnostics.append(&mut rendered.diagnostics);
                parts.insert(key, rendered.html);
            }
        }
        *render_budget = p_budget.as_render_budget();
    } else {
        let mut pub_budget =
            PublicCompositionBudget::with_render_budget(std::mem::take(render_budget));
        pub_budget.set_locale_context(active, render_locale, theme_context["locale"].clone());
        let ctx = PublicBuilderContext {
            state,
            active,
            theme_context: &theme_context,
            _route_entry: None,
            render_locale,
            list_pages,
            list_base_path,
            cache,
            url_policy: &url_policy,
            fmt_cfg: &fmt_cfg,
            search: None,
            template_data: None,
            query_bridge: Some(effective_bridge.clone()),
        };
        for key in edges {
            if parts.contains_key(&key) {
                continue;
            }
            pub_budget.charge(1)?;
            if let Some(mut rendered) =
                render_public_part(db, &key, 1, &[], &ctx, &mut pub_budget).await?
            {
                has_form |= rendered.has_active_contact_form;
                needs_js |= rendered.needs_blocks_js;
                has_popup |= rendered.has_popup;
                diagnostics.append(&mut rendered.diagnostics);
                parts.insert(key, rendered.html);
            }
        }
        *render_budget = pub_budget.render_budget;
    }
    render_budget.needs_blocks_js |= needs_js;
    Ok((parts, has_form, needs_js, has_popup, diagnostics))
}
