use super::*;

pub(in crate::storage) fn push_studio_target_item(
    items: &mut Vec<StudioTargetItem>,
    seen: &mut BTreeSet<String>,
    overrides_map: &BTreeMap<String, &TemplateOverrideRecord>,
    active: Option<&ActiveTheme>,
    target: TemplateCandidate,
    label: String,
    group: &'static str,
) -> ApiResult<()> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    if !seen.insert(key.clone()) {
        return Ok(());
    }
    let effective = effective_layout_source_for_candidate(&target, &key, active);
    let has_theme_source = effective.is_some_and(|(_, from_theme)| from_theme);
    let existing = overrides_map.get(&key).copied();
    let effective_source = if let Some(record) = existing {
        TemplateResolution::DbOverride(record.clone()).effective_source()
    } else if has_theme_source {
        TemplateResolution::ActiveTheme {
            target_key: key.clone(),
            html: String::new(),
        }
        .effective_source()
    } else if effective.is_some() {
        TemplateResolution::CorePageLayout {
            target_key: key.clone(),
            html: String::new(),
        }
        .effective_source()
    } else {
        TemplateResolution::CoreFallback.effective_source()
    };
    let entry_content_rule = entry_content_rule_for_target(target.kind);
    let editor_kind = if existing.is_some()
        || target.kind != TemplateCandidateKind::Part
        || active.is_some_and(|a| {
            target
                .part_key
                .as_deref()
                .is_some_and(|k| crate::theme::is_builder_part(a, k))
        }) {
        "builder"
    } else {
        "html"
    };
    let part_editor = active
        .and_then(|a| {
            target
                .part_key
                .as_ref()
                .and_then(|key| a.manifest.part_editor.get(key))
        })
        .cloned();
    items.push(StudioTargetItem {
        canonical_target_key: key,
        label,
        group,
        target,
        override_id: existing.map(|r| r.id),
        version: existing.map(|r| r.version),
        effective_source,
        entry_content_rule,
        has_theme_source,
        editor_kind,
        part_editor,
        inherited_target_key: None,
    });
    Ok(())
}

pub async fn list_studio_targets(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<StudioTargetsResponse> {
    use TemplateCandidateKind as K;
    let mut tx = db.begin().await?;
    let active = theme::load_render_theme_in_conn(&mut tx, themes_root).await?;
    let selected_scope = active_theme_scope_in_conn(&mut tx).await?;
    let overrides_list = list_overrides_in_conn(&mut tx).await?;
    let commerce_enabled = settings::is_commerce_enabled_in_conn(&mut tx).await?;
    tx.commit().await?;
    let overrides_map: BTreeMap<String, &TemplateOverrideRecord> = overrides_list
        .iter()
        .map(|row| (row.canonical_target_key.clone(), row))
        .collect();
    let content_types = content::list_content_types_with_meta(db).await?;
    let non_core_product_archive = content_types.iter().any(|ct| {
        ct.base.status == ProviderStatus::Active
            && ct.base.declaration_state == DeclarationState::Declared
            && ct.base.owner != opendash_core::registry::ResourceOwner::Core
            && ct.base.descriptor.key == "product"
            && ct.base.descriptor.settings.public
            && ct.base.descriptor.settings.has_archive
    });

    let mut items = Vec::new();
    let mut seen = BTreeSet::new();

    for (part_key, label) in [("header", "Header"), ("footer", "Footer")] {
        let mut target = candidate(K::Part);
        target.part_key = Some(part_key.to_owned());
        push_studio_target_item(
            &mut items,
            &mut seen,
            &overrides_map,
            active.as_ref(),
            target,
            label.to_owned(),
            "parts",
        )?;
    }
    if let Some(ref theme) = active {
        for part_key in theme.manifest.parts.keys() {
            if part_key == "header" || part_key == "footer" {
                continue;
            }
            let mut target = candidate(K::Part);
            target.part_key = Some(part_key.clone());
            push_studio_target_item(
                &mut items,
                &mut seen,
                &overrides_map,
                active.as_ref(),
                target,
                format!("Part: {part_key}"),
                "parts",
            )?;
        }
    }

    for (kind, label) in [
        (K::Page, "Default Page"),
        (K::Single, "Single Post"),
        (K::Archive, "Archive"),
        (K::Taxonomy, "Taxonomy"),
        (K::Search, "Search"),
        (K::NotFound, "Not Found (404)"),
        (K::Index, "Fallback Index"),
    ] {
        push_studio_target_item(
            &mut items,
            &mut seen,
            &overrides_map,
            active.as_ref(),
            candidate(kind),
            label.to_owned(),
            "core",
        )?;
    }

    for ct in content_types {
        if ct.base.status != ProviderStatus::Active
            || ct.base.declaration_state != DeclarationState::Declared
        {
            continue;
        }
        let d = &ct.base.descriptor;
        if d.key == "pattern" || d.key == "section" || d.key == "page" || !d.settings.public {
            continue;
        }
        let mut single_target = candidate(K::Single);
        single_target.content_type = Some(d.key.clone());
        push_studio_target_item(
            &mut items,
            &mut seen,
            &overrides_map,
            active.as_ref(),
            single_target,
            format!("Single: {}", d.label),
            "content_types",
        )?;
        let is_commerce_shop_ct = commerce_enabled
            && d.key == "product"
            && ct.base.owner == opendash_core::registry::ResourceOwner::Core;
        if d.settings.has_archive || is_commerce_shop_ct {
            let mut archive_target = candidate(K::Archive);
            archive_target.content_type = Some(d.key.clone());
            let archive_label = if is_commerce_shop_ct {
                "Shop".to_owned()
            } else {
                format!("Archive: {}", d.label)
            };
            push_studio_target_item(
                &mut items,
                &mut seen,
                &overrides_map,
                active.as_ref(),
                archive_target,
                archive_label,
                "content_types",
            )?;
        }
    }

    let public_taxonomies: Vec<(String, String)> = sqlx::query_as(
        "SELECT key, label
           FROM taxonomy_definitions
          WHERE public = 1
            AND provider_status = 'active'
            AND declaration_state = 'declared'
          ORDER BY key ASC",
    )
    .fetch_all(db)
    .await?;
    for (tax_key, tax_label) in public_taxonomies {
        if !commerce_enabled && matches!(tax_key.as_str(), "product_cat" | "product_tag") {
            continue;
        }
        let mut tax_target = candidate(K::Taxonomy);
        tax_target.taxonomy = Some(tax_key);
        push_studio_target_item(
            &mut items,
            &mut seen,
            &overrides_map,
            active.as_ref(),
            tax_target,
            format!("Taxonomy: {tax_label}"),
            "taxonomies",
        )?;
    }

    if let Some(ref theme) = active {
        for layout in opendash_core::theme::merged_page_layouts(Some(&theme.manifest)) {
            let mut target = candidate(K::PageLayout);
            target.layout_key = Some(layout.key);
            push_studio_target_item(
                &mut items,
                &mut seen,
                &overrides_map,
                active.as_ref(),
                target,
                format!("Page layout: {}", layout.label),
                "page_layouts",
            )?;
        }
        for tpl in &theme.manifest.templates {
            // Declared slug-specific roots must be addressable before their
            // first save, just like generic and custom roots.
            let target = tpl.candidate();
            if !commerce_enabled
                && ((!non_core_product_archive && is_commerce_shop_target(&target))
                    || is_commerce_taxonomy_target(&target))
            {
                continue;
            }
            let key = tpl.canonical_key().map_err(ApiError::bad_request)?;
            let label = if commerce_enabled && is_commerce_shop_target(&target) {
                tpl.label.clone().unwrap_or_else(|| "Shop".to_owned())
            } else {
                tpl.label.clone().unwrap_or(key)
            };
            let group = match tpl.kind {
                K::SingleCustom => "custom_templates",
                K::Single | K::Archive => "content_types",
                K::Taxonomy => "taxonomies",
                _ => "core",
            };
            push_studio_target_item(
                &mut items,
                &mut seen,
                &overrides_map,
                active.as_ref(),
                target,
                label,
                group,
            )?;
        }
    }

    for row in &overrides_list {
        if !commerce_enabled
            && ((!non_core_product_archive && is_commerce_shop_target(&row.target))
                || is_commerce_taxonomy_target(&row.target))
        {
            continue;
        }
        push_studio_target_item(
            &mut items,
            &mut seen,
            &overrides_map,
            active.as_ref(),
            row.target.clone(),
            row.canonical_target_key.clone(),
            "overrides",
        )?;
    }

    let mut tx = db.begin().await?;
    for item in &mut items {
        if !item.has_theme_source && item.target.kind != K::Part {
            let chain = build_reset_candidate_chain_in_conn(&mut tx, &item.target).await?;
            let winner = resolve_template_2axis_on_connection(
                &mut tx,
                &chain,
                active.as_ref().map(|a| &a.templates),
                active.as_ref().map(|a| &a.parts),
                active.as_ref().map(|a| &a.page_layouts),
            )
            .await?
            .effective_source();
            if winner
                .target_key
                .as_ref()
                .is_some_and(|key| key != &item.canonical_target_key)
            {
                item.inherited_target_key = winner.target_key.clone();
                item.effective_source = winner;
            }
        }
    }
    Ok(StudioTargetsResponse {
        active_theme_id: (!selected_scope.is_empty()).then_some(selected_scope),
        active_theme_name: active.as_ref().map(|a| a.manifest.name.clone()),
        items,
    })
}
