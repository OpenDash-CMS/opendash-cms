use super::*;

/// A missing or withdrawn Reading Page renders only a non-entry context. The
/// status and robots header remain authoritative even if an Index template
/// supplies the visual shell.
pub(crate) async fn render_not_found_response_for_locale(
    db: &SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    locale: Option<&str>,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Response> {
    opendash_engine::media_policy::ensure(
        &db,
        services.as_ref().is_none_or(|s| s.preview_theme.is_some()),
    )
    .await;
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
    budget.render_budget.image_nonces.policy = opendash_engine::media_policy::images(false);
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
            services,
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
