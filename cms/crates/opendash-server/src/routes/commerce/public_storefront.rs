use std::collections::BTreeMap;

use axum::{
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    content_render::{self, PaginationView, PublicThemeContextInput, SearchView, SiteContext},
    error::{ApiError, ApiResult},
    routes::public_content::PublicRenderServices,
    seo::SeoView,
    storage::{overrides, settings, template_queries::TemplateQueryBridge, theme as theme_storage},
    template_sec::{RenderFormattingConfig, TemplateQueryExecutor, ThemeUrlPolicy},
};

use super::storefront_context::{
    StorefrontRoute, StorefrontUrlSet, build_commerce_route_data, resolve_storefront_route,
    sha256_hex,
};

pub async fn is_active_commerce_storefront_path(
    db: &SqlitePool,
    uri_path: &str,
) -> ApiResult<bool> {
    let trimmed = if uri_path.len() > 1 {
        uri_path.trim_end_matches('/')
    } else {
        uri_path
    };
    if resolve_storefront_route(db, trimmed).await?.is_none() {
        return Ok(false);
    }
    settings::is_commerce_enabled(db).await
}

fn permanent_commerce_redirect(target: String, raw_query: Option<&str>) -> Response {
    let location = match raw_query.filter(|q| !q.is_empty()) {
        Some(q) if !target.contains('?') => format!("{target}?{q}"),
        _ => target,
    };
    let mut resp = StatusCode::MOVED_PERMANENTLY.into_response();
    if let Ok(val) = HeaderValue::from_str(&location) {
        resp.headers_mut().insert(header::LOCATION, val);
    }
    resp
}

#[allow(clippy::too_many_arguments)]
pub async fn try_render_commerce_fallback(
    state: &AppState,
    themes_root: Option<&std::path::Path>,
    headers: &HeaderMap,
    method: &Method,
    _uri: &Uri,
    lookup_path: &str,
    had_trailing_slash: bool,
    raw_query: Option<&str>,
    services: &PublicRenderServices,
) -> ApiResult<Option<Response>> {
    if !matches!(*method, Method::GET | Method::HEAD) {
        return Ok(None);
    }
    let Some((route, loc_opt, canonical_path)) =
        resolve_storefront_route(&state.db, lookup_path).await?
    else {
        return Ok(None);
    };
    if !settings::is_commerce_enabled(&state.db).await? {
        return Ok(None);
    }
    if had_trailing_slash {
        return Ok(Some(permanent_commerce_redirect(canonical_path, raw_query)));
    }

    let db = &state.db;
    let has_loc = loc_opt.is_some();
    let resolved_locale = match loc_opt {
        Some(l) => l,
        None => settings::get_default_locale_code(db).await?,
    };
    let prefix = if has_loc {
        format!("/{resolved_locale}")
    } else {
        String::new()
    };
    let shop_url = format!("{prefix}/shop");
    let cart_url = format!("{prefix}/cart");
    let checkout_url = format!("{prefix}/checkout");
    let lookup_url = format!("{prefix}/orders/lookup");
    let account_url = format!("{prefix}/account");
    let account_orders_url = format!("{prefix}/account/orders");

    let (comm_settings, _) = settings::get_commerce_settings(db).await?;
    let active = if let Some(ref preview) = services.preview_theme {
        Some(preview.clone())
    } else if let Some(root) = themes_root {
        theme_storage::load_render_theme(db, root).await?
    } else {
        None
    };

    let site = settings::get_general_for_locale(db, Some(&resolved_locale)).await?;
    let pub_settings = settings::get_public(db).await?;
    let mut budget = overrides::PublicCompositionBudget::default();
    let (site_opts, opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        db,
        active.as_ref(),
        Some(&resolved_locale),
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await
    .unwrap_or_default();
    let custom_opts = crate::storage::options_pages::load_active_custom_options_public(
        db,
        Some(&resolved_locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await
    .unwrap_or_default();
    let locale_ctx = crate::storage::seo::build_theme_locale_context(
        db,
        Some(&resolved_locale),
        crate::storage::seo::ThemeLocaleTarget::None,
    )
    .await?;
    let locale_render_ctx = crate::storage::seo::build_locale_render_context(
        db,
        Some(&resolved_locale),
        crate::storage::seo::ThemeLocaleTarget::None,
    )
    .await?;
    budget.set_locale_context(active.as_ref(), &resolved_locale, locale_ctx.clone());
    let page_title = format!(
        "{} — {}",
        super::storefront_labels::route_title(route, &resolved_locale),
        site.site_title
    );
    budget.render_budget.locale = resolved_locale.clone();
    budget.render_budget.page_title = Some(page_title.clone());

    let urls = StorefrontUrlSet {
        shop_url: &shop_url,
        cart_url: &cart_url,
        checkout_url: &checkout_url,
        lookup_url: &lookup_url,
        account_url: &account_url,
        account_orders_url: &account_orders_url,
    };
    let (commerce_data, vietqr_replacement) = build_commerce_route_data(
        state,
        route,
        &resolved_locale,
        headers,
        raw_query,
        services,
        &comm_settings,
        &urls,
    )
    .await?;

    let menus = crate::storage::menu::resolve_active_slot_menus_for_path(
        db,
        Some(&canonical_path),
        Some(&resolved_locale),
    )
    .await
    .unwrap_or_default();
    let theme_assets = active
        .as_ref()
        .map_or_else(BTreeMap::new, theme_storage::ActiveTheme::asset_url_map);
    let site_origin = pub_settings
        .public_origin
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    let site_ctx = SiteContext {
        title: &site.site_title,
        tagline: &site.tagline,
        timezone: &site.timezone,
        origin: site_origin,
        current_year: content_render::current_year_in_timezone(&site.timezone),
    };
    let pagination = PaginationView::empty();
    let search = SearchView::inactive_for_locale_ctx(&locale_ctx);
    let mut theme_context = content_render::build_public_theme_context(PublicThemeContextInput {
        site: &site_ctx,
        site_options: &site_opts,
        options: &opts,
        custom_options: &custom_opts,
        theme_assets: &theme_assets,
        menus: &menus,
        route_kind: "extension",
        route_path: Some(&canonical_path),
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
    content_render::sync_preview_locale_and_search(&mut theme_context, &locale_ctx);
    if let Value::Object(ref mut m) = theme_context {
        m.insert("commerce".into(), commerce_data);
    }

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
        resolved_locale.clone(),
        services.preview_theme.is_some(),
        active.as_ref().map(|a| a.manifest.theme_id.clone()),
        Some(canonical_path.clone()),
        &menus,
        &opts,
        &site_opts,
        html_policy,
    )
    .with_customer(services.current_customer.clone())
    .with_commerce_cart(services.cart_token_hash.clone(), services.cart_used.clone());

    let fmt_cfg = RenderFormattingConfig {
        timezone: site.timezone.clone(),
        l10n_locale: Some(resolved_locale.clone()),
        l10n_domain: active.as_ref().map(|a| {
            a.manifest
                .text_domain
                .clone()
                .unwrap_or_else(|| a.manifest.theme_id.clone())
        }),
        l10n_catalogs: budget.shared_l10n.clone(),
        ..Default::default()
    };

    let slug = route.slug();
    let tpl_key = format!("commerce/{slug}.html");
    let theme_override_src = active.as_ref().and_then(|a| {
        a.loader_templates
            .get(&format!("templates/commerce/{slug}.html"))
            .or_else(|| a.loader_templates.get(&tpl_key))
            .map(String::as_str)
    });
    let tpl_src = theme_override_src
        .or_else(|| crate::builtin_themes::commerce::builtin_commerce_template(slug))
        .ok_or_else(|| ApiError::internal("Thiếu template commerce nhúng sẵn."))?;
    let loader_map = active
        .as_ref()
        .map(|a| &a.loader_templates)
        .cloned()
        .unwrap_or_default();
    let digest = match (theme_override_src, active.as_ref()) {
        (Some(src), Some(a)) => sha256_hex(&format!("{}:{src}", a.revision_digest)),
        _ => sha256_hex(tpl_src),
    };

    let mut fragment = crate::template_sec::render_plugin_csec_template_with_cache(
        "commerce",
        &tpl_key,
        tpl_src,
        &digest,
        &loader_map,
        &ThemeUrlPolicy::default(),
        &theme_context,
        None,
        &fmt_cfg,
        &mut budget.render_budget,
        Some(&qb),
    )
    .map_err(|e| ApiError::internal(format!("Lỗi render trang Commerce '{slug}': {e}")))?;

    if let Some((tok, svg)) = vietqr_replacement {
        fragment = fragment.replace(&tok, &svg);
    }

    let is_full_doc = fragment
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("<!doctype")
        || fragment
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("<html");
    let wrapped = if is_full_doc {
        fragment
    } else if let Some(act) = active.as_ref()
        && let Some(page_src) = act
            .templates
            .get("page")
            .or_else(|| act.templates.get("index"))
    {
        let root_key = if act.templates.contains_key("page") {
            "page"
        } else {
            "index"
        };
        let empty_menus = BTreeMap::new();
        let site_logo = site_opts
            .get("site_logo")
            .and_then(content_render::HydratedMedia::from_value);
        let td = content_render::TemplateRenderData {
            site: &site_ctx,
            site_logo: site_logo.as_ref(),
            locale: &locale_render_ctx,
            menus_by_slot: &menus,
            menus_by_key: &empty_menus,
            breadcrumbs: &[],
            pagination: None,
            entry: None,
            entry_schema: None,
            entry_body_html: Some(&fragment),
            entry_has_builder_body: true,
            adjacent_entries_global: None,
            adjacent_entries_same_taxonomy: None,
            related_entries: &[],
            archive_entries: &[],
            content_type: None,
            term: None,
            is_preview: false,
            query_bridge: Some(qb),
        };
        overrides::render_theme_root_with_template_data_for_locale(
            db,
            root_key,
            page_src,
            Some(act),
            &theme_context,
            None,
            Some(&resolved_locale),
            Some(&fragment),
            &BTreeMap::new(),
            &canonical_path,
            None,
            Some(&td),
            &mut budget,
            crate::page::BlockTemplateCache::global(),
        )
        .await?
        .html
    } else {
        content_render::fallback_document("commerce", &fragment, None)?
    };

    let mut seo_view = SeoView::for_noindex_page_with_dir(
        &locale_render_ctx.bcp47_tag,
        &locale_render_ctx.direction,
        &page_title,
    );
    if matches!(route, StorefrontRoute::Shop) {
        seo_view.robots = "index,follow".to_owned();
    }
    let enqueued = active
        .as_ref()
        .map_or_else(opendash_core::theme::ResolvedEnqueuedAssets::default, |a| {
            a.enqueued_assets(opendash_core::theme::EnqueueCondition::All)
        });
    let doc = content_render::compose_document_with_seo_with_assets(
        None,
        &wrapped,
        None,
        &seo_view,
        &["od-commerce-storefront"],
        &enqueued,
        true,
    )
    .and_then(|h| content_render::finalize_document_icons(h, &budget.render_budget.icon_nonces))
    .and_then(|h| content_render::finalize_document_images(h, &budget.render_budget.image_nonces))
    .and_then(|h| {
        content_render::finalize_document_richtext(h, &budget.render_budget.richtext_nonces)
    })
    .and_then(|h| {
        content_render::finalize_document_blocks_js(h, budget.render_budget.needs_blocks_js)
    })?;

    let mut resp = crate::routes::public::rendered_layout_with_effective_csp(
        db,
        doc,
        true,
        &services.csp_policy,
    )
    .await;
    match route {
        StorefrontRoute::Cart | StorefrontRoute::Checkout => {
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            );
            resp.headers_mut()
                .insert(header::VARY, HeaderValue::from_static("Cookie"));
        }
        StorefrontRoute::OrderReceived | StorefrontRoute::OrderLookup => {
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp.headers_mut().insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            resp.headers_mut().insert(
                header::HeaderName::from_static("x-robots-tag"),
                HeaderValue::from_static("noindex, nofollow"),
            );
        }
        StorefrontRoute::Account
        | StorefrontRoute::AccountOrders
        | StorefrontRoute::DownloadClaim => {
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            );
            resp.headers_mut()
                .insert(header::VARY, HeaderValue::from_static("Cookie"));
            resp.headers_mut().insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            resp.headers_mut().insert(
                header::HeaderName::from_static("x-robots-tag"),
                HeaderValue::from_static("noindex, nofollow"),
            );
        }
        StorefrontRoute::Shop => {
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
                resp = crate::routes::public::apply_preview_theme_response_headers(
                    resp,
                    Some(services),
                );
            }
        }
    }
    Ok(Some(resp))
}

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
        && let Some(page_src) = act
            .templates
            .get("page")
            .or_else(|| act.templates.get("index"))
    {
        let root_key = if act.templates.contains_key("page") {
            "page"
        } else {
            "index"
        };
        let empty_menus = BTreeMap::new();
        let site_logo = site_opts
            .get("site_logo")
            .and_then(content_render::HydratedMedia::from_value);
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
        let td = content_render::TemplateRenderData {
            site: site_ctx,
            site_logo: site_logo.as_ref(),
            locale: &locale_render,
            menus_by_slot: menus,
            menus_by_key: &empty_menus,
            breadcrumbs,
            pagination,
            entry: None,
            entry_schema: None,
            entry_body_html: Some(fragment),
            entry_has_builder_body: true,
            adjacent_entries_global: None,
            adjacent_entries_same_taxonomy: None,
            related_entries: &[],
            archive_entries: &[],
            content_type: None,
            term: None,
            is_preview: false,
            query_bridge: Some(qb),
        };
        overrides::render_theme_root_with_template_data_for_locale(
            db,
            root_key,
            page_src,
            Some(act),
            theme_context,
            None,
            Some(resolved_locale),
            Some(fragment),
            &BTreeMap::new(),
            canonical_base,
            None,
            Some(&td),
            &mut budget,
            crate::page::BlockTemplateCache::global(),
        )
        .await?
        .html
    } else {
        content_render::fallback_document("commerce", fragment, None)?
    };
    let enqueued = active.map_or_else(opendash_core::theme::ResolvedEnqueuedAssets::default, |a| {
        a.enqueued_assets(opendash_core::theme::EnqueueCondition::Taxonomy)
    });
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
    })?;
    let csp_policy = crate::routes::public::resolve_services_csp_policy(db, services).await;
    Ok(crate::routes::public::rendered_layout_with_csp_policy(
        doc,
        false,
        &csp_policy,
    ))
}
