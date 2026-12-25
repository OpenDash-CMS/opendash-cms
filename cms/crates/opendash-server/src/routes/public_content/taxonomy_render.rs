use super::*;

/// The public fallback uses the same term-ID renderer as the legacy routes.
/// The canonical path was already selected by storage; no slug-based routing
/// is allowed to override it.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn render_canonical_taxonomy(
    db: &SqlitePool,
    themes_root: Option<ThemeStoreRoot>,
    term_id: i64,
    locale: String,
    canonical_base: String,
    raw_query: Option<&str>,
    expected_kind: Option<TaxonomyKind>,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Response> {
    opendash_engine::media_policy::ensure(
        &db,
        services.as_ref().is_none_or(|s| s.preview_theme.is_some()),
    )
    .await;
    let kind_key = require_term_kind(db, term_id, expected_kind).await?;
    let kind = match kind_key.as_str() {
        "tag" | "product_tag" => TaxonomyKind::Tag,
        _ => TaxonomyKind::Category,
    };
    let query =
        parse_query(raw_query, QueryScope::TaxonomyArchive(kind)).map_err(ApiError::bad_request)?;
    let offset = (query.page - 1) * ARCHIVE_SIZE;
    let (confirmed_kind, term, page, term_detail, term_richtext_nonces) =
        public_content::taxonomy_public_page_and_detail_by_id(
            db,
            term_id,
            query.filters.clone(),
            ARCHIVE_SIZE,
            offset,
        )
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy taxonomy."))?;
    if confirmed_kind != kind_key {
        return Err(ApiError::not_found("Không tìm thấy taxonomy."));
    }
    let active_theme = if let Some(preview) = services.and_then(|s| s.preview_theme.clone()) {
        Some(preview)
    } else {
        match themes_root {
            Some(root) => theme_storage::load_render_theme(db, &root.0).await?,
            None => None,
        }
    };
    let term_schema = crate::storage::taxonomy::load_effective_term_schema(db, &kind_key).await?;
    let candidates = overrides::build_candidates(&PublicTemplateContext::Taxonomy {
        taxonomy: kind_key.clone(),
        term_id,
        slug: term.slug.clone(),
    })?;
    let resolution = overrides::resolve_template_2axis(
        db,
        &candidates,
        active_theme.as_ref().map(|v| &v.templates),
        active_theme.as_ref().map(|v| &v.parts),
        active_theme.as_ref().map(|v| &v.page_layouts),
    )
    .await?;
    let pre_inspected = template_data::inspect_surface_for_resolution(
        db,
        &resolution,
        active_theme.as_ref(),
        None,
        term_schema.as_ref(),
    )
    .await?;
    let canonical_path = CanonicalUrlBuilder::with_query(
        canonical_base.clone(),
        query.clone(),
        QueryScope::TaxonomyArchive(kind),
    );
    let _context = if matches!(kind_key.as_str(), "category" | "tag") {
        PublicRequestContext::TaxonomyArchive {
            term_id: term.id,
            kind,
            slug: term.slug.clone(),
            query: query.clone(),
            canonical_path,
        }
    } else {
        PublicRequestContext::GenericTaxonomyArchive {
            term_id: term.id,
            kind_key: kind_key.clone(),
            slug: term.slug.clone(),
            query: query.clone(),
            canonical_path,
        }
    };
    let mut tax_richtext_nonces = crate::template_sec::RichTextNonceTable::default();
    let entries = {
        let mut conn = db.acquire().await?;
        public_content::hydrate_entry_views_projected_in_conn(
            &mut conn,
            page.entries,
            Some(&locale),
            false,
            FieldRole::Editor,
            Some(&mut tax_richtext_nonces),
            &pre_inspected.inspection.loop_projection,
        )
        .await?
    };
    let previous = (query.page > 1)
        .then(|| {
            Some(CanonicalUrlBuilder::with_query(
                canonical_base.clone(),
                PublicQuery {
                    page: query.page - 1,
                    ..query.clone()
                },
                QueryScope::TaxonomyArchive(kind),
            ))
        })
        .flatten();
    let next = (query.page < MAX_ARCHIVE_PAGE && offset + ARCHIVE_SIZE < page.total)
        .then(|| {
            Some(CanonicalUrlBuilder::with_query(
                canonical_base.clone(),
                PublicQuery {
                    page: query.page + 1,
                    ..query.clone()
                },
                QueryScope::TaxonomyArchive(kind),
            ))
        })
        .flatten();
    let pagination = PaginationView::compute(
        query.page,
        ARCHIVE_SIZE,
        page.total,
        previous.clone(),
        next.clone(),
        |p| {
            Some(CanonicalUrlBuilder::with_query(
                canonical_base.clone(),
                PublicQuery {
                    page: p,
                    ..query.clone()
                },
                QueryScope::TaxonomyArchive(kind),
            ))
        },
    );
    let ancestors = {
        let mut conn = db.acquire().await?;
        public_content::load_term_ancestor_chain_in_conn(&mut conn, term_id, &kind_key).await?
    };
    let breadcrumbs = content_render::taxonomy_breadcrumbs(
        content_render::core_l10n(&locale).home_label.as_ref(),
        Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
        ancestors,
        &term.name,
        Some(canonical_base.clone()),
    );
    let site = settings::get_general_for_locale(db, Some(&locale)).await?;
    let pub_settings = settings::get_public(db).await?;
    let mut richtext_nonces = crate::template_sec::RichTextNonceTable::default();
    let (site_opts, theme_opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        db,
        active_theme.as_ref(),
        Some(&locale),
        Some(&mut richtext_nonces),
    )
    .await?;
    // Until S03 role composition, use the core archive template for mixed CPTs.
    // Site-owned content is resolved by its own actual schema above.
    let schema = ContentTypeDefinition {
        key: kind_key.clone(),
        label: term.name.clone(),
        singular_label: None,
        description: None,
        settings: Default::default(),
    };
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
    let tax_value = serde_json::json!({ "key": schema.key, "id": term_id, "slug": term.slug, "name": schema.label });
    let fallback_html = content_render::render_archive_with_site_and_config_for_locale(
        &schema,
        &entries,
        previous.as_deref(),
        next.as_deref(),
        &pagination,
        &breadcrumbs,
        Some(&tax_value),
        None,
        &site_ctx,
        &fmt_cfg,
        &locale,
    )?;
    let mut budget = overrides::PublicCompositionBudget::default();
    budget.render_budget.image_nonces.policy = opendash_engine::media_policy::images(false);
    budget.render_budget.richtext_nonces.extend(richtext_nonces);
    budget
        .render_budget
        .richtext_nonces
        .extend(tax_richtext_nonces);
    budget
        .render_budget
        .richtext_nonces
        .extend(term_richtext_nonces);
    let custom_opts = crate::storage::options_pages::load_active_custom_options_public(
        db,
        Some(&locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let locale_ctx = seo::build_theme_locale_context(
        db,
        Some(&locale),
        seo::ThemeLocaleTarget::Term { term_id },
    )
    .await?;
    let inactive_search = content_render::SearchView::inactive_for_locale_ctx(&locale_ctx);
    budget.set_locale_context(active_theme.as_ref(), &locale, locale_ctx);
    budget.render_budget.locale = locale.clone();
    budget.render_budget.page_canonical_url = Some(public_content::format_public_canonical_url(
        pub_settings.public_origin.as_deref(),
        &canonical_base,
    ));
    budget.render_budget.page_title = Some(schema.label.clone());
    let taxonomy_label = term_schema
        .as_ref()
        .map(|ts| ts.taxonomy.label.clone())
        .unwrap_or_else(|| schema.key.clone());
    let term_summary = content_render::TermRenderSummary::from_detail(&term_detail, taxonomy_label);
    let ct_value = serde_json::json!({ "key": schema.key, "label": schema.label });
    let cache = crate::page::BlockTemplateCache::global();
    let shop_commerce_data = if matches!(kind_key.as_str(), "product_cat" | "product_tag")
        && settings::is_commerce_enabled(db).await?
    {
        Some(
            crate::routes::commerce::storefront_taxonomy::build_taxonomy_commerce_data(
                db,
                &kind_key,
                &term.slug,
                &term.name,
                &locale,
                &canonical_base,
                raw_query,
                services,
            )
            .await?,
        )
    } else {
        None
    };
    let explicit_product_tax_target = resolution
        .effective_source()
        .target_key
        .as_deref()
        .is_some_and(|k| {
            k.starts_with("taxonomy:key:product_cat") || k.starts_with("taxonomy:key:product_tag")
        });
    if let Some(comm_data) = shop_commerce_data
        .as_ref()
        .filter(|_| !explicit_product_tax_target)
    {
        let mut menus = crate::storage::menu::resolve_active_slot_menus_for_path(
            db,
            Some(&canonical_base),
            Some(&locale),
        )
        .await?;
        if let Some(svc) = services {
            svc.hooks
                .filter_public_menu_map(
                    &mut menus,
                    &locale,
                    Some(&canonical_base),
                    svc.current_customer.is_some(),
                    &svc.origin_host,
                    &svc.render_cache,
                    svc.preview_theme.is_some(),
                )
                .await;
        }
        let mut seo_view = seo::build_term_seo_view_for_locale(
            db,
            term_id,
            &locale,
            &schema.label,
            &canonical_base,
            &query,
        )
        .await?;
        if let Some(ld) = content_render::build_breadcrumb_json_ld(&breadcrumbs, site_ctx.origin) {
            seo_view.json_ld.push(ld);
        }
        return crate::routes::commerce::storefront_taxonomy::render_commerce_taxonomy_shell_response(
            db,
            active_theme.as_ref(),
            &locale,
            &canonical_base,
            raw_query,
            &site_ctx,
            &site_opts,
            &theme_opts,
            &custom_opts,
            &menus,
            &breadcrumbs,
            &pagination,
            &inactive_search,
            comm_data.clone(),
            &seo_view,
            services,
            budget,
        )
        .await;
    }

    let main_catalog_runtime =
        if explicit_product_tax_target && let Some(comm_data) = shop_commerce_data.as_ref() {
            let digits = comm_data
                .pointer("/currency/decimal_digits")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u8;
            Some(
                crate::storage::commerce::MainCatalogRuntimeContext::parse(raw_query, digits)?
                    .with_locked_taxonomy(&kind_key, &term.slug, &canonical_base),
            )
        } else {
            None
        };

    let body = render_resolved_public_template_html_with_surface(
        db,
        resolution,
        active_theme.as_ref(),
        &site_ctx,
        &site_opts,
        &theme_opts,
        Some(&locale),
        &fallback_html,
        None,
        PublicRouteContext {
            services,
            route_kind: "taxonomy",
            route_path: Some(&canonical_base),
            resolved_locale: &locale,
            locale_target: seo::ThemeLocaleTarget::Term { term_id },
            entry_id: None,
            entry_type_key: None,
            entry_schema: None,
            entry_body_html: None,
            entry_has_builder_body: false,
            custom_options: &custom_opts,
            breadcrumbs: &breadcrumbs,
            pagination: &pagination,
            archive_url: None,
            previous_url: previous.as_deref(),
            next_url: next.as_deref(),
            entries: &entries,
            taxonomy: Some(&tax_value),
            term: Some(&term_detail),
            term_schema: term_schema.as_ref(),
            term_summary: Some(term_summary),
            active_filter_term_id: Some(term_id),
            content_type: Some(&ct_value),
            archive_type: None,
            entry: None,
            list_pages: None,
            search: &inactive_search,
            commerce: shop_commerce_data.as_ref(),
            main_catalog_runtime: main_catalog_runtime.as_ref(),
            current_customer: services.and_then(|s| s.current_customer.as_ref()),
            cart_token_hash: services.and_then(|s| s.cart_token_hash.as_deref()),
            cart_used: services.map(|s| s.cart_used.clone()),
        },
        Some(pre_inspected),
        &mut budget,
        cache,
    )
    .await?;
    let (header, footer, shell_has_form): (Option<String>, Option<String>, bool) =
        (None, None, false);
    let mut seo_view = seo::build_term_seo_view_for_locale(
        db,
        term_id,
        &locale,
        &schema.label,
        &canonical_base,
        &query,
    )
    .await?;
    if let Some(ld) = content_render::build_breadcrumb_json_ld(&breadcrumbs, site_ctx.origin) {
        seo_view.json_ld.push(ld);
    }
    let tax_class = format!("od-tax-{}", schema.key);
    let mut enqueued = enqueued_for_route(active_theme.as_ref(), EnqueueCondition::Taxonomy);
    crate::routes::public_content::apply_design_tokens_override(
        &mut enqueued,
        active_theme.as_ref(),
        &site_opts,
    );
    let canonical_query =
        crate::cache::canonicalize_public_query(raw_query, QueryScope::TaxonomyArchive(kind));
    let mut body_classes = vec!["od-route-taxonomy", tax_class.as_str()];
    if shop_commerce_data.is_some() {
        body_classes.push("od-commerce-storefront");
    }
    let composed = content_render::compose_document_with_seo_with_assets(
        header.as_deref(),
        &body.html,
        footer.as_deref(),
        &seo_view,
        &body_classes,
        &enqueued,
        active_theme.is_some(),
    )?;
    let composed = apply_public_render_hooks(
        composed,
        services,
        "taxonomy",
        &canonical_base,
        &canonical_query,
        false,
        &locale,
        &body.theme_context,
        &budget,
    )
    .await?;
    let csp_policy = crate::routes::public::resolve_services_csp_policy(db, services).await;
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
                    .and_then(|s| s.commerce_shell_config(&locale))
                    .as_ref(),
            )?,
            body.has_active_contact_form || shell_has_form,
            &csp_policy,
        ),
        services,
    );
    let tpl_key = "taxonomy".to_owned();
    resp.extensions_mut().insert(
        crate::routes::public_content::admin_bar::PublicAdminBarContext {
            template_key: tpl_key.clone(),
            template_label: tpl_key,
            used_parts: crate::routes::public_content::admin_bar::build_parts_list(
                &budget.rendered_parts,
            ),
            entry_edit: None,
        },
    );
    if shop_commerce_data.is_some() {
        let has_personalized = services.is_some_and(|s| {
            s.cart_used.load(std::sync::atomic::Ordering::Relaxed)
                || s.current_customer.is_some()
                || s.preview_theme.is_some()
        });
        if has_personalized {
            resp.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static("private, no-store"),
            );
            resp.headers_mut().insert(
                axum::http::header::VARY,
                axum::http::HeaderValue::from_static("Cookie"),
            );
        } else {
            resp.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static("public, no-cache"),
            );
            resp.headers_mut().remove(axum::http::header::VARY);
        }
    }
    Ok(resp)
}
