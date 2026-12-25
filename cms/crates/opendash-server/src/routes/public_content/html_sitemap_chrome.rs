//! Reuses the public head, theme parts, menus, asset and nonce finalizers.
use super::*;
pub(super) async fn sitemap_document(
    db: &SqlitePool,
    root: Option<Extension<ThemeStoreRoot>>,
    locale: &str,
    path: &str,
    canonical_query: &str,
    body: &str,
    seo: &crate::seo::SeoView,
    services: Option<&PublicRenderServices>,
) -> ApiResult<(String, bool)> {
    let menu_filter = services.map(PublicRenderServices::menu_filter_ctx);
    let active = match root {
        Some(Extension(root)) => theme_storage::load_render_theme(db, &root.0).await?,
        None => None,
    };
    let general = settings::get_general_for_locale(db, Some(locale)).await?;
    let public = settings::get_public(db).await?;
    let mut budget = overrides::PublicCompositionBudget::default();
    budget.render_budget.enable_convention_slots = false;
    budget.render_budget.locale = locale.into();
    budget.render_budget.page_title = Some(seo.title.clone());
    budget.render_budget.page_canonical_url = seo.canonical_url.clone();
    let (site_opts, opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        db,
        active.as_ref(),
        Some(locale),
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let custom = crate::storage::options_pages::load_active_custom_options_public(
        db,
        Some(locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let mut menus =
        crate::storage::menu::resolve_active_slot_menus_for_path(db, Some(path), Some(locale))
            .await?;
    if let Some(ref mf) = menu_filter {
        mf.apply(&mut menus, locale, Some(path), false).await;
    }
    let assets = active
        .as_ref()
        .map(theme_storage::ActiveTheme::asset_url_map)
        .unwrap_or_default();
    let site = SiteContext {
        title: &general.site_title,
        tagline: &general.tagline,
        timezone: &general.timezone,
        origin: normalized_origin(public.public_origin.as_deref()),
        current_year: content_render::current_year_in_timezone(&general.timezone),
    };
    let pagination = PaginationView::empty();
    let search = content_render::SearchView::inactive("/search");
    let mut context = content_render::build_public_theme_context(PublicThemeContextInput {
        site: &site,
        site_options: &site_opts,
        options: &opts,
        custom_options: &custom,
        theme_assets: &assets,
        menus: &menus,
        route_kind: "sitemap",
        route_path: Some(path),
        breadcrumbs: &[],
        pagination: &pagination,
        archive_url: None,
        previous_url: None,
        next_url: None,
        entries: &[],
        related_entries: &[],
        recent_posts: &[],
        taxonomy: None,
        taxonomies: None,
        term: None,
        content_type: None,
        entry: None,
        search: &search,
    })?;
    let locale_context =
        seo::build_theme_locale_context(db, Some(locale), seo::ThemeLocaleTarget::None).await?;
    context["locale"] = locale_context.clone();
    budget.set_locale_context(active.as_ref(), locale, locale_context);
    let format = crate::template_sec::RenderFormattingConfig {
        timezone: general.timezone,
        l10n_locale: Some(locale.into()),
        l10n_catalogs: active
            .as_ref()
            .map(|a| a.l10n_catalogs.clone())
            .unwrap_or_default(),
        ..Default::default()
    };
    let (header, footer, has_form) =
        overrides::resolve_and_render_header_footer_with_context_for_locale(
            db,
            active.as_ref(),
            &context,
            &overrides::PrecompiledPublicShell::default(),
            Some(locale),
            &format,
            &mut budget,
            crate::page::BlockTemplateCache::global(),
        )
        .await?;
    let mut enqueued = super::enqueued_for_route(active.as_ref(), EnqueueCondition::All);
    super::apply_design_tokens_override(&mut enqueued, active.as_ref(), &site_opts);
    let mut document = content_render::fallback_document("sitemap", body, None)?;
    if let Some(header) = header {
        document = document.replacen("<main", &format!("{header}<main"), 1);
    }
    if let Some(footer) = footer {
        document = document.replacen(
            crate::document::FULL_FOOTER_MARKER,
            &format!("{footer}{}", crate::document::FULL_FOOTER_MARKER),
            1,
        );
    }
    let html = content_render::compose_document_with_seo_with_assets(
        None,
        &document,
        None,
        seo,
        &["od-route-sitemap"],
        &enqueued,
        active.is_some(),
    )?;
    let html = super::apply_public_render_hooks(
        html,
        services,
        "sitemap",
        path,
        canonical_query,
        false,
        locale,
        &context,
        &budget,
    )
    .await?;
    let html = content_render::finalize_document_richtext(
        content_render::finalize_document_images(
            content_render::finalize_document_icons(html, &budget.render_budget.icon_nonces)?,
            &budget.render_budget.image_nonces,
        )?,
        &budget.render_budget.richtext_nonces,
    )?;
    let commerce_cfg = if settings::is_commerce_enabled(db).await.unwrap_or(false) {
        let def_loc = settings::get_default_locale_code(db)
            .await
            .unwrap_or_else(|_| "vi".to_owned());
        let prefix = if locale == def_loc {
            String::new()
        } else {
            format!("/{locale}")
        };
        let slugs = settings::get_commerce_permalinks(db)
            .await
            .map(|p| p.slugs)
            .unwrap_or_default();
        Some(content_render::CommerceShellConfig {
            locale: locale.to_owned(),
            prefix,
            slugs,
        })
    } else {
        None
    };
    let html =
        content_render::finalize_document_blocks_js(html, budget.render_budget.needs_blocks_js)?;
    Ok((
        content_render::finalize_document_commerce_shell(html, commerce_cfg.as_ref())?,
        has_form,
    ))
}
