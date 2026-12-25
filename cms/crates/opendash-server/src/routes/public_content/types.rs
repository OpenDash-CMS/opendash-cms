//! Public CPT archive/single routes and referenced-only media delivery.
//! Legacy CPT Save stays live; core post/page draft data is never served here.

use super::*;

pub(super) use std::{collections::BTreeMap, sync::Arc};

pub(super) use axum::{
    Extension,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};

pub(super) use opendash_core::content::{ContentTypeDefinition, FieldRole};

pub(super) use opendash_core::theme::{EnqueueCondition, ResolvedEnqueuedAssets};

pub(super) use sqlx::SqlitePool;

pub(super) use crate::{
    content_render::{self, PaginationView, PublicThemeContextInput, SiteContext},
    error::{ApiError, ApiResult},
    media::MediaStore,
    public_context::{
        ARCHIVE_SIZE, CanonicalUrlBuilder, MAX_ARCHIVE_PAGE, PublicQuery, PublicRequestContext,
        QueryScope, TaxonomyKind, parse_query,
    },
    routes::themes::ThemeStoreRoot,
    storage::{
        content as content_storage,
        entries::EntryFilters,
        media,
        overrides::{self, PublicTemplateContext, TemplateResolution},
        permalinks, public_content,
        seo::{self, ReadingPageState},
        settings, theme as theme_storage,
    },
};

#[derive(Clone)]
pub(crate) struct PublicRenderServices {
    pub visit: Option<super::page_cache::Visit>,
    pub commerce_read_failed: bool,
    pub hooks: Arc<crate::hooks::HookDispatcher>,
    pub render_cache: Arc<crate::cache::ExtensionRenderCache>,
    pub origin_host: String,
    pub csp_policy: crate::routes::public::PublicCspPolicy,
    pub preview_theme: Option<crate::storage::theme::ActiveTheme>,
    pub current_customer: Option<crate::storage::customers::CustomerView>,
    pub cart_token_hash: Option<String>,
    pub cart_used: Arc<std::sync::atomic::AtomicBool>,
    pub commerce_enabled: bool,
    pub default_locale: String,
    pub storefront_slugs: opendash_core::commerce::StorefrontSlugsV1,
}

impl PublicRenderServices {
    pub(crate) fn commerce_shell_config(
        &self,
        resolved_locale: &str,
    ) -> Option<crate::content_render::CommerceShellConfig> {
        if !self.commerce_enabled {
            return None;
        }
        let prefix = if resolved_locale == self.default_locale {
            String::new()
        } else {
            format!("/{resolved_locale}")
        };
        Some(crate::content_render::CommerceShellConfig {
            locale: resolved_locale.to_owned(),
            prefix,
            slugs: self.storefront_slugs.clone(),
        })
    }

    pub(crate) fn menu_filter_ctx(
        &self,
    ) -> crate::storage::template_queries::bridge::PublicMenuFilterCtx {
        crate::storage::template_queries::bridge::PublicMenuFilterCtx {
            hooks: Arc::clone(&self.hooks),
            render_cache: Arc::clone(&self.render_cache),
            origin_host: self.origin_host.clone(),
            bypass_cache: self.preview_theme.is_some(),
        }
    }
}

pub(super) struct PublicRouteContext<'a> {
    pub(super) services: Option<&'a PublicRenderServices>,
    pub(super) route_kind: &'a str,
    pub(super) route_path: Option<&'a str>,
    pub(super) resolved_locale: &'a str,
    pub(super) locale_target: seo::ThemeLocaleTarget<'a>,
    pub(super) entry_id: Option<i64>,
    pub(super) entry_type_key: Option<&'a str>,
    pub(super) entry_schema: Option<&'a opendash_core::content::EffectiveContentSchema>,
    pub(super) entry_body_html: Option<&'a str>,
    pub(super) entry_has_builder_body: bool,
    pub(super) custom_options: &'a BTreeMap<String, serde_json::Value>,
    pub(super) breadcrumbs: &'a [content_render::BreadcrumbItem],
    pub(super) pagination: &'a content_render::PaginationView,
    pub(super) archive_url: Option<&'a str>,
    pub(super) previous_url: Option<&'a str>,
    pub(super) next_url: Option<&'a str>,
    pub(super) entries: &'a [content_render::EntryView],
    pub(super) taxonomy: Option<&'a serde_json::Value>,
    pub(super) term: Option<&'a content_render::PublicTermDetailView>,
    pub(super) term_schema: Option<&'a opendash_core::content::EffectiveTermSchema>,
    pub(super) term_summary: Option<content_render::TermRenderSummary>,
    pub(super) active_filter_term_id: Option<i64>,
    pub(super) content_type: Option<&'a serde_json::Value>,
    pub(super) archive_type: Option<content_render::ArchiveTypeSummary>,
    pub(super) entry: Option<&'a content_render::EntryView>,
    pub(super) list_pages: Option<&'a BTreeMap<String, i64>>,
    pub(super) search: &'a content_render::SearchView,
    pub(super) commerce: Option<&'a serde_json::Value>,
    pub(super) main_catalog_runtime:
        Option<&'a crate::storage::commerce::MainCatalogRuntimeContext>,
    pub(super) current_customer: Option<&'a crate::storage::customers::CustomerView>,
    pub(super) cart_token_hash: Option<&'a str>,
    pub(super) cart_used: Option<Arc<std::sync::atomic::AtomicBool>>,
}

pub struct ResolvedPublicHtml {
    pub html: String,
    pub has_active_contact_form: bool,
    pub needs_blocks_js: bool,
    pub used_entry_content: bool,
    /// Page Layouts own their canvas; wrapping them in the site's default
    /// header/footer would violate the layout choice.
    pub canvas_layout: bool,
    pub theme_context: serde_json::Value,
    pub precompiled_shell: overrides::PrecompiledPublicShell,
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn render_resolved_public_template_html(
    db: &SqlitePool,
    resolution: TemplateResolution,
    active: Option<&theme_storage::ActiveTheme>,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, serde_json::Value>,
    theme_opts: &BTreeMap<String, serde_json::Value>,
    locale: Option<&str>,
    fallback_html: &str,
    route_entry: Option<(&str, &str)>,
    route_ctx: PublicRouteContext<'_>,
    budget: &mut overrides::PublicCompositionBudget,
    cache: &crate::page::BlockTemplateCache,
) -> ApiResult<ResolvedPublicHtml> {
    render_resolved_public_template_html_with_surface(
        db,
        resolution,
        active,
        site_ctx,
        site_opts,
        theme_opts,
        locale,
        fallback_html,
        route_entry,
        route_ctx,
        None,
        budget,
        cache,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn render_resolved_public_template_html_with_surface(
    db: &SqlitePool,
    resolution: TemplateResolution,
    active: Option<&theme_storage::ActiveTheme>,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, serde_json::Value>,
    theme_opts: &BTreeMap<String, serde_json::Value>,
    locale: Option<&str>,
    fallback_html: &str,
    route_entry: Option<(&str, &str)>,
    route_ctx: PublicRouteContext<'_>,
    pre_inspected: Option<template_data::PreInspectedSurface>,
    budget: &mut overrides::PublicCompositionBudget,
    cache: &crate::page::BlockTemplateCache,
) -> ApiResult<ResolvedPublicHtml> {
    if active.is_none_or(|a| !a.is_render_source() || a.is_preview_theme)
        || matches!(
            &resolution,
            TemplateResolution::CoreFallback | TemplateResolution::PluginFallback { .. }
        )
    {
        opendash_engine::page_cache::audit::reject();
    }
    let pre = match pre_inspected {
        Some(p) => p,
        None => {
            template_data::inspect_surface_for_resolution(
                db,
                &resolution,
                active,
                route_ctx.entry_schema,
                route_ctx.term_schema,
            )
            .await?
        }
    };
    let template_data::PreInspectedSurface { inspection } = pre;

    if !inspection.has_shell_or_theme && matches!(&resolution, TemplateResolution::CoreFallback) {
        return Ok(ResolvedPublicHtml {
            html: content_render::fallback_document(route_ctx.route_kind, fallback_html, None)?,
            has_active_contact_form: false,
            needs_blocks_js: false,
            used_entry_content: true,
            canvas_layout: true,
            theme_context: serde_json::Value::Null,
            precompiled_shell: overrides::PrecompiledPublicShell::default(),
        });
    }

    let mut menus =
        crate::storage::menu::resolve_active_slot_menus_for_path(db, route_ctx.route_path, locale)
            .await?;
    if let Some(svc) = route_ctx.services {
        svc.hooks
            .filter_public_menu_map(
                &mut menus,
                route_ctx.resolved_locale,
                route_ctx.route_path,
                svc.current_customer.is_some(),
                &svc.origin_host,
                &svc.render_cache,
                svc.preview_theme.is_some(),
            )
            .await;
    }
    let related_entries = if inspection.uses_related_entries
        && let (Some(eid), Some(tkey)) = (route_ctx.entry_id, route_ctx.entry_type_key)
    {
        if matches!(&resolution, TemplateResolution::DbOverride(_)) {
            let mut tx = db.begin().await?;
            let rows = public_content::query_related_entries_in_tx(
                &mut tx,
                eid,
                tkey,
                inspection.related_limit.max(1),
                false,
                &inspection.loop_projection,
            )
            .await?;
            tx.commit().await?;
            rows
        } else {
            public_content::query_related_entries(db, eid, tkey, 6.max(inspection.related_limit))
                .await?
        }
    } else {
        Vec::new()
    };
    let owned_td = template_data::build_public_template_data(
        db,
        template_data::BuildPublicTemplateDataInput {
            site_opts,
            theme_opts,
            active_theme_id: active.map(|a| a.manifest.theme_id.as_str()),
            resolved_locale: route_ctx.resolved_locale,
            locale_target: route_ctx.locale_target,
            route_kind: route_ctx.route_kind,
            route_path: route_ctx.route_path,
            entry_id: route_ctx.entry_id,
            entry_type_key: route_ctx.entry_type_key,
            breadcrumbs: route_ctx.breadcrumbs,
            pagination: route_ctx.pagination,
            entry: route_ctx.entry,
            entry_schema: route_ctx.entry_schema,
            entry_body_html: route_ctx.entry_body_html.map(str::to_owned),
            entry_has_builder_body: route_ctx.entry_has_builder_body,
            entries: route_ctx.entries,
            content_type: route_ctx.archive_type.clone(),
            term: route_ctx.term_summary.clone(),
            active_filter_term_id: route_ctx.active_filter_term_id,
            menus_by_slot: menus.clone(),
            inspection: &inspection,
            related_entries: related_entries.clone(),
            current_customer: route_ctx.current_customer,
            cart_token_hash: route_ctx.cart_token_hash.map(str::to_owned),
            cart_used: route_ctx.cart_used.clone(),
            menu_filter: route_ctx
                .services
                .map(PublicRenderServices::menu_filter_ctx),
        },
    )
    .await?;
    let exclude_post_id = (route_ctx.entry_type_key == Some("post"))
        .then_some(route_ctx.entry_id)
        .flatten();
    let recent_limit = active
        .and_then(|t| t.manifest.recent_posts_limit)
        .unwrap_or(6)
        .clamp(1, 24);
    let recent_posts = if inspection.uses_recent_posts {
        public_content::query_recent_posts(db, exclude_post_id, locale, recent_limit).await?
    } else {
        Vec::new()
    };
    let taxonomies = if inspection.uses_taxonomies {
        Some(public_content::query_public_taxonomies(db, locale).await?)
    } else {
        None
    };
    let theme_assets = active
        .map(theme_storage::ActiveTheme::asset_url_map)
        .unwrap_or_default();
    let mut context = content_render::build_public_theme_context(PublicThemeContextInput {
        site: site_ctx,
        site_options: site_opts,
        options: theme_opts,
        custom_options: route_ctx.custom_options,
        theme_assets: &theme_assets,
        menus: &menus,
        route_kind: route_ctx.route_kind,
        route_path: route_ctx.route_path,
        breadcrumbs: route_ctx.breadcrumbs,
        pagination: route_ctx.pagination,
        archive_url: route_ctx.archive_url,
        previous_url: route_ctx.previous_url,
        next_url: route_ctx.next_url,
        entries: route_ctx.entries,
        related_entries: &related_entries,
        recent_posts: &recent_posts,
        taxonomy: route_ctx.taxonomy,
        taxonomies: taxonomies.as_ref(),
        term: route_ctx.term,
        content_type: route_ctx.content_type,
        entry: route_ctx.entry,
        search: route_ctx.search,
    })?;
    if let (Some(comm_val), serde_json::Value::Object(map)) = (route_ctx.commerce, &mut context) {
        map.insert("commerce".to_owned(), comm_val.clone());
    }
    let fmt_cfg = crate::template_sec::RenderFormattingConfig {
        timezone: site_ctx.timezone.to_owned(),
        ..Default::default()
    };

    // A fallback renderer can return a complete HTML document. Only its
    // normalized body fragment and authorized styles may enter a typed slot;
    // injecting a second document envelope would invalidate the whole page.
    let slot_html = if matches!(&resolution, TemplateResolution::CoreFallback) {
        String::new()
    } else {
        match crate::document::normalize_public_document_with_options(
            route_ctx.entry_body_html.unwrap_or(fallback_html),
            true,
        ) {
            Ok(parts) => {
                let mut fragment = parts.authorized_styles.concat();
                fragment.push_str(&parts.body_fragment);
                fragment
            }
            Err(_) => return Err(ApiError::internal("Invalid entry content document.")),
        }
    };
    let rendered: ApiResult<ResolvedPublicHtml> = match resolution {
        TemplateResolution::CoreFallback => Ok(ResolvedPublicHtml {
            html: content_render::fallback_document(route_ctx.route_kind, fallback_html, None)?,
            has_active_contact_form: false,
            needs_blocks_js: false,
            used_entry_content: true,
            canvas_layout: true,
            theme_context: context,
            precompiled_shell: inspection.precompiled_shell,
        }),
        TemplateResolution::DbOverride(record) => {
            let canvas_layout = record.target.kind
                == opendash_core::theme::TemplateCandidateKind::PageLayout
                && overrides::is_canvas_page_layout(active, record.target.layout_key.as_deref());
            let empty_pages = BTreeMap::new();
            let search_data =
                route_ctx
                    .search
                    .is_search_route
                    .then_some(crate::page::BuilderSearchData {
                        view: route_ctx.search,
                        entries: route_ctx.entries,
                        pagination: route_ctx.pagination,
                    });
            let td_ref = owned_td.as_render_data(site_ctx);
            let rendered = overrides::render_resolved_public_builder_with_commerce_runtime(
                db,
                &record,
                active,
                &context,
                route_entry,
                locale,
                Some(&slot_html),
                route_ctx.list_pages.unwrap_or(&empty_pages),
                route_ctx.route_path.unwrap_or("/"),
                search_data,
                Some(&td_ref),
                route_ctx.main_catalog_runtime,
                budget,
                cache,
            )
            .await?;
            Ok(ResolvedPublicHtml {
                html: rendered.html,
                has_active_contact_form: rendered.has_active_contact_form,
                needs_blocks_js: rendered.needs_blocks_js,
                used_entry_content: rendered.used_entry_content,
                canvas_layout,
                theme_context: context,
                precompiled_shell: inspection.precompiled_shell,
            })
        }
        TemplateResolution::ActiveTheme { target_key, html }
        | TemplateResolution::CorePageLayout { target_key, html } => {
            let empty_pages = BTreeMap::new();
            let search_data =
                route_ctx
                    .search
                    .is_search_route
                    .then_some(crate::page::BuilderSearchData {
                        view: route_ctx.search,
                        entries: route_ctx.entries,
                        pagination: route_ctx.pagination,
                    });
            let td_ref = owned_td.as_render_data(site_ctx);
            let rendered = overrides::render_theme_root_with_commerce_runtime(
                db,
                &target_key,
                &html,
                active,
                &context,
                route_entry,
                locale,
                Some(&slot_html),
                route_ctx.list_pages.unwrap_or(&empty_pages),
                route_ctx.route_path.unwrap_or("/"),
                search_data,
                Some(&td_ref),
                route_ctx.main_catalog_runtime,
                budget,
                cache,
            )
            .await?;
            Ok(ResolvedPublicHtml {
                html: rendered.html,
                has_active_contact_form: rendered.has_active_contact_form,
                needs_blocks_js: rendered.needs_blocks_js,
                used_entry_content: rendered.used_entry_content,
                canvas_layout: overrides::is_canvas_page_layout(
                    active,
                    target_key.strip_prefix("page_layout:"),
                ),
                theme_context: context,
                precompiled_shell: inspection.precompiled_shell,
            })
        }
        TemplateResolution::PluginFallback {
            plugin_id,
            target_key,
            html,
            loader_templates,
            combined_digest,
        } => {
            let td_ref = owned_td.as_render_data(site_ctx);
            let effective_fmt = if !budget.shared_l10n.is_empty() {
                crate::template_sec::RenderFormattingConfig {
                    timezone: fmt_cfg.timezone.clone(),
                    date_format: fmt_cfg.date_format.clone(),
                    time_format: fmt_cfg.time_format.clone(),
                    l10n_locale: Some(budget.shared_locale_code.clone()),
                    l10n_domain: budget.shared_domain.clone(),
                    l10n_catalogs: budget.shared_l10n.clone(),
                }
            } else {
                fmt_cfg
            };
            let rendered_html = crate::storage::plugin_templates::render_resolved_plugin_template(
                &plugin_id,
                &target_key,
                &html,
                &combined_digest,
                &loader_templates,
                &context,
                Some(&slot_html),
                &effective_fmt,
                &mut budget.render_budget,
                td_ref.query_bridge.as_ref(),
            )
            .await?;
            Ok(ResolvedPublicHtml {
                html: rendered_html,
                has_active_contact_form: false,
                needs_blocks_js: false,
                used_entry_content: !slot_html.is_empty(),
                canvas_layout: false,
                theme_context: context,
                precompiled_shell: inspection.precompiled_shell,
            })
        }
    };
    let rendered = rendered?;
    if rendered.html.contains("data-od-product-context")
        && let Some(used) = route_ctx.cart_used
    {
        used.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(rendered)
}
