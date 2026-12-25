use super::*;
use crate::content_render::{
    self, PaginationView, PublicThemeContextInput, SearchView, SiteContext,
};
use crate::seo::SeoView;
use crate::storage::{overrides, settings, theme as theme_storage};
use opendash_core::theme::EnqueueCondition;

#[allow(clippy::too_many_arguments)]
pub(super) async fn render_extension_html_document(
    db: &SqlitePool,
    themes_root: Option<&std::path::Path>,
    body_fragment: &str,
    safe_title: &str,
    use_theme_layout: bool,
    theme_layout: Option<ThemeLayoutMenuCtx<'_>>,
    allow_commerce_shell: bool,
    customer: Option<&crate::storage::customers::CustomerView>,
) -> Result<String, Response> {
    let (locale_code, bcp47, dir) = settings::get_locale_bcp47_and_dir(db, None)
        .await
        .unwrap_or_else(|_| ("vi".into(), "vi".into(), "ltr".into()));
    let commerce_shell_cfg =
        if allow_commerce_shell && settings::is_commerce_enabled(db).await.unwrap_or(false) {
            let def_loc = settings::get_default_locale_code(db)
                .await
                .unwrap_or_else(|_| "vi".into());
            let prefix = if locale_code == def_loc {
                String::new()
            } else {
                format!("/{locale_code}")
            };
            let slugs = settings::get_commerce_permalinks(db)
                .await
                .map(|p| p.slugs)
                .unwrap_or_default();
            Some(content_render::CommerceShellConfig {
                locale: locale_code.clone(),
                prefix,
                slugs,
            })
        } else {
            None
        };
    let seo_view = SeoView::for_noindex_page_with_dir(&bcp47, &dir, safe_title);
    let embedded = |body: &str| {
        content_render::fallback_document("extension", body, None).map_err(|_| {
            json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_html_output",
                "Could not build the extension HTML document.",
            )
        })
    };

    if !use_theme_layout {
        let doc = content_render::compose_document_with_seo_with_assets(
            None,
            &embedded(body_fragment)?,
            None,
            &seo_view,
            &["od-route-extension"],
            &ResolvedEnqueuedAssets::default(),
            true,
        )
        .map_err(|_| {
            json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_html_output",
                "Could not build the HTML document for the extension route.",
            )
        })?;
        let doc = content_render::apply_render_hooks_to_document(doc, "", &[], &[], "", &[])
            .map_err(|_| {
                json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "invalid_html_output",
                    "Could not sanitize render markers for the extension route.",
                )
            })?;
        let doc =
            content_render::finalize_document_commerce_shell(doc, commerce_shell_cfg.as_ref())
                .map_err(|_| {
                    json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "invalid_html_output",
                        "Could not finalize Commerce shell for the extension route.",
                    )
                })?;
        return Ok(doc);
    }

    let active = match themes_root {
        Some(root) => theme_storage::load_render_theme(db, root)
            .await
            .map_err(|_| {
                json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "invalid_html_output",
                    "Could not load the active theme for the extension route.",
                )
            })?,
        None => None,
    };

    let site = settings::get_general_for_locale(db, None)
        .await
        .map_err(|_| {
            json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_html_output",
                "Could not load site configuration for the extension route.",
            )
        })?;
    let pub_settings = settings::get_public(db).await.map_err(|_| {
        json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_html_output",
            "Could not load public configuration for the extension route.",
        )
    })?;
    let mut budget = overrides::PublicCompositionBudget::default();
    budget.render_budget.enable_convention_slots = false;
    let (site_opts, opts) = settings::get_active_public_theme_options_for_locale_with_nonces(
        db,
        None,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await
    .unwrap_or_default();
    let (resolved_locale, _, _) = settings::get_locale_bcp47_and_dir(db, None)
        .await
        .unwrap_or_else(|_| ("vi".into(), "vi".into(), "ltr".into()));
    let custom_opts = crate::storage::options_pages::load_active_custom_options_public(
        db,
        Some(&resolved_locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await
    .unwrap_or_default();

    let site_origin = pub_settings
        .public_origin
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("");
    let site_ctx = SiteContext {
        title: &site.site_title,
        tagline: &site.tagline,
        timezone: &site.timezone,
        origin: site_origin,
        current_year: content_render::current_year_in_timezone(&site.timezone),
    };
    let _fmt_cfg = crate::template_sec::RenderFormattingConfig {
        timezone: site.timezone.clone(),
        ..Default::default()
    };
    let locale_ctx = crate::storage::seo::build_theme_locale_context(
        db,
        Some(&resolved_locale),
        crate::storage::seo::ThemeLocaleTarget::None,
    )
    .await
    .map_err(|_| {
        json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_html_output",
            "Could not load language context for the extension route.",
        )
    })?;
    let search = SearchView::inactive_for_locale_ctx(&locale_ctx);
    budget.set_locale_context(active.as_ref(), &resolved_locale, locale_ctx);
    budget.render_budget.locale = resolved_locale.clone();
    budget.render_budget.page_title = Some(safe_title.to_owned());

    let req_path = theme_layout.as_ref().map(|c| c.request_path);
    let mut menus = crate::storage::menu::resolve_active_slot_menus_for_path(
        db,
        req_path,
        Some(&resolved_locale),
    )
    .await
    .unwrap_or_default();
    if let Some(ref ctx) = theme_layout {
        ctx.hooks
            .filter_public_menu_map(
                &mut menus,
                &resolved_locale,
                Some(ctx.request_path),
                customer.is_some(),
                &ctx.origin_host,
                ctx.render_cache,
                false,
            )
            .await;
    }
    let theme_assets = active
        .as_ref()
        .map_or_else(BTreeMap::new, theme_storage::ActiveTheme::asset_url_map);
    let pagination = PaginationView::empty();
    let theme_context = content_render::build_public_theme_context(PublicThemeContextInput {
        site: &site_ctx,
        site_options: &site_opts,
        options: &opts,
        custom_options: &custom_opts,
        theme_assets: &theme_assets,
        menus: &menus,
        route_kind: "extension",
        route_path: req_path,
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
    })
    .map_err(|_| {
        json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_html_output",
            "Could not build theme context for the extension route.",
        )
    })?;

    let cache = crate::page::BlockTemplateCache::global();
    let wrapped_body = if let Some(active) = active.as_ref() {
        if let Some(source) = active.templates.get("page") {
            let mut menus_by_key = overrides::resolve_theme_root_menus_by_key_for_path(
                db,
                "page",
                source,
                Some(active),
                req_path,
                Some(&resolved_locale),
                menus.len(),
            )
            .await
            .unwrap_or_default();
            if let Some(ref ctx) = theme_layout {
                ctx.hooks
                    .filter_public_menu_map(
                        &mut menus_by_key,
                        &resolved_locale,
                        Some(ctx.request_path),
                        customer.is_some(),
                        &ctx.origin_host,
                        ctx.render_cache,
                        false,
                    )
                    .await;
            }
            let menu_filter = theme_layout.as_ref().map(|ctx| {
                crate::storage::template_queries::bridge::PublicMenuFilterCtx {
                    hooks: Arc::clone(ctx.hooks),
                    render_cache: Arc::clone(ctx.render_cache),
                    origin_host: ctx.origin_host.clone(),
                    bypass_cache: false,
                }
            });
            let empty_entries = Vec::new();
            let empty_breadcrumbs = Vec::new();
            let locale_render_ctx = crate::storage::seo::build_locale_render_context(
                db,
                Some(&resolved_locale),
                crate::storage::seo::ThemeLocaleTarget::None,
            )
            .await
            .map_err(|_| {
                json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "invalid_html_output",
                    "Could not load language context for the extension route.",
                )
            })?;
            let html_policy = {
                let mut conn = db.acquire().await.map_err(|_| {
                    json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "invalid_html_output",
                        "Could not acquire database connection for extension template render.",
                    )
                })?;
                settings::load_runtime_policies_in_conn(&mut conn)
                    .await
                    .ok()
                    .and_then(|(_, p)| p)
                    .unwrap_or_default()
            };
            let query_bridge: Arc<dyn crate::template_sec::TemplateQueryExecutor> =
                crate::storage::template_queries::TemplateQueryBridge::new(
                    db.clone(),
                    resolved_locale.clone(),
                    false,
                    Some(active.manifest.theme_id.clone()),
                    req_path.map(str::to_owned),
                    &menus,
                    &opts,
                    &site_opts,
                    html_policy,
                )
                .with_customer(customer.cloned())
                .with_menu_filter(menu_filter);
            let site_logo = site_opts
                .get("site_logo")
                .and_then(content_render::HydratedMedia::from_value);
            let td = content_render::TemplateRenderData {
                site: &site_ctx,
                site_logo: site_logo.as_ref(),
                locale: &locale_render_ctx,
                menus_by_slot: &menus,
                menus_by_key: &menus_by_key,
                breadcrumbs: &empty_breadcrumbs,
                pagination: None,
                entry: None,
                entry_schema: None,
                entry_body_html: Some(body_fragment),
                entry_has_builder_body: true,
                adjacent_entries_global: None,
                adjacent_entries_same_taxonomy: None,
                related_entries: &empty_entries,
                archive_entries: &empty_entries,
                archive_taxonomy_filters: &[],
                active_term_id: None,
                content_type: None,
                term: None,
                is_preview: false,
                query_bridge: Some(query_bridge),
            };
            overrides::render_theme_root_with_template_data_for_locale(
                db,
                "page",
                source,
                Some(active),
                &theme_context,
                None,
                Some(&resolved_locale),
                Some(body_fragment),
                &std::collections::BTreeMap::new(),
                "/",
                None,
                Some(&td),
                &mut budget,
                cache,
            )
            .await
            .map_err(|_| {
                json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "invalid_html_output",
                    "Could not render the full theme layout.",
                )
            })?
            .html
        } else {
            embedded(body_fragment)?
        }
    } else {
        embedded(body_fragment)?
    };

    let mut enqueued =
        crate::routes::public_content::enqueued_for_route(active.as_ref(), EnqueueCondition::All);
    crate::routes::public_content::apply_design_tokens_override(
        &mut enqueued,
        active.as_ref(),
        &site_opts,
    );
    let doc = content_render::compose_document_with_seo_with_assets(
        None,
        &wrapped_body,
        None,
        &seo_view,
        &["od-route-extension", "od-route-extension-theme-layout"],
        &enqueued,
        true,
    )
    .and_then(|html| {
        let cleared: Vec<(String, String)> = budget
            .render_budget
            .hook_nonces
            .entries()
            .iter()
            .map(|s| (s.nonce.clone(), String::new()))
            .collect();
        let html =
            content_render::apply_render_hooks_to_document(html, "", &[], &[], "", &cleared)?;
        let html =
            content_render::finalize_document_icons(html, &budget.render_budget.icon_nonces)?;
        let html =
            content_render::finalize_document_images(html, &budget.render_budget.image_nonces)?;
        let html = content_render::finalize_document_richtext(
            html,
            &budget.render_budget.richtext_nonces,
        )?;
        let html = content_render::finalize_document_blocks_js(
            html,
            budget.render_budget.needs_blocks_js,
        )?;
        content_render::finalize_document_commerce_shell(html, commerce_shell_cfg.as_ref())
    })
    .map_err(|_| {
        json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_html_output",
            "Could not finalize the HTML document using the theme layout.",
        )
    })?;
    Ok(doc)
}
