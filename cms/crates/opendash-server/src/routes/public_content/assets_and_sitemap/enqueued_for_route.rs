use super::*;
use crate::routes::public_content::admin_bar;

pub(crate) fn enqueued_for_route(
    active: Option<&theme_storage::ActiveTheme>,
    condition: EnqueueCondition,
) -> ResolvedEnqueuedAssets {
    active.map_or_else(ResolvedEnqueuedAssets::default, |active| {
        active.enqueued_assets(condition)
    })
}

pub(crate) fn apply_design_tokens_override(
    enqueued: &mut ResolvedEnqueuedAssets,
    active: Option<&theme_storage::ActiveTheme>,
    site_options: &std::collections::BTreeMap<String, serde_json::Value>,
) {
    enqueued.apply_design_tokens_override(
        active.and_then(|a| a.manifest.design_tokens.as_ref()),
        site_options,
    );
}

/// A missing or withdrawn Reading Page renders only a non-entry context. The
/// status and robots header remain authoritative even if an Index template
/// supplies the visual shell.
pub(crate) async fn render_not_found_response_for_locale(
    db: &SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    locale: Option<&str>,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Response> {
    let active = if let Some(preview) = services.and_then(|s| s.preview_theme.clone()) {
        Some(preview)
    } else {
        match themes_root {
            Some(Extension(root)) => theme_storage::load_render_theme(db, &root.0).await?,
            None => None,
        }
    };
    let site = settings::get_general_for_locale(db, locale).await?;
    let pub_settings = settings::get_public(db).await?;
    let mut richtext_nonces = crate::template_sec::RichTextNonceTable::default();
    let (site_opts, opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        db,
        active.as_ref(),
        locale,
        Some(&mut richtext_nonces),
    )
    .await?;
    let (resolved_locale, bcp47_tag, dir) = settings::get_locale_bcp47_and_dir(db, locale).await?;
    let site_ctx = SiteContext {
        title: &site.site_title,
        tagline: &site.tagline,
        timezone: &site.timezone,
        origin: normalized_origin(pub_settings.public_origin.as_deref()),
        current_year: content_render::current_year_in_timezone(&site.timezone),
    };
    let _fmt_cfg = crate::template_sec::RenderFormattingConfig {
        timezone: site.timezone.clone(),
        ..Default::default()
    };
    let mut budget = overrides::PublicCompositionBudget::default();
    budget.render_budget.richtext_nonces.extend(richtext_nonces);
    let custom_opts = crate::storage::options_pages::load_active_custom_options_public(
        db,
        Some(&resolved_locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let locale_ctx =
        seo::build_theme_locale_context(db, Some(&resolved_locale), seo::ThemeLocaleTarget::None)
            .await?;
    let inactive_search = content_render::SearchView::inactive_for_locale_ctx(&locale_ctx);
    budget.set_locale_context(active.as_ref(), &resolved_locale, locale_ctx);
    budget.render_budget.locale = resolved_locale.clone();
    budget.render_budget.page_canonical_url = Some(public_content::format_public_canonical_url(
        pub_settings.public_origin.as_deref(),
        "/",
    ));
    let l10n = content_render::core_l10n(&resolved_locale);
    budget.render_budget.page_title = Some(l10n.not_found_title.to_string());
    let breadcrumbs = content_render::not_found_breadcrumbs(
        &l10n.home_label,
        Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
        content_render::DEFAULT_BREADCRUMB_NOT_FOUND_LABEL,
    );
    let pagination = PaginationView::empty();
    let empty_entries = Vec::new();
    let cache = crate::page::BlockTemplateCache::global();
    let body = resolve_public_template_html(
        db,
        &overrides::build_candidates(&PublicTemplateContext::NotFound)?,
        active.as_ref(),
        &site_ctx,
        &site_opts,
        &opts,
        locale,
        &format!("<main><h1>{}</h1></main>", l10n.not_found_title),
        None,
        PublicRouteContext {
            route_kind: "not_found",
            route_path: None,
            resolved_locale: &resolved_locale,
            locale_target: seo::ThemeLocaleTarget::None,
            entry_id: None,
            entry_type_key: None,
            entry_schema: None,
            entry_body_html: None,
            entry_has_builder_body: false,
            custom_options: &custom_opts,
            breadcrumbs: &breadcrumbs,
            pagination: &pagination,
            archive_url: None,
            previous_url: None,
            next_url: None,
            entries: &empty_entries,
            taxonomy: None,
            term: None,
            term_schema: None,
            term_summary: None,
            active_filter_term_id: None,
            content_type: None,
            archive_type: None,
            entry: None,
            list_pages: None,
            search: &inactive_search,
            commerce: None,
            main_catalog_runtime: None,
            current_customer: services.and_then(|s| s.current_customer.as_ref()),
            cart_token_hash: services.and_then(|s| s.cart_token_hash.as_deref()),
            cart_used: services.map(|s| s.cart_used.clone()),
        },
        &mut budget,
        cache,
    )
    .await?;
    let (header_html, footer_html, shell_has_form): (Option<String>, Option<String>, bool) =
        (None, None, false);
    let view =
        crate::seo::SeoView::for_noindex_page_with_dir(&bcp47_tag, &dir, &l10n.not_found_title);
    let mut enqueued = enqueued_for_route(active.as_ref(), EnqueueCondition::NotFound);
    apply_design_tokens_override(&mut enqueued, active.as_ref(), &site_opts);
    let html = content_render::compose_document_with_seo_with_assets(
        header_html.as_deref(),
        &body.html,
        footer_html.as_deref(),
        &view,
        &["od-route-not-found"],
        &enqueued,
        active.is_some(),
    )?;
    let html = apply_public_render_hooks(
        html,
        services,
        "not_found",
        "/404",
        "",
        true,
        &resolved_locale,
        &body.theme_context,
        &budget,
    )
    .await?;
    let html = content_render::finalize_document_icons(html, &budget.render_budget.icon_nonces)?;
    let html = content_render::finalize_document_images(html, &budget.render_budget.image_nonces)?;
    let html =
        content_render::finalize_document_richtext(html, &budget.render_budget.richtext_nonces)?;
    let html = content_render::finalize_document_commerce_shell(
        content_render::finalize_document_blocks_js(
            html,
            body.needs_blocks_js || budget.render_budget.needs_blocks_js,
        )?,
        services
            .and_then(|s| s.commerce_shell_config(&resolved_locale))
            .as_ref(),
    )?;
    let csp_policy = crate::routes::public::resolve_services_csp_policy(db, services).await;
    let mut response = crate::routes::public::rendered_layout_with_csp_policy(
        html,
        body.has_active_contact_form || shell_has_form,
        &csp_policy,
    );
    *response.status_mut() = StatusCode::NOT_FOUND;
    response = crate::routes::public::apply_preview_theme_response_headers(response, services);
    response
        .headers_mut()
        .insert("X-Robots-Tag", "noindex".parse().expect("static header"));
    Ok(response)
}

/// Called by the canonical fallback router.
/// The incoming route must already have been resolved by storage.
pub(crate) async fn render_canonical_archive(
    db: SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    type_key: String,
    locale: String,
    canonical_base: String,
    raw: Option<String>,
    services: Option<PublicRenderServices>,
) -> ApiResult<Response> {
    if type_key == "post"
        && matches!(
            seo::reading_page_state_for_locale(&db, Some(&locale), false).await?,
            ReadingPageState::Missing
        )
    {
        return render_not_found_response_for_locale(
            &db,
            themes_root,
            Some(&locale),
            services.as_ref(),
        )
        .await;
    }
    // Enforce the CPT's public/archive settings before loading or rendering
    // content. The storage archive query independently checks this policy.
    public_content::require_public_archive(&db, &type_key).await?;
    let query =
        parse_query(raw.as_deref(), QueryScope::ContentArchive).map_err(ApiError::bad_request)?;
    let _context = PublicRequestContext::Archive {
        type_key: type_key.clone(),
        query: query.clone(),
        canonical_path: CanonicalUrlBuilder::with_query(
            canonical_base.clone(),
            query.clone(),
            QueryScope::ContentArchive,
        ),
    };
    let page = query.page;
    let filters = EntryFilters {
        category_id: query.filters.category_id,
        tag_id: query.filters.tag_id,
        taxonomy_key: query.filters.taxonomy_key.clone(),
        term_id: query.filters.term_id,
        include_descendants: query.filters.descendants,
        locale: Some(locale.clone()),
    };
    let effective_schema = content_storage::load_effective_content_schema(&db, &type_key)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy loại nội dung."))?;
    let schema = &effective_schema.base.descriptor;
    let per_page = i64::from(schema.settings.archive_per_page).max(1);
    let offset = (page - 1) * per_page;
    let (records, total_items) = public_content::list_published_archive_with_total(
        &db,
        &type_key,
        per_page,
        offset,
        filters,
        crate::storage::entries::PublishedListSort::from_content_default_sort(
            schema.settings.default_sort,
        ),
    )
    .await?;
    let has_more = offset.saturating_add(per_page) < total_items;
    let active_v3 = if let Some(preview) = services.as_ref().and_then(|s| s.preview_theme.clone()) {
        Some(preview)
    } else {
        match themes_root {
            Some(Extension(ref root)) => theme_storage::load_render_theme(&db, &root.0).await?,
            None => None,
        }
    };
    let candidates = overrides::build_candidates(&PublicTemplateContext::Archive {
        content_type: type_key.clone(),
    })?;
    let (cpt_candidates, generic_candidates): (Vec<_>, Vec<_>) = candidates
        .into_iter()
        .partition(|c| c.content_type.is_some());
    let is_plugin_cpt = matches!(
        effective_schema.base.owner,
        opendash_core::registry::ResourceOwner::Plugin(_)
    );
    let mut resolution = if is_plugin_cpt {
        overrides::resolve_template_2axis(
            &db,
            &cpt_candidates,
            active_v3.as_ref().map(|v| &v.templates),
            active_v3.as_ref().map(|v| &v.parts),
            active_v3.as_ref().map(|v| &v.page_layouts),
        )
        .await?
    } else {
        let mut all = cpt_candidates;
        all.extend(generic_candidates.clone());
        overrides::resolve_template_2axis(
            &db,
            &all,
            active_v3.as_ref().map(|v| &v.templates),
            active_v3.as_ref().map(|v| &v.parts),
            active_v3.as_ref().map(|v| &v.page_layouts),
        )
        .await?
    };
    if is_plugin_cpt
        && matches!(resolution, overrides::TemplateResolution::CoreFallback)
        && let opendash_core::registry::ResourceOwner::Plugin(ref plugin_id) =
            effective_schema.base.owner
    {
        let fallback_name = format!("archive-{type_key}.html");
        resolution = crate::storage::plugin_templates::resolve_plugin_cpt_fallback(
            &db,
            themes_root.as_ref().map(|Extension(root)| root.0.as_path()),
            active_v3.as_ref(),
            plugin_id,
            &fallback_name,
            &generic_candidates,
        )
        .await?;
    }
    let pre_inspected = template_data::inspect_surface_for_resolution(
        &db,
        &resolution,
        active_v3.as_ref(),
        Some(&effective_schema),
        None,
    )
    .await?;
    let mut archive_richtext_nonces = crate::template_sec::RichTextNonceTable::default();
    let entries = {
        let mut conn = db.acquire().await?;
        public_content::hydrate_entry_views_projected_in_conn(
            &mut conn,
            records,
            Some(&locale),
            false,
            FieldRole::Editor,
            Some(&mut archive_richtext_nonces),
            &pre_inspected.inspection.loop_projection,
        )
        .await?
    };
    let previous = (page > 1)
        .then(|| {
            Some(CanonicalUrlBuilder::with_query(
                canonical_base.clone(),
                PublicQuery {
                    page: page - 1,
                    ..query.clone()
                },
                QueryScope::ContentArchive,
            ))
        })
        .flatten();
    let next = (has_more && page < MAX_ARCHIVE_PAGE)
        .then(|| {
            Some(CanonicalUrlBuilder::with_query(
                canonical_base.clone(),
                PublicQuery {
                    page: page + 1,
                    ..query.clone()
                },
                QueryScope::ContentArchive,
            ))
        })
        .flatten();
    let pagination = PaginationView::compute(
        page,
        per_page,
        total_items,
        previous.clone(),
        next.clone(),
        |p| {
            Some(CanonicalUrlBuilder::with_query(
                canonical_base.clone(),
                PublicQuery {
                    page: p,
                    ..query.clone()
                },
                QueryScope::ContentArchive,
            ))
        },
    );
    let display_type_label =
        content_render::localized_core_content_type_label(&type_key, &schema.label, &locale);
    let breadcrumbs = content_render::archive_breadcrumbs(
        content_render::core_l10n(&locale).home_label.as_ref(),
        Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
        display_type_label,
        Some(canonical_base.clone()),
    );
    let site = settings::get_general_for_locale(&db, Some(&locale)).await?;
    let pub_settings = settings::get_public(&db).await?;
    let mut richtext_nonces = crate::template_sec::RichTextNonceTable::default();
    let (site_opts, theme_opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        &db,
        active_v3.as_ref(),
        Some(&locale),
        Some(&mut richtext_nonces),
    )
    .await?;
    let site_ctx = SiteContext {
        title: &site.site_title,
        tagline: &site.tagline,
        timezone: &site.timezone,
        origin: normalized_origin(pub_settings.public_origin.as_deref()),
        current_year: content_render::current_year_in_timezone(&site.timezone),
    };
    let fmt_cfg = crate::template_sec::RenderFormattingConfig {
        timezone: site.timezone.clone(),
        date_format: site.date_format.clone(),
        time_format: site.time_format.clone(),
        ..Default::default()
    };
    let mut localized_schema = schema.clone();
    localized_schema.label = display_type_label.to_owned();
    let fallback_html = content_render::render_archive_with_site_and_config_for_locale(
        &localized_schema,
        &entries,
        previous.as_deref(),
        next.as_deref(),
        &pagination,
        &breadcrumbs,
        None,
        None,
        &site_ctx,
        &fmt_cfg,
        &locale,
    )?;
    let mut budget = overrides::PublicCompositionBudget::default();
    budget.render_budget.richtext_nonces.extend(richtext_nonces);
    budget
        .render_budget
        .richtext_nonces
        .extend(archive_richtext_nonces);
    let custom_opts = crate::storage::options_pages::load_active_custom_options_public(
        &db,
        Some(&locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let locale_ctx = seo::build_theme_locale_context(
        &db,
        Some(&locale),
        seo::ThemeLocaleTarget::Archive {
            type_key: &type_key,
        },
    )
    .await?;
    let inactive_search = content_render::SearchView::inactive_for_locale_ctx(&locale_ctx);
    budget.set_locale_context(active_v3.as_ref(), &locale, locale_ctx);
    budget.render_budget.locale = locale.clone();
    let canonical_for_archive = if query.page > 1 {
        CanonicalUrlBuilder::with_query(
            canonical_base.clone(),
            query.clone(),
            QueryScope::ContentArchive,
        )
    } else {
        canonical_base.clone()
    };
    budget.render_budget.page_canonical_url = Some(public_content::format_public_canonical_url(
        pub_settings.public_origin.as_deref(),
        &canonical_for_archive,
    ));
    budget.render_budget.page_title = Some(display_type_label.to_owned());
    // Do not export ContentTypeDefinition fields/settings/defaults to a
    // public theme: field-level access is represented exclusively by
    // exposure-filtered EntryView values.
    let ct_value = serde_json::json!({ "key": schema.key, "label": display_type_label });
    let cache = crate::page::BlockTemplateCache::global();
    let tpl_key = resolution
        .effective_source()
        .target_key
        .unwrap_or_else(|| format!("archive:type:{type_key}"));
    let body = render_resolved_public_template_html_with_surface(
        &db,
        resolution,
        active_v3.as_ref(),
        &site_ctx,
        &site_opts,
        &theme_opts,
        Some(&locale),
        &fallback_html,
        None,
        PublicRouteContext {
            route_kind: "archive",
            route_path: Some(&canonical_base),
            resolved_locale: &locale,
            locale_target: seo::ThemeLocaleTarget::Archive {
                type_key: &type_key,
            },
            entry_id: None,
            entry_type_key: None,
            entry_schema: None,
            entry_body_html: None,
            entry_has_builder_body: false,
            custom_options: &custom_opts,
            breadcrumbs: &breadcrumbs,
            pagination: &pagination,
            archive_url: Some(&canonical_base),
            previous_url: previous.as_deref(),
            next_url: next.as_deref(),
            entries: &entries,
            taxonomy: None,
            term: None,
            term_schema: None,
            term_summary: None,
            active_filter_term_id: query
                .filters
                .term_id
                .or(query.filters.category_id)
                .or(query.filters.tag_id),
            content_type: Some(&ct_value),
            archive_type: Some(content_render::ArchiveTypeSummary {
                key: schema.key.clone(),
                label: display_type_label.to_owned(),
                description: schema.description.clone(),
            }),
            entry: None,
            list_pages: None,
            search: &inactive_search,
            commerce: None,
            main_catalog_runtime: None,
            current_customer: services.as_ref().and_then(|s| s.current_customer.as_ref()),
            cart_token_hash: services.as_ref().and_then(|s| s.cart_token_hash.as_deref()),
            cart_used: services.as_ref().map(|s| s.cart_used.clone()),
        },
        Some(pre_inspected),
        &mut budget,
        cache,
    )
    .await?;
    let mut seo_view = seo::build_archive_seo_view_for_locale(
        &db,
        &type_key,
        &locale,
        display_type_label,
        &canonical_base,
        &query,
    )
    .await?;
    if let Some(ld) = content_render::build_breadcrumb_json_ld(&breadcrumbs, site_ctx.origin) {
        seo_view.json_ld.push(ld);
    }
    let type_class = format!("od-type-{type_key}");
    let mut enqueued = enqueued_for_route(active_v3.as_ref(), EnqueueCondition::Archive);
    apply_design_tokens_override(&mut enqueued, active_v3.as_ref(), &site_opts);
    let canonical_query =
        crate::cache::canonicalize_public_query(raw.as_deref(), QueryScope::ContentArchive);
    let composed = content_render::compose_document_with_seo_with_assets(
        None,
        &body.html,
        None,
        &seo_view,
        &["od-route-archive", &type_class],
        &enqueued,
        active_v3.is_some(),
    )?;
    let composed = apply_public_render_hooks(
        composed,
        services.as_ref(),
        "archive",
        &canonical_base,
        &canonical_query,
        false,
        &locale,
        &body.theme_context,
        &budget,
    )
    .await?;
    let csp_policy =
        crate::routes::public::resolve_services_csp_policy(&db, services.as_ref()).await;
    let mut resp = crate::routes::public::apply_preview_theme_response_headers(
        crate::routes::public::rendered_layout_with_csp_policy(
            content_render::finalize_document_commerce_shell(
                content_render::finalize_document_blocks_js(
                    content_render::finalize_document_richtext(
                        content_render::finalize_document_images(
                            content_render::finalize_document_icons(
                                composed,
                                &budget.render_budget.icon_nonces,
                            )?,
                            &budget.render_budget.image_nonces,
                        )?,
                        &budget.render_budget.richtext_nonces,
                    )?,
                    body.needs_blocks_js || budget.render_budget.needs_blocks_js,
                )?,
                services
                    .as_ref()
                    .and_then(|s| s.commerce_shell_config(&locale))
                    .as_ref(),
            )?,
            body.has_active_contact_form,
            &csp_policy,
        ),
        services.as_ref(),
    );
    let tpl_label = admin_bar::archive_template_label(&tpl_key, display_type_label);
    admin_bar::attach_context(&mut resp, tpl_key, tpl_label, &budget.rendered_parts, None);
    Ok(resp)
}
