use std::collections::BTreeMap;

use axum::{
    http::{HeaderValue, header},
    response::Response,
};
use opendash_core::commerce::CommerceSettingsV1;
use opendash_core::theme::EnqueueCondition;
use serde_json::Value;

use crate::{
    app::AppState,
    content_render::{self, LocaleRenderContext, SiteContext},
    error::ApiResult,
    routes::public_content::PublicRenderServices,
    seo::SeoView,
    storage::{menu::MenuViewModel, overrides, theme as theme_storage},
};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn try_render_builder_shop(
    state: &AppState,
    active: &theme_storage::ActiveTheme,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, Value>,
    theme_opts: &BTreeMap<String, Value>,
    custom_opts: &BTreeMap<String, Value>,
    locale_ctx: &Value,
    locale_render_ctx: &LocaleRenderContext,
    menus: &BTreeMap<String, MenuViewModel>,
    canonical_path: &str,
    raw_query: Option<&str>,
    comm_settings: &CommerceSettingsV1,
    resolved_locale: &str,
    services: &PublicRenderServices,
    budget: &mut overrides::PublicCompositionBudget,
) -> ApiResult<Option<Response>> {
    let cache = crate::page::BlockTemplateCache::global();
    let menu_filter = services.menu_filter_ctx();
    let Some((rendered, theme_context)) = overrides::render_public_commerce_shop_root(
        &state.db,
        active,
        site_ctx,
        site_opts,
        theme_opts,
        custom_opts,
        locale_ctx,
        locale_render_ctx,
        menus,
        canonical_path,
        raw_query,
        comm_settings.currency.decimal_digits,
        budget,
        cache,
        services.cart_token_hash.as_deref(),
        services.cart_used.clone(),
        Some(&menu_filter),
        services.current_customer.is_some(),
    )
    .await?
    else {
        return Ok(None);
    };

    let shop_label = if opendash_core::commerce::is_vi_locale(resolved_locale) {
        "Cửa hàng"
    } else {
        "Shop"
    };
    let page_title = format!("{shop_label} — {}", site_ctx.title);
    let canonical_url = if site_ctx.origin.is_empty() {
        Some(canonical_path.to_owned())
    } else {
        Some(format!(
            "{}{canonical_path}",
            site_ctx.origin.trim_end_matches('/')
        ))
    };
    budget.render_budget.page_title = Some(page_title.clone());
    budget.render_budget.page_canonical_url = canonical_url.clone();

    let mut seo_view = SeoView::for_noindex_page_with_dir(
        &locale_render_ctx.bcp47_tag,
        &locale_render_ctx.direction,
        &page_title,
    );
    seo_view.robots = "index,follow".to_owned();
    seo_view.canonical_url = canonical_url.clone();
    seo_view.og_url = canonical_url;
    let shop_breadcrumbs = super::storefront_labels::build_storefront_breadcrumbs(
        super::storefront_context::StorefrontRoute::Shop,
        resolved_locale,
        &locale_render_ctx.home_url,
        canonical_path,
        "",
    );
    if let Some(bc_ld) =
        content_render::build_breadcrumb_json_ld(&shop_breadcrumbs, site_ctx.origin)
    {
        seo_view.json_ld.push(bc_ld);
    }

    let mut enqueued =
        crate::routes::public_content::enqueued_for_route(Some(active), EnqueueCondition::Archive);
    crate::routes::public_content::apply_design_tokens_override(
        &mut enqueued,
        Some(active),
        site_opts,
    );
    let doc = content_render::compose_document_with_seo_with_assets(
        None,
        &rendered.html,
        None,
        &seo_view,
        &[
            "od-route-archive",
            "od-type-product",
            "od-commerce-storefront",
        ],
        &enqueued,
        true,
    )?;
    if doc.contains("data-od-product-context") {
        services
            .cart_used
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let canonical_query = match crate::cache::canonicalize_commerce_catalog_query(raw_query) {
        Some(q) => q,
        None => {
            services
                .cart_used
                .store(true, std::sync::atomic::Ordering::Relaxed);
            String::new()
        }
    };
    let doc = crate::routes::public_content::apply_public_render_hooks(
        doc,
        Some(services),
        "archive",
        canonical_path,
        &canonical_query,
        false,
        resolved_locale,
        &theme_context,
        budget,
    )
    .await?;
    let doc = content_render::finalize_document_icons(doc, &budget.render_budget.icon_nonces)?;
    let doc = content_render::finalize_document_images(doc, &budget.render_budget.image_nonces)?;
    let doc =
        content_render::finalize_document_richtext(doc, &budget.render_budget.richtext_nonces)?;
    let doc = content_render::finalize_document_blocks_js(
        doc,
        rendered.needs_blocks_js || budget.render_budget.needs_blocks_js,
    )?;
    let doc = content_render::finalize_document_commerce_shell(
        doc,
        services.commerce_shell_config(resolved_locale).as_ref(),
    )?;

    let mut resp = crate::routes::public::rendered_layout_with_effective_csp(
        &state.db,
        doc,
        true,
        &services.csp_policy,
    )
    .await;
    if !services
        .cart_used
        .load(std::sync::atomic::Ordering::Relaxed)
        && services.current_customer.is_none()
        && services.preview_theme.is_none()
    {
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, no-cache"),
        );
        resp.headers_mut().remove(header::VARY);
    } else {
        resp = crate::routes::public::apply_preview_theme_response_headers(resp, Some(services));
    }
    Ok(Some(resp))
}
