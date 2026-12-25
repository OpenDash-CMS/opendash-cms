//! Full roots always retain their authored envelope; saved AST replaces main only.
use super::*;

pub(in crate::storage) fn root_target(
    active: &ActiveTheme,
    key: &str,
) -> ApiResult<TemplateCandidate> {
    if let Some(decl) = active
        .manifest
        .templates
        .iter()
        .find(|d| d.canonical_key().ok().as_deref() == Some(key))
    {
        return Ok(decl.candidate());
    }
    if let Some(layout) = key.strip_prefix("page_layout:") {
        let mut target = candidate(TemplateCandidateKind::PageLayout);
        target.layout_key = Some(layout.to_owned());
        return Ok(target);
    }
    Err(ApiError::bad_request(
        "Full template root is not declared by this theme.",
    ))
}

#[allow(clippy::too_many_arguments)]
pub async fn render_theme_root_with_template_data_for_locale(
    db: &SqlitePool,
    target_key: &str,
    source: &str,
    active: Option<&ActiveTheme>,
    theme_context: &serde_json::Value,
    route_entry: Option<(&str, &str)>,
    locale: Option<&str>,
    slot: Option<&str>,
    list_pages: &BTreeMap<String, i64>,
    list_base_path: &str,
    search: Option<page::BuilderSearchData<'_>>,
    template_data: Option<&content_render::TemplateRenderData<'_>>,
    budget: &mut PublicCompositionBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    render_theme_root_with_commerce_runtime(
        db,
        target_key,
        source,
        active,
        theme_context,
        route_entry,
        locale,
        slot,
        list_pages,
        list_base_path,
        search,
        template_data,
        None,
        budget,
        cache,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn render_theme_root_with_commerce_runtime(
    db: &SqlitePool,
    target_key: &str,
    source: &str,
    active: Option<&ActiveTheme>,
    theme_context: &serde_json::Value,
    route_entry: Option<(&str, &str)>,
    locale: Option<&str>,
    slot: Option<&str>,
    list_pages: &BTreeMap<String, i64>,
    list_base_path: &str,
    search: Option<page::BuilderSearchData<'_>>,
    template_data: Option<&content_render::TemplateRenderData<'_>>,
    main_catalog_runtime: Option<&crate::storage::commerce::MainCatalogRuntimeContext>,
    budget: &mut PublicCompositionBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    let active =
        active.ok_or_else(|| ApiError::internal("A full template requires an active source."))?;
    let target = root_target(active, target_key)?;
    let mut tx = db.begin().await?;
    if !active.is_preview_theme {
        let scope = active_theme_scope_in_conn(&mut tx).await?;
        if scope != active.manifest.theme_id {
            return Err(ApiError::precondition_failed(
                "Active theme changed while capturing the full template.",
            ));
        }
    }
    let effective_locale = settings::resolve_requested_locale_in_conn(&mut tx, locale).await?;
    let mut state = builder::read_render_context_for_locale_tx(
        &mut tx,
        Some(&effective_locale),
        false,
        Some(list_base_path),
    )
    .await?;
    state.current_entry_id = template_data.and_then(|td| td.entry.map(|e| e.id));
    if let Some(rt) = main_catalog_runtime {
        state.commerce.main_catalog_runtime = Some(rt.clone());
    }
    overlay_preview_theme_blocks_on_state(&mut state, Some(active));
    let catalog = state.unified_block_schemas()?;
    let parsed = crate::theme::parse_optional_layout_region_preserving_inactive(
        source,
        &catalog,
        &crate::theme::builder_context_for_target(&target),
    )
    .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let record = if parsed.is_some() {
        get_typed_override_for_theme_on_connection(&mut tx, target_key, Some(active)).await?
    } else {
        None
    };
    let document = record
        .as_ref()
        .map(|r| &r.document)
        .or_else(|| parsed.as_ref().map(|p| &p.document));
    if let Some(document) = document {
        let (_, slots, entry_blocks) = document_slot_scan_with_schemas(document, &catalog)?;
        validate_content_slots(&target, slots, entry_blocks)?;
        collect_effective_docs_and_hydrate_state_in_tx(
            &mut tx,
            &mut state,
            &[document],
            Some(active),
            false,
        )
        .await?;
    }
    populate_template_entry_schemas_in_conn(&mut tx, &mut state, template_data).await?;
    let url_policy =
        active_theme_url_policy_in_conn(&mut tx, Some(active), Some(target_key), None, None)
            .await?;
    let fmt_cfg = template_sec::RenderFormattingConfig {
        timezone: state.timezone.clone(),
        l10n_locale: Some(effective_locale.clone()),
        l10n_domain: Some(
            active
                .manifest
                .text_domain
                .clone()
                .unwrap_or_else(|| active.manifest.theme_id.clone()),
        ),
        l10n_catalogs: active.l10n_catalog_map(&effective_locale),
        ..Default::default()
    };
    let locale_context = if let Some(data) = template_data {
        serde_json::to_value(data.locale)?
    } else {
        crate::storage::seo::build_theme_locale_context_in_conn(
            &mut tx,
            Some(&effective_locale),
            crate::storage::seo::ThemeLocaleTarget::None,
        )
        .await?
    };
    let query_bridge: Arc<dyn template_sec::TemplateQueryExecutor> =
        if let Some(qb) = template_data.and_then(|td| td.query_bridge.clone()) {
            qb
        } else {
            let slot_menus = menu::resolve_active_slot_menus_for_path_in_conn(
                &mut *tx,
                Some(list_base_path),
                Some(&effective_locale),
            )
            .await?;
            let (_, policy) = settings::load_runtime_policies_in_conn(&mut *tx).await?;
            crate::storage::template_queries::TemplateQueryBridge::new(
                db.clone(),
                effective_locale.clone(),
                false,
                Some(active.manifest.theme_id.clone()),
                Some(list_base_path.to_owned()),
                &slot_menus,
                &state.options,
                &state.site_options,
                policy.unwrap_or_default(),
            )
            .with_current_entry_id(template_data.and_then(|td| td.entry.map(|e| e.id)))
        };
    tx.commit().await?;
    menu::overlay_filtered_menus(&mut state.menus, template_data);
    let mut effective_context = theme_context.clone();
    content_render::sync_preview_locale_and_search(&mut effective_context, &locale_context);
    let context = PublicBuilderContext {
        state: &state,
        active: Some(active),
        theme_context: &effective_context,
        _route_entry: route_entry,
        render_locale: &effective_locale,
        list_pages,
        list_base_path,
        cache,
        url_policy: &url_policy,
        fmt_cfg: &fmt_cfg,
        search,
        template_data,
        query_bridge: Some(query_bridge),
    };
    let rendered = if let Some(document) = document {
        let mut r = render_public_builder(
            db,
            document,
            slot,
            0,
            &[target_key.to_owned()],
            &context,
            budget,
            "main",
        )
        .await?;
        let mut shell = render_public_theme_segment(
            db,
            target_key,
            source,
            0,
            &[target_key.to_owned()],
            &context,
            budget,
            Some(&r.html),
        )
        .await?;
        r.html = shell.html;
        r.has_active_contact_form |= shell.has_active_contact_form;
        r.needs_blocks_js |= shell.needs_blocks_js;
        r.has_popup |= shell.has_popup;
        r.diagnostics.append(&mut shell.diagnostics);
        r
    } else {
        render_public_theme_segment(
            db,
            target_key,
            source,
            0,
            &[target_key.to_owned()],
            &context,
            budget,
            slot,
        )
        .await?
    };
    Ok(rendered)
}
