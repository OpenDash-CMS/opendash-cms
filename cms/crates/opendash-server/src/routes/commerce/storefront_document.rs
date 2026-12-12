use super::*;
#[allow(clippy::too_many_arguments)]
pub(crate) async fn wrap_commerce_fragment_to_response(
    db: &SqlitePool,
    active: Option<&theme_storage::ActiveTheme>,
    resolved_locale: &str,
    canonical_base: &str,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, Value>,
    theme_opts: &BTreeMap<String, Value>,
    menus: &BTreeMap<String, crate::storage::menu::MenuViewModel>,
    breadcrumbs: &[content_render::BreadcrumbItem],
    pagination: Option<&PaginationView>,
    theme_context: &Value,
    fragment: &str,
    seo_view: &SeoView,
    services: Option<&PublicRenderServices>,
    mut budget: overrides::PublicCompositionBudget,
) -> ApiResult<Response> {
    let is_full_doc = {
        let lower = fragment.trim_start().to_ascii_lowercase();
        lower.starts_with("<!doctype") || lower.starts_with("<html")
    };
    let wrapped = if is_full_doc {
        fragment.to_owned()
    } else if let Some(act) = active
        && (act.templates.contains_key("page") || act.templates.contains_key("index"))
    {
        let locale_render = crate::storage::seo::build_locale_render_context(
            db,
            Some(resolved_locale),
            crate::storage::seo::ThemeLocaleTarget::None,
        )
        .await?;
        let html_policy = {
            let mut conn = db.acquire().await?;
            settings::load_runtime_policies_in_conn(&mut conn)
                .await
                .ok()
                .and_then(|(_, p)| p)
                .unwrap_or_default()
        };
        let qb: std::sync::Arc<dyn TemplateQueryExecutor> = TemplateQueryBridge::new(
            db.clone(),
            resolved_locale.to_owned(),
            services.is_some_and(|s| s.preview_theme.is_some()),
            Some(act.manifest.theme_id.clone()),
            Some(canonical_base.to_owned()),
            menus,
            theme_opts,
            site_opts,
            html_policy,
        )
        .with_customer(services.and_then(|s| s.current_customer.clone()))
        .with_commerce_cart(
            services.and_then(|s| s.cart_token_hash.clone()),
            services.map(|s| s.cart_used.clone()).unwrap_or_default(),
        );
        crate::routes::commerce::storefront_render::render_commerce_root_template(
            db,
            act,
            site_ctx,
            site_opts,
            &locale_render,
            menus,
            breadcrumbs,
            pagination,
            theme_context,
            resolved_locale,
            fragment,
            canonical_base,
            qb,
            &mut budget,
        )
        .await?
    } else {
        content_render::fallback_document("commerce", fragment, None)?
    };
    let mut enqueued = crate::routes::public_content::enqueued_for_route(
        active,
        opendash_core::theme::EnqueueCondition::Taxonomy,
    );
    crate::routes::public_content::apply_design_tokens_override(&mut enqueued, active, site_opts);
    let doc = content_render::compose_document_with_seo_with_assets(
        None,
        &wrapped,
        None,
        seo_view,
        &["od-commerce-storefront", "od-route-taxonomy"],
        &enqueued,
        active.is_some(),
    )
    .and_then(|h| content_render::finalize_document_icons(h, &budget.render_budget.icon_nonces))
    .and_then(|h| content_render::finalize_document_images(h, &budget.render_budget.image_nonces))
    .and_then(|h| {
        content_render::finalize_document_richtext(h, &budget.render_budget.richtext_nonces)
    })
    .and_then(|h| {
        content_render::finalize_document_blocks_js(h, budget.render_budget.needs_blocks_js)
    })
    .and_then(|h| {
        content_render::finalize_document_commerce_shell(
            h,
            services
                .and_then(|s| s.commerce_shell_config(resolved_locale))
                .as_ref(),
        )
    })?;
    let csp_policy = crate::routes::public::resolve_services_csp_policy(db, services).await;
    Ok(crate::routes::public::rendered_layout_with_csp_policy(
        doc,
        false,
        &csp_policy,
    ))
}
