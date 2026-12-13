use super::*;

fn extract_pos_id_vec(props: &BTreeMap<String, Value>, key: &str, max: usize) -> Vec<i64> {
    let mut out = Vec::new();
    let Some(arr) = props.get(key).and_then(Value::as_array) else {
        return out;
    };
    for item in arr {
        if let Some(id) = parse_positive_i64_prop(Some(item))
            && !out.contains(&id)
        {
            out.push(id);
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

fn opt_trimmed_str(props: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    props
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

async fn resolve_list_filter_bar_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    props: &BTreeMap<String, Value>,
    type_key: &str,
    active_locale: &str,
    is_preview: bool,
) -> ApiResult<Option<crate::content_render::ArchiveTaxonomyFilterBar>> {
    let tax_group = props.get("taxonomy_filter").and_then(Value::as_object);
    let show_filter = tax_group
        .and_then(|g| g.get("show_taxonomy_filter"))
        .or_else(|| props.get("show_taxonomy_filter"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !show_filter {
        return Ok(None);
    }
    let filter_taxonomy = tax_group
        .and_then(|g| g.get("filter_taxonomy"))
        .or_else(|| props.get("filter_taxonomy"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let filter_all_url = tax_group
        .and_then(|g| g.get("filter_all_url"))
        .or_else(|| props.get("filter_all_url"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let filter_hide_empty = tax_group
        .and_then(|g| g.get("filter_hide_empty"))
        .or_else(|| props.get("filter_hide_empty"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let fctx = crate::storage::public_content::ArchiveFilterQueryContext {
        locale: active_locale,
        is_preview,
        route_kind: "archive",
        content_type_key: Some(type_key),
        term_kind: None,
        active_term_id: None,
        home_url: "#",
    };
    let req = crate::content_render::ArchiveTaxonomyFilterRequest {
        taxonomy_override: filter_taxonomy,
        hide_empty: filter_hide_empty,
    };
    crate::storage::public_content::resolve_single_archive_filter_bar_in_conn(
        &mut **tx,
        &fctx,
        &req,
        filter_all_url,
        false,
    )
    .await
}

pub(super) fn collect_list_nodes_rec<'a>(
    nodes: &'a [opendash_core::builder::BlockNode],
    out: &mut Vec<&'a opendash_core::builder::BlockNode>,
) {
    for node in nodes {
        if matches!(node.block_id.as_str(), "core/list" | "core/term-list") {
            out.push(node);
        }
        collect_list_nodes_rec(&node.children, out);
    }
}

pub(super) async fn resolve_lists_in_tx_for_locale_inner(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    pages: &BTreeMap<String, i64>,
    render_locale: Option<&str>,
    is_preview: bool,
    current_entry_id: Option<i64>,
    scope: ListScope<'_>,
    mut budget: Option<&mut crate::template_sec::RenderBudget>,
) -> ApiResult<ListResults> {
    let active_locale = match render_locale {
        Some(raw) => {
            crate::storage::settings::resolve_requested_locale_in_conn(&mut **tx, Some(raw)).await?
        }
        None => crate::storage::settings::get_default_locale_code_in_conn(&mut **tx).await?,
    };
    let mut list_nodes = Vec::new();
    collect_list_nodes_rec(&document.blocks, &mut list_nodes);
    let mut results = ListResults::new();
    for node in list_nodes {
        if let Some(b) = budget.as_deref_mut() {
            b.charge_builder_list().map_err(ApiError::bad_request)?;
            b.scope_dependent_lists |= node.block_id == "core/term-list"
                || node
                    .props
                    .get("term_source")
                    .is_some_and(|s| s != "explicit");
        }
        // Defensive cap even for corrupt historical stored data.
        if results.len() >= 8 {
            return Err(ApiError::bad_request("Builder vượt giới hạn 8 list."));
        }
        if node.block_id == "core/term-list" {
            let directory = term_directory::directory(tx, &node.props, &active_locale).await?;
            results.insert(node.id.clone(), directory);
            continue;
        }
        let mut props = node.props.clone();
        opendash_core::block_schema::normalize_legacy_block_props("core/list", &mut props);

        let type_key = opt_trimmed_str(&props, "type_key").unwrap_or_else(|| "post".to_owned());
        let taxonomy_key = opt_trimmed_str(&props, "taxonomy_key");
        let source = props
            .get("term_source")
            .and_then(Value::as_str)
            .unwrap_or("explicit");
        let contextual = source != "explicit";
        let mut raw_term_ids = extract_pos_id_vec(&props, "term_ids", 24);
        if raw_term_ids.is_empty()
            && let Some(single_tid) = parse_positive_i64_prop(props.get("term_id"))
        {
            raw_term_ids.push(single_tid);
        }
        let include_descendants = props
            .get("include_descendants")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let sort = match props.get("sort").and_then(Value::as_str) {
            Some("id_asc") => PublishedListSort::IdAsc,
            Some("published_at_desc") => PublishedListSort::PublishedAtDesc,
            Some("menu_order_asc") => PublishedListSort::MenuOrderAsc,
            Some("title_asc") => PublishedListSort::TitleAsc,
            Some("title_desc") => PublishedListSort::TitleDesc,
            Some("random") => PublishedListSort::Random,
            _ => PublishedListSort::IdDesc,
        };
        let limit = props
            .get("limit")
            .and_then(Value::as_i64)
            .unwrap_or(6)
            .clamp(1, 48);
        let extra_offset = props
            .get("offset")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, 200);
        let mut exclude_ids = extract_pos_id_vec(&props, "exclude_ids", 24);
        let exclude_current = props
            .get("exclude_current")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if exclude_current
            && let Some(cur_id) = (if contextual {
                match scope {
                    ListScope::Single(id) => Some(id),
                    _ => None,
                }
            } else {
                current_entry_id
            })
            && !exclude_ids.contains(&cur_id)
        {
            exclude_ids.push(cur_id);
        }

        let hydration_opts = super::ListHydrationOptions {
            show_image: props
                .get("show_image")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            show_date: props
                .get("show_date")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            show_excerpt: props
                .get("show_excerpt")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            show_taxonomy: props
                .get("show_taxonomy")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        };
        let has_loop_item = node
            .children
            .iter()
            .any(|child| child.block_id == "core/loop-item");
        if contextual
            && (props.get("query_mode").and_then(Value::as_str) == Some("manual")
                || !raw_term_ids.is_empty()
                || props
                    .get("taxonomy_filter")
                    .is_some_and(|f| f["show_taxonomy_filter"] == true))
        {
            results.insert(node.id.clone(), ResolvedList::MissingConfig);
            continue;
        }
        let filter_bar =
            resolve_list_filter_bar_in_tx(tx, &props, &type_key, &active_locale, is_preview)
                .await?;

        if props.get("query_mode").and_then(Value::as_str) == Some("manual") {
            let rendered = super::manual_list::resolve_manual_list_with_props_in_tx(
                tx,
                node,
                &props,
                &active_locale,
                is_preview,
                hydration_opts,
                has_loop_item,
                filter_bar,
            )
            .await?;
            results.insert(node.id.clone(), rendered);
            continue;
        }

        let pagination_mode = props
            .get("pagination_mode")
            .and_then(Value::as_str)
            .unwrap_or("numbers");
        let page = if pagination_mode != "none" {
            pages
                .get(&node.id)
                .copied()
                .filter(|p| (1..=100).contains(p))
                .unwrap_or(1)
        } else {
            1
        };

        let (resolved_tax, resolved_term_ids, missing_all_translations, first_raw_tid) =
            if contextual {
                let kind = taxonomy_key.as_deref().unwrap_or_default();
                let Some(ids) = term_directory::contextual_terms(
                    tx,
                    scope,
                    source,
                    kind,
                    &type_key,
                    &active_locale,
                    include_descendants,
                )
                .await?
                else {
                    results.insert(node.id.clone(), ResolvedList::ScopeLimit);
                    continue;
                };
                if ids.is_empty() {
                    results.insert(
                        node.id.clone(),
                        ResolvedList::Page {
                            page,
                            out_of_range: page > 1,
                            items: Vec::new(),
                            has_next: false,
                            hydrated_entries: has_loop_item.then(Vec::new),
                            entry_schema: None,
                            filter_bar: None,
                        },
                    );
                    continue;
                }
                (Some(kind.to_owned()), ids, false, None)
            } else if raw_term_ids.is_empty() {
                (None, Vec::new(), false, None)
            } else {
                let Some(ref kind) = taxonomy_key else {
                    results.insert(node.id.clone(), ResolvedList::MissingConfig);
                    continue;
                };
                let mut resolved_ids = Vec::new();
                for tid in &raw_term_ids {
                    if let Some(mapped) = super::resolve_term_id_for_locale_in_conn(
                        &mut **tx,
                        *tid,
                        kind,
                        &active_locale,
                    )
                    .await?
                        && !resolved_ids.contains(&mapped)
                    {
                        resolved_ids.push(mapped);
                    }
                }
                if resolved_ids.is_empty() {
                    (Some(kind.clone()), Vec::new(), true, Some(raw_term_ids[0]))
                } else {
                    (Some(kind.clone()), resolved_ids, false, None)
                }
            };

        if missing_all_translations {
            let preflight_filters = EntryFilters {
                category_id: None,
                tag_id: None,
                taxonomy_key: resolved_tax.clone(),
                term_id: first_raw_tid,
                include_descendants,
                locale: Some(active_locale.clone()),
            };
            if crate::storage::entries::preflight_published_list_filters_in_tx(
                tx,
                &type_key,
                &preflight_filters,
            )
            .await?
            .is_err()
            {
                results.insert(node.id.clone(), ResolvedList::MissingConfig);
                continue;
            }
            results.insert(
                node.id.clone(),
                ResolvedList::Page {
                    page,
                    out_of_range: page > 1,
                    items: Vec::new(),
                    has_next: false,
                    hydrated_entries: has_loop_item.then(Vec::new),
                    entry_schema: None,
                    filter_bar,
                },
            );
            continue;
        }

        let single_legacy_tid = (resolved_term_ids.len() == 1).then(|| resolved_term_ids[0]);
        let filters = EntryFilters {
            category_id: None,
            tag_id: None,
            taxonomy_key: resolved_tax,
            term_id: single_legacy_tid,
            include_descendants: if single_legacy_tid.is_some() || !resolved_term_ids.is_empty() {
                include_descendants
            } else {
                false
            },
            locale: Some(active_locale.clone()),
        };

        let result = entries::list_published_builder_page_in_tx(
            tx,
            &type_key,
            page,
            limit,
            extra_offset,
            sort,
            &filters,
            &resolved_term_ids,
            &exclude_ids,
        )
        .await?;

        let rendered = match result {
            PublishedListResult::Page(result) => {
                let items = super::hydrate_list_items_in_tx(
                    tx,
                    &type_key,
                    &result.entries,
                    hydration_opts,
                    is_preview,
                )
                .await?;
                let (hydrated_entries, entry_schema) = if has_loop_item {
                    let projection =
                        opendash_core::builder::inspect_loop_projection_nodes(&node.children);
                    let hydrated =
                        crate::storage::public_content::hydrate_entry_views_projected_in_conn(
                            &mut **tx,
                            result.entries,
                            Some(&active_locale),
                            is_preview,
                            opendash_core::content::FieldRole::Editor,
                            None,
                            &projection,
                        )
                        .await?;
                    let schema = crate::storage::content::load_effective_content_schema_in_tx(
                        &mut **tx, &type_key,
                    )
                    .await?;
                    (Some(hydrated), schema)
                } else {
                    (None, None)
                };
                ResolvedList::Page {
                    page,
                    out_of_range: page > 1 && items.is_empty(),
                    items,
                    has_next: result.has_next,
                    hydrated_entries,
                    entry_schema,
                    filter_bar,
                }
            }
            PublishedListResult::MissingConfig(_) => ResolvedList::MissingConfig,
        };
        results.insert(node.id.clone(), rendered);
    }
    Ok(results)
}
