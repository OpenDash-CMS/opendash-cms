use std::collections::BTreeMap;

use opendash_core::commerce::is_vi_locale;
use serde_json::{Value, json};

use super::*;
use crate::content_render::{
    ArchiveTypeSummary, BreadcrumbItem, LocaleRenderContext, PaginationView,
    PublicThemeContextInput, SearchView, SiteContext, TemplateRenderData,
};

pub fn is_commerce_shop_target(target: &TemplateCandidate) -> bool {
    target.kind == TemplateCandidateKind::Archive
        && target.content_type.as_deref() == Some("product")
        && target.entry_id.is_none()
        && target.selector_slug.is_none()
        && target.taxonomy.is_none()
        && target.term_id.is_none()
}

pub fn is_commerce_taxonomy_target(target: &TemplateCandidate) -> bool {
    target.kind == TemplateCandidateKind::Taxonomy
        && matches!(
            target.taxonomy.as_deref(),
            Some("product_cat" | "product_tag")
        )
}

pub(in crate::storage::overrides) async fn configure_commerce_taxonomy_preview_state_in_tx(
    conn: &mut SqliteConnection,
    target: &TemplateCandidate,
    resolved_term: Option<&(crate::content_render::PublicTermDetailView, String)>,
    state: &mut crate::storage::builder::BuilderRenderContext,
) -> ApiResult<()> {
    if !is_commerce_taxonomy_target(target) || !settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(());
    }
    state.commerce.is_shop_template_preview = true;
    let tax_key = target.taxonomy.as_deref().unwrap_or("product_cat");
    let rt = if let Some((term, _)) = resolved_term {
        let base_url = term
            .url
            .clone()
            .unwrap_or_else(|| format!("/{tax_key}/{}", term.slug));
        crate::storage::commerce::MainCatalogRuntimeContext::default()
            .with_locked_taxonomy(tax_key, &term.slug, base_url)
    } else if let Some(slug) = target.selector_slug.as_deref() {
        crate::storage::commerce::MainCatalogRuntimeContext::default().with_locked_taxonomy(
            tax_key,
            slug,
            format!("/{tax_key}/{slug}"),
        )
    } else {
        crate::storage::commerce::MainCatalogRuntimeContext {
            locked_taxonomy: Some((tax_key.to_owned(), String::new())),
            catalog_base_url: Some(format!("/{tax_key}/sample")),
            page: 1,
            ..Default::default()
        }
    };
    state.commerce.main_catalog_runtime = Some(rt);
    Ok(())
}

pub fn commerce_shop_shell_html() -> &'static str {
    "<!doctype html>\n<html lang=\"{{ locale.language_tag }}\" dir=\"{{ locale.direction }}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n{{ od_head() }}\n</head>\n<body class=\"bg-od-surface text-od-text\">\n{{ od_part(\"header\") }}\n<main id=\"main-content\" class=\"py-8\">\n{{ od_content() }}\n</main>\n{{ od_part(\"footer\") }}\n{{ od_footer() }}\n</body>\n</html>"
}

pub fn default_commerce_shop_document() -> BuilderDocument {
    let raw = json!({
        "schema_version": 1,
        "blocks": [
            {
                "id": "sf-shop-head-sec",
                "block_id": "core/section",
                "props": {
                    "tag": "section",
                    "content_width": "boxed",
                    "padding": { "top": 0, "bottom": 16 }
                },
                "meta": { "name": "Shop Header" },
                "children": [
                    {
                        "id": "sf-shop-head-row",
                        "block_id": "core/row",
                        "props": { "columns": 1, "layout_mode": "equal", "gap": 0 },
                        "children": [
                            {
                                "id": "sf-shop-head-col",
                                "block_id": "core/column",
                                "props": { "span": 12 },
                                "children": [
                                    {
                                        "id": "sf-shop-title",
                                        "block_id": "core/archive-title",
                                        "props": { "size": "4xl" }
                                    }
                                ]
                            }
                        ]
                    }
                ]
            },
            {
                "id": "sf-shop-body-sec",
                "block_id": "core/section",
                "props": {
                    "tag": "section",
                    "content_width": "boxed"
                },
                "meta": { "name": "Shop Catalog" },
                "children": [
                    {
                        "id": "sf-shop-body-row",
                        "block_id": "core/row",
                        "props": {
                            "layout_mode": "grid_12",
                            "gap": { "desktop": 32, "tablet": 24, "mobile": 16 }
                        },
                        "children": [
                            {
                                "id": "sf-shop-sidebar-col",
                                "block_id": "core/column",
                                "props": { "span": { "desktop": 3, "mobile": 12 } },
                                "children": [
                                    {
                                        "id": "sf-shop-search",
                                        "block_id": "core/product-search",
                                        "props": { "show_live_suggestions": true, "show_button": true }
                                    },
                                    {
                                        "id": "sf-shop-filters",
                                        "block_id": "core/product-filters",
                                        "props": {}
                                    }
                                ]
                            },
                            {
                                "id": "sf-shop-main-col",
                                "block_id": "core/column",
                                "props": { "span": { "desktop": 9, "mobile": 12 } },
                                "children": [
                                    {
                                        "id": "sf-shop-active-filters",
                                        "block_id": "core/product-active-filters",
                                        "props": {}
                                    },
                                    {
                                        "id": "sf-shop-sort",
                                        "block_id": "core/product-sort",
                                        "props": {}
                                    },
                                    {
                                        "id": "sf-shop-grid",
                                        "block_id": "core/product-list",
                                        "props": {
                                            "query_mode": "main_catalog",
                                            "sort": "newest",
                                            "limit": 12,
                                            "show_pagination": true,
                                            "layout": "grid",
                                            "columns": { "desktop": 3, "tablet": 2, "mobile": 1 },
                                            "gap": { "desktop": 24, "tablet": 20, "mobile": 16 },
                                            "aspect_ratio": "1_1",
                                            "card_surface": "bordered",
                                            "show_quick_add": true,
                                            "show_badges": true,
                                            "show_rating": true,
                                            "show_category": true
                                        }
                                    }
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    });
    serde_json::from_value(raw).expect("valid default commerce shop BuilderDocument")
}

#[allow(clippy::too_many_arguments)]
pub async fn render_public_commerce_shop_root(
    db: &SqlitePool,
    active: &ActiveTheme,
    site_ctx: &SiteContext<'_>,
    site_opts: &BTreeMap<String, Value>,
    theme_opts: &BTreeMap<String, Value>,
    custom_opts: &BTreeMap<String, Value>,
    locale_ctx: &Value,
    locale_render_ctx: &LocaleRenderContext,
    menus: &BTreeMap<String, menu::MenuViewModel>,
    shop_path: &str,
    raw_query: Option<&str>,
    decimal_digits: u8,
    budget: &mut PublicCompositionBudget,
    cache: &page::BlockTemplateCache,
    cart_token_hash: Option<&str>,
    cart_used: std::sync::Arc<std::sync::atomic::AtomicBool>,
    menu_filter: Option<&crate::storage::template_queries::bridge::PublicMenuFilterCtx>,
    is_customer_logged_in: bool,
) -> ApiResult<Option<(RenderedLayout, Value)>> {
    let target = TemplateCandidate {
        content_type: Some("product".to_owned()),
        ..candidate(TemplateCandidateKind::Archive)
    };
    let target_key = "archive:type:product";
    let mut tx = db.begin().await?;
    if !active.is_preview_theme {
        let scope = active_theme_scope_in_conn(&mut tx).await?;
        if scope != active.manifest.theme_id {
            return Err(ApiError::precondition_failed(
                "Active theme changed while rendering shop template.",
            ));
        }
    }
    let override_rec =
        get_typed_override_for_theme_on_connection(&mut tx, target_key, Some(active)).await?;
    let theme_src = active.templates.get(target_key).map(String::as_str);
    if override_rec.is_none() && theme_src.is_none() {
        tx.rollback().await?;
        return Ok(None);
    }

    let effective_locale =
        settings::resolve_requested_locale_in_conn(&mut tx, Some(&locale_render_ctx.code)).await?;
    let mut state = builder::read_render_context_for_locale_tx(
        &mut tx,
        Some(&effective_locale),
        false,
        Some(shop_path),
    )
    .await?;
    state.commerce.main_catalog_runtime = Some(
        crate::storage::commerce::MainCatalogRuntimeContext::parse(raw_query, decimal_digits)?,
    );
    overlay_preview_theme_blocks_on_state(&mut state, Some(active));
    let catalog = state.unified_block_schemas()?;
    let parsed = match theme_src {
        Some(src) => crate::theme::parse_optional_layout_region_preserving_inactive(
            src,
            &catalog,
            &crate::theme::builder_context_for_target(&target),
        )
        .map_err(|e| ApiError::bad_request(e.to_string()))?,
        None => None,
    };

    let (shell_source, doc_ref) = match (parsed.as_ref(), theme_src, override_rec.as_ref()) {
        (Some(p), _, Some(rec)) => (p.compiled_source.as_str(), Some(&rec.document)),
        (Some(p), _, None) => (p.compiled_source.as_str(), Some(&p.document)),
        (None, Some(src), None) => (src, None),
        (None, _, Some(rec)) => (commerce_shop_shell_html(), Some(&rec.document)),
        (None, None, None) => {
            tx.rollback().await?;
            return Ok(None);
        }
    };

    if let Some(doc) = doc_ref {
        let (_, slots, entry_blocks) = document_slot_scan_with_schemas(doc, &catalog)?;
        validate_content_slots(&target, slots, entry_blocks)?;
        collect_effective_docs_and_hydrate_state_in_tx(
            &mut tx,
            &mut state,
            &[doc],
            Some(active),
            false,
        )
        .await?;
    }

    let shop_label = if is_vi_locale(&effective_locale) {
        "Cửa hàng"
    } else {
        "Shop"
    };
    let home_lbl = crate::content_render::core_l10n(&effective_locale).home_label;
    let breadcrumbs = vec![
        BreadcrumbItem {
            name: home_lbl.into_owned(),
            url: Some(locale_render_ctx.home_url.clone()),
            is_current: false,
        },
        BreadcrumbItem {
            name: shop_label.to_owned(),
            url: Some(shop_path.to_owned()),
            is_current: true,
        },
    ];
    let archive_type = ArchiveTypeSummary {
        key: "product".to_owned(),
        label: shop_label.to_owned(),
        description: None,
    };
    let ct_val = json!({ "key": "product", "label": shop_label });
    let pag_empty = PaginationView::empty();
    let search_view = SearchView::inactive_for_locale_ctx(locale_ctx);
    let theme_assets = active.asset_url_map();
    let mut theme_context =
        crate::content_render::build_public_theme_context(PublicThemeContextInput {
            site: site_ctx,
            site_options: site_opts,
            options: theme_opts,
            custom_options: custom_opts,
            theme_assets: &theme_assets,
            menus,
            route_kind: "archive",
            route_path: Some(shop_path),
            breadcrumbs: &breadcrumbs,
            pagination: &pag_empty,
            archive_url: Some(shop_path),
            previous_url: None,
            next_url: None,
            entries: &[],
            related_entries: &[],
            recent_posts: &[],
            taxonomy: None,
            taxonomies: None,
            term: None,
            content_type: Some(&ct_val),
            entry: None,
            search: &search_view,
        })?;
    crate::content_render::sync_preview_locale_and_search(&mut theme_context, locale_ctx);

    let url_policy =
        active_theme_url_policy_in_conn(&mut tx, Some(active), Some(target_key), None, None)
            .await?;
    let mut scan_acc = SurfaceScanAcc::default();
    let scan_stack = vec![target_key.to_owned()];
    if let Some(doc) = doc_ref {
        inspect_db_document_surfaces_in_tx(
            &mut tx,
            doc,
            0,
            &scan_stack,
            Some(active),
            &url_policy,
            &catalog,
            &mut scan_acc,
        )
        .await?;
    }
    inspect_theme_root_parts_in_tx(
        &mut tx,
        target_key,
        shell_source,
        &scan_stack,
        Some(active),
        &url_policy,
        &catalog,
        &mut scan_acc,
    )
    .await?;
    let mut menus_by_key = resolve_scanned_menu_keys_in_tx(
        &mut tx,
        &scan_acc,
        Some(shop_path),
        &effective_locale,
        menus.len(),
    )
    .await?;
    let (_, html_policy) = settings::load_runtime_policies_in_conn(&mut *tx).await?;
    tx.commit().await?;
    if let Some(mf) = menu_filter {
        mf.apply(
            &mut menus_by_key,
            &effective_locale,
            Some(shop_path),
            is_customer_logged_in,
        )
        .await;
        mf.apply_json_map(
            &mut state.menus,
            &effective_locale,
            Some(shop_path),
            is_customer_logged_in,
        )
        .await;
    }
    let domain = active
        .manifest
        .text_domain
        .clone()
        .unwrap_or_else(|| active.manifest.theme_id.clone());
    let mut l10n_catalogs = active.l10n_catalog_map(&effective_locale);
    for (k, v) in
        crate::l10n::CatalogRegistry::global().theme_render_catalogs(&domain, &effective_locale)
    {
        l10n_catalogs.insert(k, v);
    }
    let fmt_cfg = template_sec::RenderFormattingConfig {
        timezone: state.timezone.clone(),
        date_format: state.date_format.clone(),
        time_format: state.time_format.clone(),
        l10n_locale: Some(effective_locale.clone()),
        l10n_domain: Some(domain),
        l10n_catalogs,
    };
    let mut merged_menus = menus.clone();
    for (k, v) in &menus_by_key {
        merged_menus.entry(k.clone()).or_insert_with(|| v.clone());
    }
    let query_bridge: Arc<dyn template_sec::TemplateQueryExecutor> =
        crate::storage::template_queries::TemplateQueryBridge::new(
            db.clone(),
            effective_locale.clone(),
            false,
            Some(active.manifest.theme_id.clone()),
            Some(shop_path.to_owned()),
            &merged_menus,
            &state.options,
            &state.site_options,
            html_policy.unwrap_or_default(),
        )
        .with_commerce_cart(cart_token_hash.map(str::to_owned), cart_used)
        .with_menu_filter(menu_filter.cloned());
    let site_logo = site_opts
        .get("site_logo")
        .and_then(crate::content_render::HydratedMedia::from_value);
    let td = TemplateRenderData {
        site: site_ctx,
        site_logo: site_logo.as_ref(),
        locale: locale_render_ctx,
        menus_by_slot: menus,
        menus_by_key: &menus_by_key,
        breadcrumbs: &breadcrumbs,
        pagination: None,
        entry: None,
        entry_schema: None,
        entry_body_html: None,
        entry_has_builder_body: false,
        adjacent_entries_global: None,
        adjacent_entries_same_taxonomy: None,
        related_entries: &[],
        archive_entries: &[],
        archive_taxonomy_filters: &[],
        active_term_id: None,
        content_type: Some(&archive_type),
        term: None,
        is_preview: false,
        query_bridge: Some(query_bridge.clone()),
    };

    let empty_pages = BTreeMap::new();
    let context = PublicBuilderContext {
        state: &state,
        active: Some(active),
        theme_context: &theme_context,
        _route_entry: None,
        render_locale: &effective_locale,
        list_pages: &empty_pages,
        list_base_path: shop_path,
        cache,
        url_policy: &url_policy,
        fmt_cfg: &fmt_cfg,
        search: None,
        template_data: Some(&td),
        query_bridge: Some(query_bridge),
    };
    let rendered = if let Some(doc) = doc_ref {
        let mut main_out = render_public_builder(
            db,
            doc,
            None,
            0,
            &[target_key.to_owned()],
            &context,
            budget,
            "main",
        )
        .await?;
        let mut shell_out = render_public_theme_segment(
            db,
            target_key,
            shell_source,
            0,
            &[target_key.to_owned()],
            &context,
            budget,
            Some(&main_out.html),
        )
        .await?;
        main_out.html = shell_out.html;
        main_out.has_active_contact_form |= shell_out.has_active_contact_form;
        main_out.needs_blocks_js |= shell_out.needs_blocks_js;
        main_out.has_popup |= shell_out.has_popup;
        main_out.diagnostics.append(&mut shell_out.diagnostics);
        main_out
    } else {
        render_public_theme_segment(
            db,
            target_key,
            shell_source,
            0,
            &[target_key.to_owned()],
            &context,
            budget,
            None,
        )
        .await?
    };
    Ok(Some((rendered, theme_context)))
}

pub(in crate::storage::overrides) async fn build_shop_archive_preview_meta_in_tx(
    conn: &mut SqliteConnection,
    locale: &str,
    home_label: &str,
) -> ApiResult<(ArchiveTypeSummary, Vec<BreadcrumbItem>)> {
    let shop_label = if is_vi_locale(locale) {
        "Cửa hàng"
    } else {
        "Shop"
    };
    let shop_url = crate::storage::settings::resolve_order_storefront_url_in_conn(
        conn,
        locale,
        opendash_core::commerce::StorefrontSlugRole::Shop,
    )
    .await?;
    Ok((
        ArchiveTypeSummary {
            key: "product".to_owned(),
            label: shop_label.to_owned(),
            description: None,
        },
        vec![
            BreadcrumbItem {
                name: home_label.to_owned(),
                url: Some("/".to_owned()),
                is_current: false,
            },
            BreadcrumbItem {
                name: shop_label.to_owned(),
                url: Some(shop_url),
                is_current: true,
            },
        ],
    ))
}
