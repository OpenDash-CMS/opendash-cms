use super::*;

fn collect_manual_list_entry_ids_rec(
    nodes: &[opendash_core::builder::BlockNode],
    out: &mut BTreeSet<i64>,
) {
    for node in nodes {
        if node.block_id == "core/list"
            && node.props.get("query_mode").and_then(Value::as_str) == Some("manual")
            && let Some(items) = node
                .props
                .get("include_ids")
                .or_else(|| node.props.get("entry_ids"))
                .and_then(Value::as_array)
        {
            for item in items.iter().take(24) {
                if let Some(id) = parse_positive_i64_prop(Some(item)) {
                    out.insert(id);
                }
            }
        }
        collect_manual_list_entry_ids_rec(&node.children, out);
    }
}

pub(crate) async fn hydrate_render_context_for_documents_in_conn(
    conn: &mut SqliteConnection,
    state: &mut BuilderRenderContext,
    docs: &[&BuilderDocument],
    is_preview: bool,
) -> ApiResult<()> {
    let mut media_ids = BTreeSet::new();
    let mut entry_ids = BTreeSet::new();
    let mut term_ids = BTreeSet::new();
    let mut manual_entry_ids = BTreeSet::new();
    for doc in docs {
        collect_builder_document_media_ids(
            doc,
            &state.declared_blocks,
            &mut media_ids,
            &mut entry_ids,
            &mut term_ids,
        );
        collect_manual_list_entry_ids_rec(&doc.blocks, &mut manual_entry_ids);
    }

    if !manual_entry_ids.is_empty() {
        let ids_vec: Vec<i64> = manual_entry_ids.into_iter().collect();
        let ids_json = serde_json::to_string(&ids_vec)?;
        let cpts: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT e.content_type_key
               FROM content_entries e
               JOIN content_types t ON t.key = e.content_type_key
              WHERE e.id IN (SELECT CAST(value AS INTEGER) FROM json_each(?))
                AND e.trashed_at IS NULL
                AND e.publication_status = 'published'
                AND e.content_type_key NOT IN ('pattern', 'section')
                AND t.provider_status = 'active'
                AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1",
        )
        .bind(ids_json)
        .fetch_all(&mut *conn)
        .await?;
        for type_key in cpts {
            if !state.content_schemas.contains_key(&type_key)
                && let Some(schema) =
                    crate::storage::content::load_effective_content_schema_in_tx(conn, &type_key)
                        .await?
            {
                state.content_schemas.insert(type_key, schema);
            }
        }
    }

    let missing_entries: BTreeSet<i64> = entry_ids
        .into_iter()
        .filter(|id| !state.hydration_entries.contains_key(id))
        .collect();
    if !missing_entries.is_empty() {
        state.hydration_entries.extend(
            crate::storage::fields::load_entry_ref_hydration_map_in_conn(
                conn,
                &missing_entries,
                is_preview,
                None,
            )
            .await?,
        );
    }

    let missing_terms: BTreeSet<i64> = term_ids
        .into_iter()
        .filter(|id| !state.hydration_terms.contains_key(id))
        .collect();
    if !missing_terms.is_empty() {
        let loaded_terms = crate::storage::fields::load_term_ref_hydration_map_in_conn(
            conn,
            &missing_terms,
            is_preview,
            None,
        )
        .await?;
        for term in loaded_terms.values() {
            if let Some(fid) = &term.featured_image_media_id {
                media_ids.insert(fid.clone());
            }
        }
        state.hydration_terms.extend(loaded_terms);
    }

    let missing_media: BTreeSet<String> = media_ids
        .into_iter()
        .filter(|id| !state.hydration_media.contains_key(id))
        .collect();
    if !missing_media.is_empty() {
        state.hydration_media.extend(
            crate::storage::fields::load_media_hydration_map_in_conn(conn, &missing_media).await?,
        );
    }
    crate::storage::commerce::hydrate_commerce_blocks_in_conn(
        conn,
        &state.locale,
        docs,
        is_preview,
        state.current_entry_id,
        &mut state.commerce,
    )
    .await?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_manual_list_with_props_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    node: &opendash_core::builder::BlockNode,
    props: &BTreeMap<String, Value>,
    active_locale: &str,
    is_preview: bool,
    hydration_opts: super::ListHydrationOptions,
    has_loop_item: bool,
    filter_bar: Option<crate::content_render::ArchiveTaxonomyFilterBar>,
) -> ApiResult<ResolvedList> {
    let raw_ids: Vec<i64> = props
        .get("include_ids")
        .or_else(|| props.get("entry_ids"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| parse_positive_i64_prop(Some(v)))
                .collect()
        })
        .unwrap_or_default();
    let entries = entries::list_published_entries_by_ids_in_tx(tx, &raw_ids, active_locale).await?;
    let items =
        super::hydrate_list_items_in_tx(tx, "", &entries, hydration_opts, is_preview).await?;
    let hydrated_entries = if has_loop_item {
        let projection = opendash_core::builder::inspect_loop_projection_nodes(&node.children);
        Some(
            crate::storage::public_content::hydrate_entry_views_projected_in_conn(
                &mut **tx,
                entries,
                Some(active_locale),
                is_preview,
                FieldRole::Editor,
                None,
                &projection,
            )
            .await?,
        )
    } else {
        None
    };
    Ok(ResolvedList::Page {
        page: 1,
        out_of_range: false,
        items,
        has_next: false,
        hydrated_entries,
        entry_schema: None,
        filter_bar,
    })
}
