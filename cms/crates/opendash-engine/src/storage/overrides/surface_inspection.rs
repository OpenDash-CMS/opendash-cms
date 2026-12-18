use super::*;

pub struct PublicSurfaceInspection {
    pub precompiled_body: Option<Arc<template_sec::CompiledTemplateComposition>>,
    pub precompiled_shell: PrecompiledPublicShell,
    pub uses_related_entries: bool,
    pub uses_recent_posts: bool,
    pub uses_taxonomies: bool,
    pub uses_adjacent_global: bool,
    pub uses_adjacent_same_taxonomy: bool,
    pub related_limit: usize,
    pub requested_menu_slots: BTreeSet<String>,
    pub requested_menu_keys: BTreeSet<String>,
    pub archive_filter_requests: BTreeSet<crate::content_render::ArchiveTaxonomyFilterRequest>,
    pub loop_projection: opendash_core::builder::LoopProjection,
    pub has_shell_or_theme: bool,
}

#[derive(Default)]
pub(in crate::storage) struct SurfaceScanAcc {
    pub uses_related_entries: bool,
    pub uses_recent_posts: bool,
    pub uses_taxonomies: bool,
    pub uses_adjacent_global: bool,
    pub uses_adjacent_same_taxonomy: bool,
    pub related_limit: usize,
    pub requested_menu_slots: BTreeSet<String>,
    pub requested_menu_keys: BTreeSet<String>,
    pub archive_filter_requests: BTreeSet<crate::content_render::ArchiveTaxonomyFilterRequest>,
    pub loop_projection: opendash_core::builder::LoopProjection,
    pub inspected_parts: BTreeMap<String, Option<Arc<template_sec::CompiledTemplateComposition>>>,
    pub part_expansions: usize,
}

impl SurfaceScanAcc {
    pub(in crate::storage) fn merge_preview_surface(&mut self, other: Self) {
        self.uses_related_entries |= other.uses_related_entries;
        self.uses_recent_posts |= other.uses_recent_posts;
        self.uses_taxonomies |= other.uses_taxonomies;
        self.uses_adjacent_global |= other.uses_adjacent_global;
        self.uses_adjacent_same_taxonomy |= other.uses_adjacent_same_taxonomy;
        self.related_limit = self.related_limit.max(other.related_limit);
        self.requested_menu_slots.extend(other.requested_menu_slots);
        self.requested_menu_keys.extend(other.requested_menu_keys);
        self.archive_filter_requests
            .extend(other.archive_filter_requests);
        self.merge_loop_projection(&other.loop_projection);
    }

    pub(in crate::storage) fn merge_theme_source_requirements(&mut self, source: &str) {
        let related = source.contains("related_entries");
        self.uses_related_entries |= related;
        self.uses_recent_posts |= source.contains("recent_posts");
        self.uses_taxonomies |= source.contains("taxonomies");
        if related {
            // Match the existing HTML composition query default in public and preview.
            self.related_limit = self.related_limit.max(6);
        }
    }

    pub(in crate::storage) fn merge_loop_projection(
        &mut self,
        other: &opendash_core::builder::LoopProjection,
    ) {
        self.loop_projection.needs_cover |= other.needs_cover;
        self.loop_projection.needs_excerpt |= other.needs_excerpt;
        self.loop_projection.needs_terms |= other.needs_terms;
        self.loop_projection.needs_primary_category |= other.needs_primary_category;
        self.loop_projection.needs_reading_time |= other.needs_reading_time;
        self.loop_projection.needs_all_fields |= other.needs_all_fields;
        self.loop_projection
            .custom_field_keys
            .extend(other.custom_field_keys.iter().cloned());
    }

    pub(in crate::storage) fn into_inspection(
        self,
        precompiled_body: Option<Arc<template_sec::CompiledTemplateComposition>>,
        precompiled_shell: PrecompiledPublicShell,
        has_shell_or_theme: bool,
    ) -> PublicSurfaceInspection {
        PublicSurfaceInspection {
            precompiled_body,
            precompiled_shell,
            uses_related_entries: self.uses_related_entries,
            uses_recent_posts: self.uses_recent_posts,
            uses_taxonomies: self.uses_taxonomies,
            uses_adjacent_global: self.uses_adjacent_global,
            uses_adjacent_same_taxonomy: self.uses_adjacent_same_taxonomy,
            related_limit: self.related_limit,
            requested_menu_slots: self.requested_menu_slots,
            requested_menu_keys: self.requested_menu_keys,
            archive_filter_requests: self.archive_filter_requests,
            loop_projection: self.loop_projection,
            has_shell_or_theme,
        }
    }
}

fn scan_builder_nodes_template_requirements(
    nodes: &[opendash_core::builder::BlockNode],
    acc: &mut SurfaceScanAcc,
) {
    for node in nodes {
        match node.block_id.as_str() {
            "core/entry-nav" => {
                let same_tax = node
                    .props
                    .get("same_taxonomy")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                if same_tax {
                    acc.uses_adjacent_same_taxonomy = true;
                } else {
                    acc.uses_adjacent_global = true;
                }
            }
            "core/entry-related" => {
                acc.uses_related_entries = true;
                let limit = node
                    .props
                    .get("limit")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(4)
                    .clamp(2, 8) as usize;
                acc.related_limit = acc.related_limit.max(limit);
            }
            "core/archive-loop" => {
                if node
                    .props
                    .get("show_taxonomy_filter")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false)
                {
                    let tax_override = node
                        .props
                        .get("filter_taxonomy")
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    let hide_empty = node
                        .props
                        .get("filter_hide_empty")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(true);
                    acc.archive_filter_requests.insert(
                        crate::content_render::ArchiveTaxonomyFilterRequest {
                            taxonomy_override: tax_override,
                            hide_empty,
                        },
                    );
                }
            }
            "core/menu" => {
                let mode = node
                    .props
                    .get("source_mode")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("slot");
                if mode == "menu" {
                    if let Some(key) = node
                        .props
                        .get("menu_key")
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|k| !k.is_empty())
                    {
                        acc.requested_menu_keys.insert(key.to_owned());
                    }
                } else if let Some(slot) = node
                    .props
                    .get("slot_key")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    acc.requested_menu_slots.insert(slot.to_owned());
                }
            }
            _ => {}
        }
        scan_builder_nodes_template_requirements(&node.children, acc);
    }
}

pub(in crate::storage) fn inspect_document_template_requirements(
    doc: &BuilderDocument,
    acc: &mut SurfaceScanAcc,
) {
    scan_builder_nodes_template_requirements(&doc.blocks, acc);
    let lp = opendash_core::builder::inspect_loop_projection(doc);
    acc.merge_loop_projection(&lp);
}

pub(in crate::storage) async fn inspect_theme_root_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target_key: &str,
    source: &str,
    active: Option<&ActiveTheme>,
    url_policy: &template_sec::ThemeUrlPolicy,
    schemas: &opendash_core::registry::RegistryCatalog<
        opendash_core::block_schema::RegisteredBlockSchema,
    >,
    acc: &mut SurfaceScanAcc,
) -> ApiResult<()> {
    let target = target_from_key(target_key)?;
    if target.kind == TemplateCandidateKind::Part {
        inspect_part_slot_in_tx(
            tx,
            target.part_key.as_deref().unwrap_or(""),
            0,
            &[],
            active,
            url_policy,
            schemas,
            acc,
        )
        .await?;
        return Ok(());
    }
    let parsed = crate::theme::parse_optional_layout_region_preserving_inactive(
        source,
        schemas,
        &crate::theme::builder_context_for_target(&target),
    )
    .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let stack = vec![target_key.to_owned()];
    let raw_for_shell = if let Some(ref parsed) = parsed {
        let override_row =
            get_typed_override_for_theme_on_connection(&mut **tx, target_key, active).await?;
        let doc = override_row
            .as_ref()
            .map(|r| &r.document)
            .unwrap_or(&parsed.document);
        let (_, slots, entry_blocks) = document_slot_scan_with_schemas(doc, schemas)?;
        validate_content_slots(&target, slots, entry_blocks)?;
        inspect_db_document_surfaces_in_tx(tx, doc, 0, &stack, active, url_policy, schemas, acc)
            .await?;
        parsed.compiled_source.as_str()
    } else {
        source
    };
    // Source-only traversal removes the main boundary, whose typed slot was
    // already inspected above, and follows only explicitly authored parts.
    inspect_theme_root_parts_in_tx(
        tx,
        target_key,
        raw_for_shell,
        &stack,
        active,
        url_policy,
        schemas,
        acc,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn inspect_theme_root_parts_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target_key: &str,
    raw_for_shell: &str,
    stack: &[String],
    active: Option<&ActiveTheme>,
    url_policy: &template_sec::ThemeUrlPolicy,
    schemas: &opendash_core::registry::RegistryCatalog<
        opendash_core::block_schema::RegisteredBlockSchema,
    >,
    acc: &mut SurfaceScanAcc,
) -> ApiResult<()> {
    let shell = crate::document::prepare_full_document_source_for_template(raw_for_shell)
        .map_err(ApiError::bad_request)?
        .replace("{{ od_content() }}", "");
    let empty_loader = BTreeMap::new();
    let loader_templates = active.map_or(&empty_loader, |a| &a.loader_templates);
    for key in template_sec::preview_template_part_keys_with_loader(
        target_key,
        &shell,
        loader_templates,
        url_policy,
    )
    .map_err(ApiError::bad_request)?
    {
        inspect_part_slot_in_tx(tx, &key, 1, stack, active, url_policy, schemas, acc).await?;
    }
    acc.merge_theme_source_requirements(&shell);
    // Authored HTML can read arbitrary entry fields/projections through loop
    // aliases outside the native region. Keep its conservative batch hydration,
    // as for ordinary HTML parts, rather than relying only on native-node usage.
    acc.loop_projection = opendash_core::builder::LoopProjection::all();
    Ok(())
}

pub(in crate::storage) async fn resolve_scanned_menu_keys_in_tx(
    conn: &mut sqlx::SqliteConnection,
    acc: &SurfaceScanAcc,
    route_path: Option<&str>,
    locale: &str,
    existing_slot_count: usize,
) -> ApiResult<BTreeMap<String, crate::storage::menu::MenuViewModel>> {
    if acc.requested_menu_keys.is_empty() {
        return Ok(BTreeMap::new());
    }
    let keys: Vec<String> = acc.requested_menu_keys.iter().cloned().collect();
    crate::storage::menu::resolve_menus_by_keys_for_path_in_tx(
        conn,
        &keys,
        route_path,
        Some(locale),
        existing_slot_count,
    )
    .await
}

pub async fn resolve_theme_root_menus_by_key_for_path(
    db: &SqlitePool,
    target_key: &str,
    source: &str,
    active: Option<&ActiveTheme>,
    route_path: Option<&str>,
    locale: Option<&str>,
    existing_slot_count: usize,
) -> ApiResult<BTreeMap<String, crate::storage::menu::MenuViewModel>> {
    if active.is_none() {
        return Ok(BTreeMap::new());
    }
    let mut tx = db.begin().await?;
    let effective_locale = settings::resolve_requested_locale_in_conn(&mut tx, locale).await?;
    let url_policy =
        active_theme_url_policy_in_conn(&mut tx, active, Some(target_key), None, None).await?;
    let mut schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut *tx).await?;
    overlay_preview_theme_catalog(&mut schemas, active);
    let mut acc = SurfaceScanAcc::default();
    inspect_theme_root_in_tx(
        &mut tx,
        target_key,
        source,
        active,
        &url_policy,
        &schemas,
        &mut acc,
    )
    .await?;
    let out = resolve_scanned_menu_keys_in_tx(
        &mut tx,
        &acc,
        route_path,
        &effective_locale,
        existing_slot_count,
    )
    .await?;
    tx.commit().await?;
    Ok(out)
}

#[cfg(test)]
#[test]
fn html_collections_keep_the_same_related_limit_across_render_surfaces() {
    let mut scan = SurfaceScanAcc::default();
    scan.merge_theme_source_requirements(
        "{% for entry in related_entries %}{{ entry.title }}{% endfor %}",
    );
    assert!(scan.uses_related_entries);
    assert_eq!(scan.related_limit, 6);
    scan.related_limit = 8;
    scan.merge_theme_source_requirements("related_entries recent_posts taxonomies");
    assert_eq!(scan.related_limit, 8);
    assert!(scan.uses_recent_posts && scan.uses_taxonomies);
}
