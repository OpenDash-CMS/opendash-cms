use std::collections::BTreeMap;

use axum::{
    http::{HeaderValue, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    content_render::{self, PaginationView, PublicThemeContextInput, SearchView, SiteContext},
    error::{ApiError, ApiResult},
    public_context::{CanonicalUrlBuilder, PublicQuery, QueryScope},
    routes::public_content::PublicRenderServices,
    seo::SeoView,
    storage::{commerce as commerce_storage, overrides, settings, theme as theme_storage},
    template_sec::{RenderFormattingConfig, ThemeUrlPolicy},
};

use super::public_storefront::wrap_commerce_fragment_to_response;
use super::storefront_context::sha256_hex;
use super::storefront_labels::{
    format_tax_heading, is_vi_locale, labels_json_for_locale, scale_major_i64_to_minor,
};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn build_taxonomy_commerce_data(
    db: &SqlitePool,
    kind_key: &str,
    term_slug: &str,
    term_name: &str,
    resolved_locale: &str,
    canonical_base: &str,
    query: &PublicQuery,
    scope: QueryScope,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Value> {
    let default_loc = settings::get_default_locale_code(db).await?;
    let prefix = if resolved_locale != default_loc {
        format!("/{resolved_locale}")
    } else {
        String::new()
    };
    let (comm_settings, _) = settings::get_commerce_settings(db).await?;
    let vi = is_vi_locale(resolved_locale);
    let decimals = comm_settings.currency.decimal_digits;
    let catalog_q = commerce_storage::ProductCatalogQuery {
        locale: Some(resolved_locale.to_owned()),
        category: (kind_key == "product_cat").then(|| term_slug.to_owned()),
        tag: (kind_key == "product_tag").then(|| term_slug.to_owned()),
        q: None,
        min_price: query
            .filters
            .min_price
            .map(|v| scale_major_i64_to_minor(v, decimals)),
        max_price: query
            .filters
            .max_price
            .map(|v| scale_major_i64_to_minor(v, decimals)),
        in_stock: query.filters.in_stock,
        sort: query.filters.sort.clone(),
        page: Some(query.page.max(1)),
        limit: Some(12),
        ..commerce_storage::ProductCatalogQuery::default()
    };
    let page = commerce_storage::query_public_products(db, &catalog_q).await?;
    let mut labels_val = labels_json_for_locale(resolved_locale);
    if let Some(obj) = labels_val.as_object_mut() {
        obj.insert(
            "tax".into(),
            Value::String(format_tax_heading(vi, &comm_settings.tax.label)),
        );
    }
    if let Some(svc) = services
        && svc.cart_token_hash.is_some()
    {
        svc.cart_used
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let cart_view = commerce_storage::load_cart_view_by_token_hash(
        db,
        services.and_then(|s| s.cart_token_hash.as_deref()),
        None,
        None,
    )
    .await?;
    let make_page_url = |p: i64| -> String {
        CanonicalUrlBuilder::with_query(
            canonical_base.to_owned(),
            PublicQuery {
                page: p,
                ..query.clone()
            },
            scope,
        )
    };
    Ok(json!({
        "page_title": term_name,
        "taxonomy_url": canonical_base,
        "shop_url": format!("{prefix}/shop"),
        "cart_url": format!("{prefix}/cart"),
        "lookup_url": format!("{prefix}/orders/lookup"),
        "account_url": format!("{prefix}/account"),
        "cart": cart_view,
        "currency": comm_settings.currency,
        "labels": labels_val,
        "products": page.items,
        "total": page.total,
        "page": page.page,
        "total_pages": page.total_pages,
        "prev_url": if page.page > 1 { Value::String(make_page_url(page.page - 1)) } else { Value::Null },
        "next_url": if page.page < page.total_pages { Value::String(make_page_url(page.page + 1)) } else { Value::Null },
        "filters": {
            "min_price": query.filters.min_price.map(|v| v.to_string()).unwrap_or_default(),
            "max_price": query.filters.max_price.map(|v| v.to_string()).unwrap_or_default(),
            "in_stock": if query.filters.in_stock == Some(true) { "1" } else { "0" },
            "sort": query.filters.sort.as_deref().unwrap_or("newest"),
        },
    }))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn render_commerce_taxonomy_shell_response(
    db: &SqlitePool,
    active: Option<&theme_storage::ActiveTheme>,
    resolved_locale: &str,
    canonical_base: &str,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, Value>,
    theme_opts: &BTreeMap<String, Value>,
    custom_opts: &BTreeMap<String, Value>,
    menus: &BTreeMap<String, crate::storage::menu::MenuViewModel>,
    breadcrumbs: &[content_render::BreadcrumbItem],
    pagination: &PaginationView,
    search: &SearchView,
    commerce_data: Value,
    seo_view: &SeoView,
    services: Option<&PublicRenderServices>,
    mut budget: overrides::PublicCompositionBudget,
) -> ApiResult<Response> {
    let theme_assets = active.map_or_else(BTreeMap::new, theme_storage::ActiveTheme::asset_url_map);
    let mut theme_context = content_render::build_public_theme_context(PublicThemeContextInput {
        site: site_ctx,
        site_options: site_opts,
        options: theme_opts,
        custom_options: custom_opts,
        theme_assets: &theme_assets,
        menus,
        route_kind: "taxonomy",
        route_path: Some(canonical_base),
        breadcrumbs,
        pagination,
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
        search,
    })?;
    if let Value::Object(ref mut m) = theme_context {
        m.insert("commerce".into(), commerce_data);
    }
    let tpl_key = "commerce/taxonomy-product.html";
    let theme_override_src = active.and_then(|a| {
        a.loader_templates
            .get("templates/commerce/taxonomy-product.html")
            .or_else(|| a.loader_templates.get(tpl_key))
            .map(String::as_str)
    });
    let tpl_src = theme_override_src
        .or_else(|| crate::builtin_themes::commerce::builtin_commerce_template("taxonomy-product"))
        .ok_or_else(|| ApiError::internal("Thiếu template commerce taxonomy nhúng sẵn."))?;
    let loader_map = active
        .map(|a| &a.loader_templates)
        .cloned()
        .unwrap_or_default();
    let digest = match (theme_override_src, active) {
        (Some(src), Some(a)) => sha256_hex(&format!("{}:{src}", a.revision_digest)),
        _ => sha256_hex(tpl_src),
    };
    let fmt_cfg = RenderFormattingConfig {
        timezone: site_ctx.timezone.to_owned(),
        l10n_locale: Some(resolved_locale.to_owned()),
        l10n_domain: active.map(|a| {
            a.manifest
                .text_domain
                .clone()
                .unwrap_or_else(|| a.manifest.theme_id.clone())
        }),
        l10n_catalogs: budget.shared_l10n.clone(),
        ..Default::default()
    };
    let fragment = crate::template_sec::render_plugin_csec_template_with_cache(
        "commerce",
        tpl_key,
        tpl_src,
        &digest,
        &loader_map,
        &ThemeUrlPolicy::default(),
        &theme_context,
        None,
        &fmt_cfg,
        &mut budget.render_budget,
        None,
    )
    .map_err(|e| ApiError::internal(format!("Lỗi render trang danh mục Commerce: {e}")))?;

    let mut resp = wrap_commerce_fragment_to_response(
        db,
        active,
        resolved_locale,
        canonical_base,
        site_ctx,
        site_opts,
        theme_opts,
        menus,
        breadcrumbs,
        Some(pagination),
        &theme_context,
        &fragment,
        seo_view,
        services,
        budget,
    )
    .await?;
    let has_personalized = services.is_some_and(|s| {
        s.cart_used.load(std::sync::atomic::Ordering::Relaxed)
            || s.current_customer.is_some()
            || s.preview_theme.is_some()
    });
    if has_personalized {
        resp = crate::routes::public::apply_preview_theme_response_headers(resp, services);
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
        resp.headers_mut()
            .insert(header::VARY, HeaderValue::from_static("Cookie"));
    } else {
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, no-cache"),
        );
        resp.headers_mut().remove(header::VARY);
    }
    Ok(resp)
}
