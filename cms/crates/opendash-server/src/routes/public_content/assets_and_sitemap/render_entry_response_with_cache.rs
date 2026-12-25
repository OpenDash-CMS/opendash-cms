use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn render_entry_response_with_cache(
    db: &SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    entry: crate::storage::entries::ContentEntryRecord,
    canonical_path_override: Option<String>,
    is_home: bool,
    raw_query: Option<&str>,
    cache: &crate::page::BlockTemplateCache,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Response> {
    if matches!(entry.content_type_key.as_str(), "post" | "page")
        && entry.publication_status == "published"
        && let Some(path) = canonical_path_override.as_deref()
        && let Some(resp) = crate::routes::public_content::page_cache::lookup(
            services,
            path,
            &entry.locale,
            format!("{}:{}:{}", is_home, entry.content_type_key, entry.id),
        )
        .await
    {
        return Ok(resp);
    }
    opendash_engine::media_policy::ensure(
        &db,
        services.as_ref().is_none_or(|s| s.preview_theme.is_some()),
    )
    .await;
    let db = db.clone();
    let list_pages = crate::public_context::parse_list_pages(raw_query);
    let list_base_path = canonical_path_override.as_deref().unwrap_or("/");
    let menu_filter = services.map(PublicRenderServices::menu_filter_ctx);
    let snapshot = public_content::load_entry_render_snapshot_with_options_and_visitor(
        &db,
        entry.id,
        themes_root.as_ref().map(|Extension(root)| root.0.as_path()),
        cache,
        list_base_path,
        &list_pages,
        services.and_then(|s| s.current_customer.as_ref()),
        public_content::EntryVisitorOptions {
            cart_token_hash: services.and_then(|s| s.cart_token_hash.as_deref()),
            cart_used: services.map(|s| s.cart_used.clone()),
            menu_filter: menu_filter.as_ref(),
        },
    )
    .await?;
    let Some(snapshot) = snapshot else {
        return render_not_found_response_for_locale(&db, themes_root, None, services).await;
    };
    let public_content::PublicEntryRenderSnapshot {
        linked_terms,
        entry,
        locale: entry_locale,
        effective_schema,
        eligible_public_taxonomies,
        terms,
        active,
        mut resolution,
        body: entry_body,
        budget: mut entry_render_budget,
    } = snapshot;
    let schema = &effective_schema.base.descriptor;
    if is_home {
        let page_layout_key = entry
            .page_layout_key
            .as_ref()
            .filter(|key| {
                opendash_core::theme::is_available_page_layout(
                    active.as_ref().map(|theme| &theme.manifest),
                    key,
                )
            })
            .cloned();
        // Preserve the Page's own Builder body. Only the shared template
        // candidate chain changes: PageLayout -> Page -> Index.
        let candidates =
            overrides::build_candidates(&PublicTemplateContext::Page { page_layout_key })?;
        resolution = overrides::resolve_template_2axis(
            &db,
            &candidates,
            active.as_ref().map(|v| &v.templates),
            active.as_ref().map(|v| &v.parts),
            active.as_ref().map(|v| &v.page_layouts),
        )
        .await?;
    }
    let type_key = entry.content_type_key.clone();
    let entry_id_for_seo = entry.id;
    let entry_title_for_seo = entry.title.clone();
    let canonical_path = canonical_path_override
        .ok_or_else(|| ApiError::not_found("Không tìm thấy canonical nội dung."))?;
    let canonical_path_for_seo = canonical_path.clone();
    let _context = if is_home {
        PublicRequestContext::Home {
            canonical_path: canonical_path.clone(),
        }
    } else {
        PublicRequestContext::Single {
            entry_id: entry.id,
            type_key: type_key.clone(),
            slug: entry.slug.clone(),
            canonical_path: canonical_path.clone(),
        }
    };
    let site = settings::get_general_for_locale(&db, Some(&entry_locale)).await?;
    let pub_settings = settings::get_public(&db).await?;
    let mut richtext_nonces = crate::template_sec::RichTextNonceTable::default();
    let (site_opts, theme_opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        &db,
        active.as_ref(),
        Some(&entry_locale),
        Some(&mut richtext_nonces),
    )
    .await?;
    let site_ctx = SiteContext {
        title: &site.site_title,
        tagline: &site.tagline,
        timezone: &site.timezone,
        origin: normalized_origin(pub_settings.public_origin.as_deref()),
        current_year: content_render::current_year_in_timezone(&site.timezone),
    };
    let fmt_cfg = crate::template_sec::RenderFormattingConfig {
        timezone: site.timezone.clone(),
        date_format: site.date_format.clone(),
        time_format: site.time_format.clone(),
        ..Default::default()
    };
    let (archive_path, mut view, entry_allow_unfiltered) = {
        let mut conn = db.acquire().await?;
        let path =
            permalinks::canonical_archive_path_in_tx(&mut conn, &type_key, &entry_locale).await?;
        let mut proj_map =
            crate::storage::plugin_projections::batch_load_entry_projections_in_conn(
                &mut conn,
                &[entry.id],
            )
            .await?;
        let mut view = public_content::hydrate_single_entry_view_in_conn(
            &mut conn,
            &entry,
            &effective_schema,
            Some(canonical_path_for_seo.clone()),
            &terms,
            &eligible_public_taxonomies,
            FieldRole::Editor,
            false,
            Some(&mut richtext_nonces),
        )
        .await?;
        linked_terms.attach(&mut view);
        if let Some(proj) = proj_map.remove(&entry.id) {
            view.ext = proj.ext;
            view.theme_ext = proj.theme_ext;
        }
        let entry_allow = settings::resolve_entry_author_unfiltered_in_conn(
            &mut conn,
            &opendash_core::backup::PortableRuntimeConfigV1::default(),
            false,
            entry.author_user_id,
        )
        .await;
        (path, view, entry_allow)
    };
    let home_label = content_render::core_l10n(&entry_locale).home_label;
    let display_type_label =
        content_render::localized_core_content_type_label(&type_key, &schema.label, &entry_locale);
    let archive_breadcrumb_label =
        settings::resolve_archive_display_label(&db, &type_key, &schema.label, &entry_locale)
            .await?;
    let breadcrumbs = if is_home {
        content_render::home_breadcrumbs(
            home_label.as_ref(),
            Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
        )
    } else {
        content_render::single_breadcrumbs(
            home_label.as_ref(),
            Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
            &type_key,
            &archive_breadcrumb_label,
            schema.settings.has_archive,
            archive_path.clone(),
            view.primary_category.as_ref(),
            &view.title,
            Some(canonical_path_for_seo.clone()),
        )
    };
    let entry_has_form = entry_body
        .as_ref()
        .is_some_and(|body| body.has_active_contact_form);
    let entry_needs_blocks_js = entry_body.as_ref().is_some_and(|body| body.needs_blocks_js);
    let (builder_body_fragment, builder_fallback_override) = match entry_body.as_ref() {
        Some(body) => match services {
            Some(svc) => {
                let (frag, ov) = svc
                    .hooks
                    .transform_builder_entry_body(
                        crate::hooks::ContentRenderHtmlRequest {
                            entry_id: entry.id,
                            type_key: &type_key,
                            version: entry.version,
                            locale: &entry_locale,
                            origin_host: &svc.origin_host,
                            content_mode: "builder",
                            allow_unfiltered: entry_allow_unfiltered,
                            bypass_cache: svc.preview_theme.is_some(),
                        },
                        &body.html,
                        &svc.render_cache,
                    )
                    .await;
                (Some(frag), ov)
            }
            None => {
                let unchanged =
                    match crate::document::normalize_public_document_with_options(&body.html, true)
                    {
                        Ok(parts) => {
                            let mut f = parts.authorized_styles.concat();
                            f.push_str(&parts.body_fragment);
                            f
                        }
                        Err(_) => body.html.clone(),
                    };
                (Some(unchanged), None)
            }
        },
        None => (None, None),
    };
    let classic_body_fragment = if entry_body.is_none() {
        let is_hydrated_classic = !entry
            .values
            .get("body")
            .and_then(serde_json::Value::as_str)
            .is_some_and(opendash_core::builder_blocks::contains_blocks);
        let hydrated_raw = view
            .richtext_html
            .get("body")
            .cloned()
            .filter(|_| is_hydrated_classic);
        let existing_nonce = if is_hydrated_classic {
            view.fields
                .get("body")
                .and_then(serde_json::Value::as_str)
                .filter(|s| s.starts_with("OD_"))
                .map(str::to_owned)
        } else {
            None
        };
        let fallback_body_raw = if hydrated_raw.is_none() {
            content_render::render_entry_body_fragment_with_policy(
                &entry.values,
                &effective_schema,
                false,
                entry_allow_unfiltered,
                None,
            )
        } else {
            None
        };
        match services {
            Some(svc) => {
                svc.hooks
                    .transform_classic_entry_body(
                        crate::hooks::ContentRenderHtmlRequest {
                            entry_id: entry.id,
                            type_key: &type_key,
                            version: entry.version,
                            locale: &entry_locale,
                            origin_host: &svc.origin_host,
                            content_mode: "editor",
                            allow_unfiltered: entry_allow_unfiltered,
                            bypass_cache: svc.preview_theme.is_some(),
                        },
                        hydrated_raw,
                        existing_nonce,
                        fallback_body_raw,
                        &mut view.richtext_html,
                        &mut richtext_nonces,
                        &svc.render_cache,
                    )
                    .await
            }
            None => match hydrated_raw {
                Some(_) if existing_nonce.is_some() => existing_nonce,
                Some(raw) => richtext_nonces.register_sanitized(raw).ok(),
                None => {
                    fallback_body_raw.and_then(|raw| richtext_nonces.register_sanitized(raw).ok())
                }
            },
        }
    } else {
        None
    };
    let entry_has_builder_body = builder_body_fragment.is_some();
    let default_product_section = if !entry_has_builder_body
        && type_key == "product"
        && view.product.is_some()
        && resolution.effective_source().target_key.as_deref() != Some("single:type:product")
    {
        let (related_products, reviews_opt) = {
            let mut conn = db.acquire().await?;
            let related = crate::storage::commerce::query_related_products_in_conn(
                &mut conn,
                entry.id,
                &entry_locale,
                4,
                false,
            )
            .await
            .unwrap_or_default();
            let reviews = crate::storage::commerce::load_public_reviews_for_render_in_conn(
                &mut conn, entry.id, 10, 0,
            )
            .await
            .ok()
            .flatten();
            (related, reviews)
        };
        let shop_href = services
            .and_then(|s| s.commerce_shell_config(&entry_locale))
            .map(|cfg| {
                cfg.slugs.url_for(
                    &cfg.prefix,
                    opendash_core::commerce::StorefrontSlugRole::Shop,
                )
            })
            .unwrap_or_else(|| "/shop".to_owned());
        crate::page::blocks_commerce::render_default_single_product_section_with_budget(
            &view,
            &related_products,
            reviews_opt.as_ref(),
            &entry_locale,
            &shop_href,
            &mut entry_render_budget,
        )
    } else {
        String::new()
    };
    let merged_classic_body = if !default_product_section.is_empty() {
        Some(format!(
            "{default_product_section}{}",
            classic_body_fragment.as_deref().unwrap_or("")
        ))
    } else {
        classic_body_fragment
    };
    let entry_body_html = builder_body_fragment
        .as_deref()
        .or(merged_classic_body.as_deref());
    let fallback_html = match (builder_fallback_override, entry_body) {
        (Some(rebuilt), _) => rebuilt,
        (None, Some(body)) => body.html,
        (None, None) => {
            let mut localized_schema = schema.clone();
            localized_schema.label = display_type_label.to_owned();
            content_render::render_single_with_context_for_locale(
                &localized_schema,
                &view,
                None,
                &site_ctx,
                archive_path.as_deref(),
                &breadcrumbs,
                &fmt_cfg,
                &entry_locale,
            )?
        }
    };
    entry_render_budget.locale = entry_locale.clone();
    entry_render_budget.needs_blocks_js = false;
    let mut budget = overrides::PublicCompositionBudget::with_render_budget(entry_render_budget);
    budget.render_budget.page_canonical_url = Some(public_content::format_public_canonical_url(
        pub_settings.public_origin.as_deref(),
        &canonical_path_for_seo,
    ));
    budget.render_budget.page_title = Some(entry_title_for_seo.clone());
    budget.render_budget.richtext_nonces.extend(richtext_nonces);
    let custom_opts = crate::storage::options_pages::load_active_custom_options_public(
        &db,
        Some(&entry_locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let locale_ctx = seo::build_theme_locale_context(
        &db,
        Some(&entry_locale),
        if is_home {
            seo::ThemeLocaleTarget::Home
        } else {
            seo::ThemeLocaleTarget::Entry { entry_id: entry.id }
        },
    )
    .await?;
    let inactive_search = content_render::SearchView::inactive_for_locale_ctx(&locale_ctx);
    budget.set_locale_context(active.as_ref(), &entry_locale, locale_ctx);
    let ct_value = serde_json::json!({ "key": schema.key, "label": display_type_label });
    let pagination = PaginationView::empty();
    let empty_entries = Vec::new();
    let tpl_key = resolution
        .effective_source()
        .target_key
        .unwrap_or_else(|| format!("single:type:{type_key}"));
    let body = render_resolved_public_template_html(
        &db,
        resolution,
        active.as_ref(),
        &site_ctx,
        &site_opts,
        &theme_opts,
        Some(&entry_locale),
        &fallback_html,
        Some((&type_key, &entry.slug)),
        PublicRouteContext {
            services,
            route_kind: if is_home { "home" } else { "single" },
            route_path: Some(&canonical_path_for_seo),
            resolved_locale: &entry_locale,
            locale_target: if is_home {
                seo::ThemeLocaleTarget::Home
            } else {
                seo::ThemeLocaleTarget::Entry { entry_id: entry.id }
            },
            entry_id: Some(entry.id),
            entry_type_key: Some(&type_key),
            entry_schema: Some(&effective_schema),
            entry_body_html,
            entry_has_builder_body,
            custom_options: &custom_opts,
            breadcrumbs: &breadcrumbs,
            pagination: &pagination,
            archive_url: archive_path.as_deref(),
            previous_url: None,
            next_url: None,
            entries: &empty_entries,
            taxonomy: None,
            term: None,
            term_schema: None,
            term_summary: None,
            active_filter_term_id: None,
            content_type: Some(&ct_value),
            archive_type: Some(content_render::ArchiveTypeSummary {
                key: schema.key.clone(),
                label: display_type_label.to_owned(),
                description: schema.description.clone(),
            }),
            entry: Some(&view),
            list_pages: Some(&list_pages),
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
    let (header, footer, shell_has_form): (Option<String>, Option<String>, bool) =
        (None, None, false);
    let seo_view = if is_home {
        seo::build_home_seo_view_for_locale(&db, Some(&entry_locale), &canonical_path_for_seo, true)
            .await?
    } else {
        seo::build_entry_seo_view_for_locale(
            &db,
            entry_id_for_seo,
            &entry_title_for_seo,
            Some(&entry_locale),
            &canonical_path_for_seo,
        )
        .await?
    };
    let type_class = format!("od-type-{type_key}");
    let body_classes: &[&str] = if is_home {
        &["od-route-home"]
    } else {
        &["od-route-single", &type_class]
    };
    let route_condition = if is_home {
        EnqueueCondition::Home
    } else if type_key == "page" {
        EnqueueCondition::Page
    } else {
        EnqueueCondition::Single
    };
    let mut enqueued = enqueued_for_route(active.as_ref(), route_condition);
    super::apply_design_tokens_override(&mut enqueued, active.as_ref(), &site_opts);
    let canonical_query = crate::cache::canonicalize_public_query(raw_query, QueryScope::Single);
    let composed = content_render::compose_document_with_seo_with_assets(
        header.as_deref(),
        &body.html,
        footer.as_deref(),
        &seo_view,
        body_classes,
        &enqueued,
        active.is_some(),
    )?;
    let composed = apply_public_render_hooks(
        composed,
        services,
        if is_home { "home" } else { "single" },
        &canonical_path_for_seo,
        &canonical_query,
        false,
        &entry_locale,
        &body.theme_context,
        &budget,
    )
    .await?;
    let csp_policy = crate::routes::public::resolve_services_csp_policy(&db, services).await;
    let mut resp = crate::routes::public::apply_preview_theme_response_headers(
        crate::routes::public_content::page_cache::rendered(
            services,
            content_render::finalize_document_commerce_shell(
                content_render::finalize_document_blocks_js(
                    content_render::finalize_document_richtext(
                        content_render::finalize_document_images(
                            content_render::finalize_document_icons(
                                composed,
                                &budget.render_budget.icon_nonces,
                            )?,
                            &budget.render_budget.image_nonces,
                        )?,
                        &budget.render_budget.richtext_nonces,
                    )?,
                    (entry_needs_blocks_js && body.used_entry_content)
                        || body.needs_blocks_js
                        || budget.render_budget.needs_blocks_js,
                )?,
                services
                    .and_then(|s| s.commerce_shell_config(&entry_locale))
                    .as_ref(),
            )?,
            body.has_active_contact_form || entry_has_form || shell_has_form,
            &csp_policy,
        ),
        services,
    );
    resp.extensions_mut().insert(
        crate::routes::public_content::admin_bar::PublicAdminBarContext {
            template_key: tpl_key.clone(),
            template_label: tpl_key,
            used_parts: crate::routes::public_content::admin_bar::build_parts_list(
                &budget.rendered_parts,
            ),
            entry_edit: Some((type_key, entry_id_for_seo)),
        },
    );
    Ok(resp)
}
