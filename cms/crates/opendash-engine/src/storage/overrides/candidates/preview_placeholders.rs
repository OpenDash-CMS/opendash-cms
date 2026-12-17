use super::*;

pub(in crate::storage) fn build_placeholder_preview_theme_context(
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
    site: &SiteContext<'_>,
    site_options: &BTreeMap<String, serde_json::Value>,
    options: &BTreeMap<String, serde_json::Value>,
    custom_options: &BTreeMap<String, serde_json::Value>,
    menus: &BTreeMap<String, menu::MenuViewModel>,
    preview_locale: &str,
) -> ApiResult<serde_json::Value> {
    use TemplateCandidateKind as K;
    let route_kind = route_kind_for_candidate(target.kind);
    let theme_assets = active.map(ActiveTheme::asset_url_map).unwrap_or_default();
    let sample_entries = if target.kind == K::Search {
        content_render::SearchView::preview_sample_entries(preview_locale)
    } else {
        Vec::new()
    };
    let pagination = PaginationView::empty();

    let archive_url: Option<&str> = match target.kind {
        K::Single | K::SingleCustom | K::Singular | K::Index | K::Archive => Some("/posts"),
        K::Page | K::PageLayout | K::Taxonomy | K::NotFound | K::Search | K::Part => None,
    };

    let placeholder_entry = matches!(
        target.kind,
        K::Page | K::PageLayout | K::Single | K::SingleCustom | K::Singular | K::Index
    )
    .then(|| {
        let ct_key = target.content_type.as_deref().unwrap_or(
            if matches!(target.kind, K::Page | K::PageLayout) {
                "page"
            } else {
                "post"
            },
        );
        build_placeholder_preview_entry(ct_key)
    });

    let ct_value: Option<serde_json::Value> = if matches!(
        target.kind,
        K::Page | K::PageLayout | K::Single | K::SingleCustom | K::Singular | K::Index
    ) {
        let is_page = matches!(target.kind, K::Page | K::PageLayout);
        let ct_key =
            target
                .content_type
                .as_deref()
                .unwrap_or(if is_page { "page" } else { "post" });
        let raw_label = default_core_type_label(ct_key);
        let label =
            content_render::localized_core_content_type_label(ct_key, raw_label, preview_locale);
        Some(serde_json::json!({ "key": ct_key, "label": label }))
    } else if target.kind == K::Archive {
        let ct_key = target.content_type.as_deref().unwrap_or("post");
        let raw_label = default_core_type_label(ct_key);
        let label =
            content_render::localized_core_content_type_label(ct_key, raw_label, preview_locale);
        Some(serde_json::json!({ "key": ct_key, "label": label }))
    } else {
        None
    };

    let taxonomy_value: Option<serde_json::Value> = if target.kind == K::Taxonomy {
        let tax_key = target.taxonomy.as_deref().unwrap_or("category");
        Some(serde_json::json!({
            "key": tax_key,
            "id": 0,
            "slug": "sample-term",
            "name": "Sample Category",
        }))
    } else {
        None
    };

    let placeholder_term =
        (target.kind == K::Taxonomy).then(|| content_render::PublicTermDetailView {
            id: 0,
            kind: target.taxonomy.as_deref().unwrap_or("category").to_owned(),
            name: "Sample Category".to_owned(),
            slug: "sample-term".to_owned(),
            description: String::new(),
            sort_order: 0,
            url: Some("/".to_owned()),
            featured_image: None,
            fields: BTreeMap::new(),
        });

    let home_label = content_render::core_l10n(preview_locale).home_label;
    let breadcrumbs = match target.kind {
        K::Index => content_render::home_breadcrumbs(
            home_label.as_ref(),
            Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
        ),
        K::Archive => {
            let ct_key = target.content_type.as_deref().unwrap_or("post");
            let raw_ct_label = default_core_type_label(ct_key);
            let ct_label = content_render::localized_core_content_type_label(
                ct_key,
                raw_ct_label,
                preview_locale,
            );
            content_render::archive_breadcrumbs(
                home_label.as_ref(),
                Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
                ct_label,
                archive_url.map(str::to_owned),
            )
        }
        K::Taxonomy => content_render::taxonomy_breadcrumbs(
            home_label.as_ref(),
            Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
            Vec::new(),
            "Sample Category",
            None,
        ),
        K::NotFound => content_render::not_found_breadcrumbs(
            home_label.as_ref(),
            Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
            content_render::DEFAULT_BREADCRUMB_NOT_FOUND_LABEL,
        ),
        K::Search => content_render::search_breadcrumbs(
            home_label.as_ref(),
            Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
            content_render::core_l10n(preview_locale)
                .search_title
                .as_ref(),
        ),
        K::Part => Vec::new(),
        _ => {
            let is_page = matches!(target.kind, K::Page | K::PageLayout);
            let ct_key =
                target
                    .content_type
                    .as_deref()
                    .unwrap_or(if is_page { "page" } else { "post" });
            let raw_ct_label = default_core_type_label(ct_key);
            let ct_label = content_render::localized_core_content_type_label(
                ct_key,
                raw_ct_label,
                preview_locale,
            );
            content_render::single_breadcrumbs(
                home_label.as_ref(),
                Some(content_render::DEFAULT_BREADCRUMB_HOME_URL),
                ct_key,
                ct_label,
                archive_url.is_some(),
                archive_url.map(str::to_owned),
                None,
                placeholder_entry
                    .as_ref()
                    .map(|e| e.title.as_str())
                    .unwrap_or("Preview Content"),
                placeholder_entry.as_ref().and_then(|e| e.url.clone()),
            )
        }
    };

    let search = if target.kind == K::Search {
        content_render::SearchView::preview_sample("/", preview_locale)
    } else {
        content_render::SearchView::inactive("/")
    };

    content_render::build_public_theme_context(PublicThemeContextInput {
        site,
        site_options,
        options,
        custom_options,
        theme_assets: &theme_assets,
        menus,
        route_kind,
        route_path: None,
        breadcrumbs: &breadcrumbs,
        pagination: &pagination,
        archive_url,
        previous_url: None,
        next_url: None,
        entries: &sample_entries,
        related_entries: &sample_entries[..0],
        recent_posts: &sample_entries[..0],
        taxonomy: taxonomy_value.as_ref(),
        taxonomies: None,
        term: placeholder_term.as_ref(),
        content_type: ct_value.as_ref(),
        entry: placeholder_entry.as_ref(),
        search: &search,
    })
}

pub(in crate::storage) async fn resolve_preview_entry(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    sample: Option<&TemplatePreviewEntry>,
    active: Option<&ActiveTheme>,
    preview_locale: &str,
    actor_role: FieldRole,
) -> ApiResult<Option<(entries::ContentEntryRecord, EffectiveContentSchema)>> {
    use TemplateCandidateKind as K;
    let selected = if let Some(sample) = sample {
        if sample.entry_id <= 0 || !valid_content_type_key(&sample.type_key) {
            return Err(ApiError::bad_request("Invalid preview entry."));
        }
        Some((sample.type_key.clone(), sample.entry_id))
    } else if target.kind == K::Single {
        match (&target.content_type, target.entry_id, &target.selector_slug) {
            (Some(t), Some(id), _) => Some((t.clone(), id)),
            (Some(t), None, Some(slug)) => {
                let id: i64 = sqlx::query_scalar(
                    "SELECT id FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NULL",
                )
                .bind(t)
                .bind(slug)
                .bind(preview_locale)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or_else(|| ApiError::not_found("Preview entry not found."))?;
                Some((t.clone(), id))
            }
            _ => None,
        }
    } else {
        None
    };
    let selected = if selected.is_none()
        && matches!(
            target.kind,
            K::Single | K::SingleCustom | K::Singular | K::Page | K::PageLayout
        ) {
        let type_key = target.content_type.as_deref().unwrap_or(
            if matches!(target.kind, K::Page | K::PageLayout) {
                "page"
            } else {
                "post"
            },
        );
        let id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key=? AND locale=? AND trashed_at IS NULL AND publication_status='published' ORDER BY COALESCE(published_at, created_at) DESC, id DESC LIMIT 1"
        ).bind(type_key).bind(preview_locale).fetch_optional(&mut **tx).await?;
        id.map(|id| (type_key.to_owned(), id))
    } else {
        selected
    };
    let Some((type_key, id)) = selected else {
        return Ok(None);
    };
    if type_key == "pattern" {
        return Err(ApiError::not_found("Preview entry not found."));
    }
    let valid = match target.kind {
        K::Page | K::PageLayout => type_key == "page",
        K::Single => {
            type_key != "page"
                && target.content_type.as_ref().is_none_or(|t| t == &type_key)
                && target.entry_id.is_none_or(|target_id| target_id == id)
        }
        K::SingleCustom => {
            type_key != "page"
                && active
                    .and_then(|a| {
                        a.manifest.templates.iter().find(|d| {
                            d.kind == K::SingleCustom && d.custom_key == target.custom_key
                        })
                    })
                    .is_none_or(|d| d.allowed_types.contains(&type_key))
        }
        K::Singular => type_key != "page",
        K::Index => true,
        _ => false,
    };
    if !valid {
        return Err(ApiError::bad_request(
            "Preview entry does not match template target.",
        ));
    }
    let mut entry = entries::get_entry_in_tx(tx, &type_key, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Preview entry not found."))?;
    if entry.locale != preview_locale {
        return Err(ApiError::bad_request(
            "Bài viết xem trước không khớp ngôn ngữ đang chọn.",
        ));
    }
    if target.kind == K::Single
        && target
            .selector_slug
            .as_ref()
            .is_some_and(|s| s != &entry.slug)
    {
        return Err(ApiError::bad_request(
            "Preview entry slug does not match template target.",
        ));
    }
    let schema = content::load_effective_content_schema_in_tx(tx, &type_key)
        .await?
        .filter(|s| {
            s.base.status == ProviderStatus::Active
                && s.base.declaration_state == DeclarationState::Declared
        })
        .ok_or_else(|| ApiError::not_found("Preview entry type not available."))?;
    entries::filter_entry_values_for_role(&mut entry, &schema, actor_role);
    Ok(Some((entry, schema)))
}

pub async fn inspect_public_surfaces_and_precompile(
    db: &SqlitePool,
    resolution: &TemplateResolution,
    active: Option<&ActiveTheme>,
    url_policy: &template_sec::ThemeUrlPolicy,
) -> ApiResult<PublicSurfaceInspection> {
    let mut tx = db.begin().await?;
    let mut schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut *tx).await?;
    overlay_preview_theme_catalog(&mut schemas, active);
    let precompiled_body = None;
    let mut precompiled_shell = PrecompiledPublicShell::default();
    let mut acc = SurfaceScanAcc::default();

    let body_canvas_layout = match resolution {
        TemplateResolution::DbOverride(record) => {
            let stack = vec![record.canonical_target_key.clone()];
            inspect_db_document_surfaces_in_tx(
                &mut tx,
                &record.document,
                0,
                &stack,
                active,
                url_policy,
                &schemas,
                &mut acc,
            )
            .await?;
            is_canvas_target(active, &record.target)
        }
        TemplateResolution::ActiveTheme { target_key, html }
        | TemplateResolution::CorePageLayout { target_key, html } => {
            inspect_theme_root_in_tx(
                &mut tx, target_key, html, active, url_policy, &schemas, &mut acc,
            )
            .await?;
            is_canvas_resolved_key(active, target_key)
        }
        TemplateResolution::PluginFallback { .. } | TemplateResolution::CoreFallback => {
            acc.loop_projection = opendash_core::builder::LoopProjection::all();
            false
        }
    };

    let mut shell_part_present = false;
    if !body_canvas_layout
        && !resolution.is_theme_or_core_root()
        && !matches!(resolution, TemplateResolution::PluginFallback { .. })
    {
        let part_url_policy = url_policy.without_cpt_entry_fields();
        let (has_header, compiled_header) = inspect_part_slot_in_tx(
            &mut tx,
            "header",
            0,
            &[],
            active,
            &part_url_policy,
            &schemas,
            &mut acc,
        )
        .await?;
        let (has_footer, compiled_footer) = inspect_part_slot_in_tx(
            &mut tx,
            "footer",
            0,
            &[],
            active,
            &part_url_policy,
            &schemas,
            &mut acc,
        )
        .await?;
        shell_part_present = has_header || has_footer;
        precompiled_shell.header = compiled_header;
        precompiled_shell.footer = compiled_footer;
    }

    tx.commit().await?;
    let has_shell_or_theme =
        !matches!(resolution, TemplateResolution::CoreFallback) || shell_part_present;
    Ok(acc.into_inspection(precompiled_body, precompiled_shell, has_shell_or_theme))
}

pub(in crate::storage) fn entry_content_rule_for_target(
    kind: TemplateCandidateKind,
) -> EntryContentRule {
    use TemplateCandidateKind as K;
    match kind {
        K::Single | K::SingleCustom | K::Singular | K::Page | K::PageLayout => {
            EntryContentRule::RequiredOrEntryBlock
        }
        K::Index => EntryContentRule::Forbidden,
        K::Archive | K::Taxonomy | K::NotFound | K::Search | K::Part => EntryContentRule::Forbidden,
    }
}

fn default_core_type_label(type_key: &str) -> &str {
    match type_key {
        "page" => "Pages",
        "post" => "Posts",
        "product" => "Products",
        other => other,
    }
}

#[cfg(test)]
mod placeholder_label_tests {
    use super::default_core_type_label;
    use crate::content_render::localized_core_content_type_label;

    #[test]
    fn placeholder_labels_localize_product_alongside_post_and_page() {
        assert_eq!(
            localized_core_content_type_label("product", default_core_type_label("product"), "vi"),
            "Sản phẩm"
        );
        assert_eq!(
            localized_core_content_type_label("product", default_core_type_label("product"), "en"),
            "Products"
        );
        assert_eq!(
            localized_core_content_type_label("post", default_core_type_label("post"), "vi"),
            "Bài viết"
        );
        assert_eq!(
            localized_core_content_type_label("page", default_core_type_label("page"), "vi"),
            "Trang"
        );
    }
}
