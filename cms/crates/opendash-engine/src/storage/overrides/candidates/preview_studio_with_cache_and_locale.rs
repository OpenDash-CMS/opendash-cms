use super::*;

#[allow(clippy::too_many_arguments)]
pub async fn preview_studio_with_cache_and_locale(
    db: &SqlitePool,
    themes_root: &Path,
    actor: &SessionContext,
    target: &TemplateCandidate,
    document: Option<&BuilderDocument>,
    preview_entry: Option<&TemplatePreviewEntry>,
    preview_term: Option<&TemplatePreviewTerm>,
    preview_annotations: bool,
    transient: Option<&TransientStudioOverrides>,
    preview_locale: Option<&str>,
    preview_context: Option<&TemplatePreviewContext>,
    cache: &page::BlockTemplateCache,
) -> ApiResult<StudioPreviewResult> {
    use TemplateCandidateKind as K;
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let mut tx = db.begin().await?;
    let effective_locale =
        settings::resolve_requested_locale_in_conn(&mut *tx, preview_locale).await?;
    validate_typed_target_in_tx(&mut tx, target).await?;
    let active = theme::load_render_theme_in_conn(&mut tx, themes_root).await?;
    let contextual_parent = if let Some(context) = preview_context {
        Some(contextual_parent_in_tx(&mut tx, target, context, active.as_ref()).await?)
    } else {
        None
    };
    let data_target = contextual_parent
        .clone()
        .unwrap_or(preview_data_target(target, active.as_ref())?);

    validate_transient_options_pages_refs_in_conn(
        &mut tx,
        active.as_ref().map(|a| a.manifest.theme_id.as_str()),
        transient.and_then(|t| t.options_pages.as_ref()),
    )
    .await?;
    let url_policy =
        active_theme_url_policy_in_conn(&mut tx, active.as_ref(), Some(&key), None, None).await?;
    let mut state =
        builder::read_render_context_for_locale_tx(&mut tx, Some(&effective_locale), true, None)
            .await?;
    overlay_preview_theme_blocks_on_state(&mut state, active.as_ref());
    state.commerce.is_shop_template_preview = is_commerce_shop_target(&data_target);
    let mut options_richtext_nonces = template_sec::RichTextNonceTable::default();
    let (general, pub_settings, site_options, options, menus) = build_preview_context_in_tx(
        &mut tx,
        active.as_ref(),
        transient,
        &effective_locale,
        Some(&mut options_richtext_nonces),
    )
    .await?;
    state.site_options = site_options.clone();
    state.options = options.clone();
    filter_featured_option_in_conn(&mut tx, &mut state.options, &effective_locale).await?;
    for (slot_key, view) in &menus {
        state
            .menus
            .insert(slot_key.clone(), serde_json::to_value(view)?);
    }
    if let Some(slot_ov) = transient.and_then(|t| t.menu_slots.as_ref()) {
        for (slot_key, maybe_id) in slot_ov {
            if maybe_id.is_none() {
                state.menus.remove(slot_key);
            }
        }
    }
    state.timezone = general.timezone.clone();
    let fmt_cfg = template_sec::RenderFormattingConfig {
        timezone: state.timezone.clone(),
        date_format: general.date_format.clone(),
        time_format: general.time_format.clone(),
        l10n_locale: Some(effective_locale.clone()),
        l10n_domain: active.as_ref().map(|a| {
            a.manifest
                .text_domain
                .clone()
                .unwrap_or_else(|| a.manifest.theme_id.clone())
        }),
        l10n_catalogs: active
            .as_ref()
            .map(|a| a.l10n_catalog_map(&effective_locale))
            .unwrap_or_default(),
    };
    let site = SiteContext {
        title: &general.site_title,
        tagline: &general.tagline,
        timezone: &general.timezone,
        origin: normalized_origin(pub_settings.public_origin.as_deref()),
        current_year: content_render::current_year_in_timezone(&general.timezone),
    };

    let actor_role = actor_field_role(actor);
    let entry = resolve_preview_entry(
        &mut tx,
        &data_target,
        preview_entry,
        active.as_ref(),
        &effective_locale,
        actor_role,
    )
    .await?;
    let mut diagnostics = Vec::new();
    let mut has_active_contact_form = false;
    let mut route = None;
    let mut shared_rb = page::RenderBudget::new();
    shared_rb.locale = effective_locale.clone();
    if let Some(theme) = active.as_ref() {
        shared_rb
            .icon_nonces
            .set_shared_icons(theme.icon_geometry());
    }
    let resolved_term = resolve_preview_term_in_tx(
        &mut tx,
        &data_target,
        preview_term,
        &effective_locale,
        Some(&mut shared_rb.richtext_nonces),
    )
    .await?;
    shared_rb.richtext_nonces.extend(options_richtext_nonces);
    let mut built_entry: Option<(
        content_render::EntryView,
        Vec<content_render::BreadcrumbItem>,
    )> = None;
    let mut entry_has_builder_body = false;
    let (mut theme_context, body) = if let Some((record, effective_schema)) = &entry {
        route = Some((record.content_type_key.as_str(), record.slug.as_str()));
        let built = build_entry_preview_context_in_tx(
            &mut tx,
            record,
            effective_schema,
            actor_role,
            active.as_ref(),
            &site,
            &site_options,
            &options,
            &menus,
            route_kind_for_candidate(data_target.kind),
            &effective_locale,
            transient,
            Some(&mut shared_rb.richtext_nonces),
        )
        .await?;
        let built_view = built.view;
        let built_breadcrumbs = built.breadcrumbs;
        let definition = &effective_schema.base.descriptor;
        let raw_body_has_blocks = record
            .values
            .get("body")
            .and_then(serde_json::Value::as_str)
            .is_some_and(opendash_core::builder_blocks::contains_blocks);
        let builder_rendered = if raw_body_has_blocks
            && definition.settings.supports(ContentSupport::Builder)
            && record.content_type_key != "pattern"
        {
            tx.rollback().await?;
            let rendered_opt = builder::preview_saved_page_body_with_options_and_budget(
                db,
                actor,
                &record.content_type_key,
                record.id,
                active.as_ref(),
                Some(&site_options),
                Some(&options),
                Some(general.timezone.as_str()),
                None,
                &mut shared_rb,
                cache,
            )
            .await?;
            tx = db.begin().await?;
            if let Some(mut rendered) = rendered_opt {
                diagnostics.append(&mut rendered.diagnostics);
                Some(rendered.html)
            } else {
                None
            }
        } else {
            None
        };
        entry_has_builder_body = builder_rendered.is_some();
        let body = builder_rendered.map(Ok).unwrap_or_else(|| {
            let html = content_render::render_single_with_context_for_locale(
                definition,
                &built_view,
                None,
                &site,
                built.archive_url.as_deref(),
                &built_breadcrumbs,
                &fmt_cfg,
                &effective_locale,
            )?;
            crate::document::normalize_document_with_policy(
                &html,
                crate::document::DocumentNormalizeOptions {
                    allow_trusted_theme_markup: false,
                    allow_admin_media_preview: true,
                },
            )
            .map(|doc| doc.body_fragment)
            .map_err(|_| ApiError::bad_request("Invalid preview body."))
        })?;
        built_entry = Some((built_view, built_breadcrumbs));
        (built.theme_context, body)
    } else {
        let custom_options =
            crate::storage::options_pages::load_active_custom_options_public_with_overrides_in_conn(
                &mut tx,
                Some(&effective_locale),
                true,
                transient.and_then(|t| t.options_pages.as_ref()),
                Some(&mut shared_rb.richtext_nonces),
            )
            .await?;
        let theme_context = build_placeholder_preview_theme_context(
            &data_target,
            active.as_ref(),
            &site,
            &site_options,
            &options,
            &custom_options,
            &menus,
            &effective_locale,
        )?;
        (
            theme_context,
            "<div data-template-preview-placeholder>Preview content</div>".to_owned(),
        )
    };
    if body.len() > template_sec::MAX_RENDERED_HTML_BYTES {
        return Err(ApiError::bad_request("Preview output exceeds 512 KiB."));
    }

    let slot_fragment = crate::document::normalize_document_with_policy(
        &body,
        crate::document::DocumentNormalizeOptions {
            allow_trusted_theme_markup: true,
            allow_admin_media_preview: true,
        },
    )
    .map(|parts| {
        let mut f = parts.authorized_styles.concat();
        f.push_str(&parts.body_fragment);
        f
    })
    .unwrap_or_else(|_| body.clone());

    let scope = if preview_annotations {
        RenderAnnotationScope::TemplateAll
    } else {
        RenderAnnotationScope::None
    };
    let mut preview_budget = PreviewCompositionBudget::with_render_budget(shared_rb.clone());
    if contextual_parent.is_some() {
        if let Some(doc) = document {
            let prior = effective_prior_document_in_tx(&mut tx, target, active.as_ref()).await?;
            let key = target
                .part_key
                .clone()
                .ok_or_else(|| ApiError::bad_request("Expected shared part"))?;
            validate_typed_document_with_context_in_tx(
                &mut tx,
                target,
                doc,
                prior.as_ref(),
                true,
                Some(&effective_locale),
            )
            .await?;
            validate_effective_roles_in_tx(&mut tx, target, doc, active.as_ref()).await?;
            preview_budget
                .transient_part_documents
                .insert(key.clone(), doc.clone());
            preview_budget.editable_part_key = Some(key);
        } else {
            preview_budget.editable_part_key = target.part_key.clone();
        }
    }

    let mut public_budget = PublicCompositionBudget::with_render_budget(shared_rb);
    let preview_locale_ctx = crate::storage::seo::build_theme_locale_context_in_conn(
        &mut tx,
        Some(&effective_locale),
        crate::storage::seo::ThemeLocaleTarget::None,
    )
    .await?;
    content_render::sync_preview_locale_and_search(&mut theme_context, &preview_locale_ctx);
    public_budget.set_locale_context(active.as_ref(), &effective_locale, preview_locale_ctx);
    let preview_search_view = (data_target.kind == K::Search).then(|| {
        content_render::SearchView::preview_sample(&state.locale_search_url, &effective_locale)
    });
    let preview_search_entries = if target.kind == K::Search {
        content_render::SearchView::preview_sample_entries(&effective_locale)
    } else {
        Vec::new()
    };
    let preview_search_pagination = PaginationView::empty();
    let preview_search = preview_search_view
        .as_ref()
        .map(|view| page::BuilderSearchData {
            view,
            entries: &preview_search_entries,
            pagination: &preview_search_pagination,
        });
    let mut canvas_layout = is_canvas_target(active.as_ref(), target);
    let _main_scope = if target.kind == K::Part {
        part_scope_prefix(target.part_key.as_deref().unwrap_or("part"), 0)
    } else {
        "ov".to_owned()
    };

    enum PreviewMainPlan<'a> {
        DraftDoc(&'a BuilderDocument),
        Resolved(TemplateResolution),
    }
    let main_plan = if let Some(doc) = document {
        let prior = effective_prior_document_in_tx(&mut tx, target, active.as_ref()).await?;
        validate_typed_document_with_context_in_tx(
            &mut tx,
            target,
            doc,
            prior.as_ref(),
            true,
            Some(&effective_locale),
        )
        .await?;
        PreviewMainPlan::DraftDoc(doc)
    } else {
        let chain = build_reset_candidate_chain_for_locale_in_conn(
            &mut tx,
            target,
            Some(&effective_locale),
        )
        .await?;
        let resolved = resolve_template_2axis_on_connection(
            &mut tx,
            &chain,
            active.as_ref().map(|a| &a.templates),
            active.as_ref().map(|a| &a.parts),
            active.as_ref().map(|a| &a.page_layouts),
        )
        .await?;
        match &resolved {
            TemplateResolution::DbOverride(record) => {
                canvas_layout = is_canvas_target(active.as_ref(), &record.target);
            }
            TemplateResolution::ActiveTheme { target_key, .. } => {
                canvas_layout = is_canvas_resolved_key(active.as_ref(), target_key);
            }
            TemplateResolution::PluginFallback { .. } | TemplateResolution::CoreFallback => {
                canvas_layout = false;
            }
        }
        PreviewMainPlan::Resolved(resolved)
    };

    let contextual_resolution = contextual_preview_resolution_in_tx(
        &mut tx,
        contextual_parent.as_ref(),
        active.as_ref(),
        &effective_locale,
    )
    .await?;
    let mut shell_part_docs = Vec::new();
    if target.kind != K::Part && !canvas_layout {
        for slot_key in ["header", "footer"] {
            let part_target = TemplateCandidate {
                part_key: Some(slot_key.to_owned()),
                ..candidate(K::Part)
            };
            let canonical = part_target.canonical_key().map_err(ApiError::bad_request)?;
            if let Some(row) = get_typed_override_on_connection(&mut *tx, &canonical).await? {
                shell_part_docs.push(row.document);
            }
        }
    }
    {
        let mut hydrate_roots: Vec<&BuilderDocument> = shell_part_docs.iter().collect();
        if let Some(TemplateResolution::DbOverride(parent)) = &contextual_resolution {
            hydrate_roots.push(&parent.document);
        }
        match &main_plan {
            PreviewMainPlan::DraftDoc(doc) => hydrate_roots.push(doc),
            PreviewMainPlan::Resolved(TemplateResolution::DbOverride(record)) => {
                hydrate_roots.push(&record.document);
            }
            _ => {}
        }
        state.current_entry_id = entry.as_ref().map(|(e, _)| e.id);
        if !hydrate_roots.is_empty() {
            collect_db_docs_and_hydrate_state_in_tx(&mut tx, &mut state, &hydrate_roots, true)
                .await?;
        }
    }

    let (draft_ref, resolved_ref) = match &main_plan {
        PreviewMainPlan::DraftDoc(d) => (Some(*d), None),
        PreviewMainPlan::Resolved(r) => (None, Some(r)),
    };
    let mut surface = inspect_preview_surfaces_in_tx(
        &mut tx,
        target,
        draft_ref,
        resolved_ref,
        active.as_ref(),
        &url_policy,
        canvas_layout,
    )
    .await?;
    if let (Some(parent), Some(resolution)) = (&contextual_parent, &contextual_resolution) {
        let parent_surface = inspect_preview_surfaces_in_tx(
            &mut tx,
            parent,
            None,
            Some(resolution),
            active.as_ref(),
            &url_policy,
            is_canvas_target(active.as_ref(), parent),
        )
        .await?;
        surface.merge_preview_surface(parent_surface);
    }
    let real_entry_ref = entry
        .as_ref()
        .zip(built_entry.as_ref())
        .map(|((rec, eff), (bv, bc))| (rec, eff, bv, bc.clone()));
    let mut owned_td = build_preview_template_data_in_tx(
        &mut tx,
        BuildPreviewTemplateDataInput {
            target: &data_target,
            site_options: &site_options,
            menus_by_slot: menus.clone(),
            locale: &effective_locale,
            actor_role,
            surface: &surface,
            real_entry: real_entry_ref,
            entry_body_html: entry_has_builder_body.then(|| slot_fragment.clone()),
            entry_has_builder_body,
            resolved_term: resolved_term.as_ref(),
        },
        Some(&mut preview_budget.richtext_nonces),
    )
    .await?;
    let (_, html_policy) = settings::load_runtime_policies_in_conn(&mut *tx).await?;
    let query_bridge: Arc<dyn template_sec::TemplateQueryExecutor> =
        crate::storage::template_queries::TemplateQueryBridge::new(
            db.clone(),
            effective_locale.clone(),
            true,
            active.as_ref().map(|a| a.manifest.theme_id.clone()),
            None,
            &menus,
            &options,
            &site_options,
            html_policy.unwrap_or_default(),
        )
        .with_current_entry_id(entry.as_ref().map(|(e, _)| e.id));
    owned_td.query_bridge = Some(query_bridge.clone());
    owned_td.sync_html_collections(&mut theme_context)?;
    let td = owned_td.as_render_data(&site);
    populate_template_entry_schemas_in_conn(&mut tx, &mut state, Some(&td)).await?;
    let (_, bcp47_tag, dir) =
        settings::get_locale_bcp47_and_dir_in_conn(&mut *tx, Some(&effective_locale)).await?;
    let resolved_sample = serde_json::json!({
        "mode": if entry.is_some() || resolved_term.is_some() || !td.archive_entries.is_empty() { "real" } else { "sample" },
        "entry_id": entry.as_ref().map(|(e, _)| e.id),
        "type_key": entry.as_ref().map(|(e, _)| e.content_type_key.as_str()),
        "term_id": resolved_term.as_ref().map(|(t, _)| t.id),
        "locale": effective_locale,
    });
    let resolution_details = public_preview_resolution_in_tx(
        &mut tx,
        &data_target,
        &key,
        active.as_ref(),
        entry.as_ref().map(|(entry, _)| entry),
        resolved_term.as_ref().map(|(term, _)| term),
        &td,
        &effective_locale,
    )
    .await?;
    let candidate_token = if let Some(document) = document {
        let snapshot = template_document_in_tx(&mut tx, themes_root, target).await?;
        Some(candidate_fence_in_tx(&mut tx, active.as_ref(), target, document, &snapshot).await?)
    } else {
        None
    };
    let commerce_on = settings::is_commerce_enabled_in_conn(&mut *tx)
        .await
        .unwrap_or(false);
    tx.rollback().await?;

    let (source, draft) = match &main_plan {
        PreviewMainPlan::DraftDoc(doc) => (None, Some(*doc)),
        PreviewMainPlan::Resolved(TemplateResolution::DbOverride(r)) => (None, Some(&r.document)),
        PreviewMainPlan::Resolved(TemplateResolution::ActiveTheme { target_key, html }) => {
            (Some((target_key.as_str(), html.as_str())), None)
        }
        _ => (None, None),
    };
    let (p_src, p_draft, p_scope) = if contextual_parent.is_some() {
        (None, None, RenderAnnotationScope::None)
    } else {
        (source, draft, scope)
    };
    let rendered = render_preview_document(
        db,
        contextual_parent.as_ref().unwrap_or(target),
        p_src,
        p_draft,
        Some(&slot_fragment),
        PreviewDocumentInputs {
            active: active.as_ref(),
            state: &mut state,
            theme_context: &theme_context,
            route,
            locale: &effective_locale,
            cache,
            policy: &url_policy,
            formatting: &fmt_cfg,
            search: preview_search,
            data: Some(&td),
            query_bridge: Some(query_bridge),
        },
        &mut preview_budget,
        p_scope,
    )
    .await?;
    diagnostics.extend(rendered.diagnostics);
    has_active_contact_form |= rendered.has_active_contact_form;
    let seo = crate::seo::SeoView::for_noindex_page_with_dir(&bcp47_tag, &dir, &general.site_title);
    let enq = preview_enqueued_styles(
        active.as_ref(),
        preview_condition(target.kind),
        &site_options,
    );
    let full_html =
        finalize_preview_html_document(&rendered.html, &seo, &enq, &preview_budget, commerce_on)?;
    Ok(StudioPreviewResult {
        resolved_sample,
        resolution_details,
        candidate_token,
        layout: RenderedLayout {
            has_active_contact_form,
            needs_blocks_js: preview_budget.needs_blocks_js,
            used_entry_content: false,
            has_popup: false,
            html: full_html,
            diagnostics,
        },
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn preview_studio_with_cache(
    db: &SqlitePool,
    themes_root: &Path,
    actor: &SessionContext,
    target: &TemplateCandidate,
    document: Option<&BuilderDocument>,
    preview_entry: Option<&TemplatePreviewEntry>,
    preview_annotations: bool,
    transient: Option<&TransientStudioOverrides>,
    cache: &page::BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    preview_studio_with_cache_and_locale(
        db,
        themes_root,
        actor,
        target,
        document,
        preview_entry,
        None,
        preview_annotations,
        transient,
        None,
        None,
        cache,
    )
    .await
    .map(|r| r.layout)
}
