use std::collections::BTreeMap;

use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    content_render::{self, PaginationView, SiteContext},
    error::ApiResult,
    storage::{overrides, theme as theme_storage},
    template_sec::TemplateQueryExecutor,
};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn render_commerce_root_template(
    db: &SqlitePool,
    act: &theme_storage::ActiveTheme,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, Value>,
    locale_render: &content_render::LocaleRenderContext,
    menus: &BTreeMap<String, crate::storage::menu::MenuViewModel>,
    breadcrumbs: &[content_render::BreadcrumbItem],
    pagination: Option<&PaginationView>,
    theme_context: &Value,
    resolved_locale: &str,
    fragment: &str,
    canonical_path: &str,
    qb: std::sync::Arc<dyn TemplateQueryExecutor>,
    services: Option<&crate::routes::public_content::PublicRenderServices>,
    budget: &mut overrides::PublicCompositionBudget,
) -> ApiResult<String> {
    let (root_key, page_src) = match act.templates.get("page") {
        Some(src) => ("page", src),
        None => ("index", &act.templates["index"]),
    };
    let mut menus_by_key = overrides::resolve_theme_root_menus_by_key_for_path(
        db,
        root_key,
        page_src,
        Some(act),
        Some(canonical_path),
        Some(resolved_locale),
        menus.len(),
    )
    .await?;
    if let Some(svc) = services {
        svc.hooks
            .filter_public_menu_map(
                &mut menus_by_key,
                resolved_locale,
                Some(canonical_path),
                svc.current_customer.is_some(),
                &svc.origin_host,
                &svc.render_cache,
                svc.preview_theme.is_some(),
            )
            .await;
    }
    let site_logo = site_opts
        .get("site_logo")
        .and_then(content_render::HydratedMedia::from_value);
    let td = content_render::TemplateRenderData {
        site: site_ctx,
        site_logo: site_logo.as_ref(),
        locale: locale_render,
        menus_by_slot: menus,
        menus_by_key: &menus_by_key,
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
        archive_taxonomy_filters: &[],
        active_term_id: None,
        content_type: None,
        term: None,
        is_preview: false,
        query_bridge: Some(qb),
    };
    Ok(overrides::render_theme_root_with_template_data_for_locale(
        db,
        root_key,
        page_src,
        Some(act),
        theme_context,
        None,
        Some(resolved_locale),
        Some(fragment),
        &BTreeMap::new(),
        canonical_path,
        None,
        Some(&td),
        budget,
        crate::page::BlockTemplateCache::global(),
    )
    .await?
    .html)
}
