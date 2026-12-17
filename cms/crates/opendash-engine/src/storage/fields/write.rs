use super::*;

pub(in crate::storage) fn collect_menu_slot_labels(
    menus_val: Option<&Value>,
) -> BTreeMap<String, String> {
    let mut labels = BTreeMap::new();
    let Some(val) = menus_val else {
        return labels;
    };
    let collect_arr = |arr: &[Value], out: &mut BTreeMap<String, String>| {
        for item in arr {
            if let Some(obj) = item.as_object()
                && let Some(key) = obj
                    .get("key")
                    .or_else(|| obj.get("slot_key"))
                    .and_then(Value::as_str)
                && let Some(label) = obj
                    .get("label")
                    .or_else(|| obj.get("title"))
                    .and_then(Value::as_str)
                && !label.trim().is_empty()
            {
                out.insert(key.to_owned(), label.to_owned());
            }
        }
    };
    if let Some(arr) = val.as_array() {
        collect_arr(arr, &mut labels);
    } else if let Some(obj) = val.as_object() {
        if let Some(arr) = obj.get("slots").and_then(Value::as_array) {
            collect_arr(arr, &mut labels);
        } else {
            for (k, v) in obj {
                if let Some(label) = v.as_str().filter(|s| !s.trim().is_empty()).or_else(|| {
                    v.as_object()
                        .and_then(|o| o.get("label").or_else(|| o.get("title")))
                        .and_then(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                }) {
                    labels.insert(k.clone(), label.to_owned());
                }
            }
        }
    }
    labels
}

pub(in crate::storage) fn truncate_entry_excerpt(plain: &str) -> String {
    let normalized: String = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let head: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

pub async fn verify_collected_media_ids_in_conn(
    conn: &mut SqliteConnection,
    collected: &CollectedMediaIds,
) -> ApiResult<()> {
    let mut any_and_file = collected.file_ids.clone();
    any_and_file.extend(collected.any_ids.iter().cloned());
    if count_active_media_with_kind_in_conn(conn, &collected.image_ids, Some("image")).await?
        != collected.image_ids.len()
        || count_active_media_with_kind_in_conn(conn, &collected.video_ids, Some("video")).await?
            != collected.video_ids.len()
        || count_active_media_with_kind_in_conn(conn, &any_and_file, None).await?
            != any_and_file.len()
    {
        return Err(ApiError::bad_request("Media không tồn tại."));
    }
    Ok(())
}

pub(in crate::storage) fn extract_ids_from_value(val: &Value) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    match val {
        Value::Number(n) => {
            if let Some(id) = n.as_i64()
                && id > 0
            {
                out.insert(id);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(id) = item.as_i64()
                    && id > 0
                {
                    out.insert(id);
                }
            }
        }
        _ => {}
    }
    out
}

pub(in crate::storage) fn collect_all_options_sources_with_paths(
    specs: &[FieldSpec],
    values: &BTreeMap<String, Value>,
    prefix: Option<&str>,
    out: &mut Vec<(String, SelectOptionsSource, Vec<String>)>,
) {
    for spec in specs {
        if spec.is_ui_only() || spec.field_type == FieldType::Secret {
            continue;
        }
        let path = match prefix {
            Some(p) => format!("{p}.{}", spec.key),
            None => spec.key.clone(),
        };
        match spec.field_type {
            FieldType::Select => {
                if let Some(src) = spec.options_source {
                    let mut selected = Vec::new();
                    match values.get(spec.key.as_str()).or(spec.default.as_ref()) {
                        Some(Value::String(s)) => {
                            let trimmed = s.trim();
                            if !trimmed.is_empty() {
                                selected.push(trimmed.to_owned());
                            }
                        }
                        Some(Value::Array(arr)) if spec.multiple => {
                            for item in arr {
                                if let Some(s) = item.as_str() {
                                    let trimmed = s.trim();
                                    if !trimmed.is_empty() {
                                        selected.push(trimmed.to_owned());
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    if !selected.is_empty() {
                        out.push((path, src, selected));
                    }
                }
            }
            FieldType::Group => {
                let child_map: BTreeMap<String, Value> = values
                    .get(spec.key.as_str())
                    .and_then(Value::as_object)
                    .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                collect_all_options_sources_with_paths(&spec.fields, &child_map, Some(&path), out);
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
enum EnclosingListScope {
    None,
    Dynamic(String),
    ManualIds(Vec<i64>),
}

fn collect_active_block_nodes_rec<'a>(
    nodes: &'a [opendash_core::builder::BlockNode],
    catalog: &'a RegistryCatalog<RegisteredBlockSchema>,
    scope: &EnclosingListScope,
    out: &mut Vec<(
        &'a opendash_core::builder::BlockNode,
        &'a RegisteredBlockSchema,
        EnclosingListScope,
    )>,
) {
    for node in nodes {
        let Some(entry) = catalog.get(&node.block_id) else {
            continue;
        };
        if entry.status != ProviderStatus::Active
            || entry.declaration_state != DeclarationState::Declared
        {
            continue;
        }
        out.push((node, &entry.descriptor, scope.clone()));
        let child_scope = if node.block_id == "core/list" {
            if node.props.get("query_mode").and_then(Value::as_str) == Some("manual") {
                let ids: Vec<i64> = node
                    .props
                    .get("include_ids")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .take(24)
                            .filter_map(|v| {
                                v.as_i64()
                                    .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                            })
                            .filter(|id| *id > 0)
                            .collect()
                    })
                    .unwrap_or_default();
                EnclosingListScope::ManualIds(ids)
            } else {
                let tk = node
                    .props
                    .get("type_key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("post")
                    .to_owned();
                EnclosingListScope::Dynamic(tk)
            }
        } else {
            scope.clone()
        };
        collect_active_block_nodes_rec(&node.children, catalog, &child_scope, out);
    }
}

async fn resolve_enclosing_list_context_fields_in_conn(
    conn: &mut SqliteConnection,
    scope: &EnclosingListScope,
) -> ApiResult<Vec<String>> {
    use opendash_core::content::EffectiveFieldStatus;
    use opendash_core::field_schema::PublicExposure;

    let type_keys: Vec<String> = match scope {
        EnclosingListScope::None => return Ok(Vec::new()),
        EnclosingListScope::Dynamic(tk) => vec![tk.clone()],
        EnclosingListScope::ManualIds(ids) => {
            if ids.is_empty() {
                return Ok(Vec::new());
            }
            let ids_json = serde_json::to_string(ids)?;
            sqlx::query_scalar(
                "SELECT DISTINCT e.content_type_key
                   FROM content_entries e
                   JOIN content_types t ON t.key = e.content_type_key
                  WHERE e.id IN (SELECT CAST(value AS INTEGER) FROM json_each(?))
                    AND e.trashed_at IS NULL
                    AND t.provider_status = 'active'
                    AND e.content_type_key NOT IN ('pattern', 'section')",
            )
            .bind(ids_json)
            .fetch_all(&mut *conn)
            .await?
        }
    };
    let mut keys = BTreeSet::new();
    for tk in type_keys {
        if let Some(schema) =
            crate::storage::content::load_effective_content_schema_in_tx(conn, &tk).await?
        {
            for (k, fe) in &schema.effective_fields {
                if fe.effective_status == EffectiveFieldStatus::Active
                    && fe.definition.effective_acl().2 == PublicExposure::Public
                {
                    keys.insert(k.clone());
                }
            }
        }
    }
    Ok(keys.into_iter().collect())
}

fn index_prev_nodes_rec<'a>(
    nodes: &'a [opendash_core::builder::BlockNode],
    out: &mut BTreeMap<String, (&'a str, &'a BTreeMap<String, Value>)>,
) {
    for node in nodes {
        out.insert(node.id.clone(), (node.block_id.as_str(), &node.props));
        index_prev_nodes_rec(&node.children, out);
    }
}

pub async fn validate_document_block_refs_in_conn(
    conn: &mut SqliteConnection,
    document: &BuilderDocument,
    previous: Option<&BuilderDocument>,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    required_locale: Option<&str>,
    allowed_context_fields: Option<&[String]>,
) -> ApiResult<()> {
    let mut prev_nodes: BTreeMap<String, (&str, &BTreeMap<String, Value>)> = BTreeMap::new();
    if let Some(prev_doc) = previous {
        index_prev_nodes_rec(&prev_doc.blocks, &mut prev_nodes);
    }

    let mut active_nodes = Vec::new();
    collect_active_block_nodes_rec(
        &document.blocks,
        catalog,
        &EnclosingListScope::None,
        &mut active_nodes,
    );

    for (node, descriptor, list_scope) in active_nodes {
        let prev_vals = prev_nodes.get(&node.id).and_then(|(prev_block_id, vals)| {
            (*prev_block_id == node.block_id.as_str()).then_some(*vals)
        });
        let is_manual_list = node.block_id == "core/list"
            && node.props.get("query_mode").and_then(Value::as_str) == Some("manual");
        let filtered_fields: Vec<_>;
        let rel_fields = if is_manual_list {
            filtered_fields = descriptor
                .schema
                .fields
                .iter()
                .filter(|f| f.key != "term_ids")
                .cloned()
                .collect();
            &filtered_fields
        } else {
            &descriptor.schema.fields
        };
        let eff_locale = if is_manual_list {
            None
        } else {
            required_locale
        };
        validate_relational_refs_in_conn(conn, rel_fields, &node.props, prev_vals, eff_locale)
            .await?;
        // Built-in core/template-part validates part_key syntax in opendash-core
        // and degrades missing targets to non-fatal `template_part_unavailable` diagnostics.
        if node.block_id != "core/template-part" {
            let needs_list_ctx = !matches!(list_scope, EnclosingListScope::None)
                && descriptor.schema.fields.iter().any(|f| {
                    f.options_source
                        == Some(opendash_core::field_schema::SelectOptionsSource::ContextFields)
                });
            let list_ctx_override = if needs_list_ctx {
                Some(resolve_enclosing_list_context_fields_in_conn(conn, &list_scope).await?)
            } else {
                None
            };
            let effective_allowed = list_ctx_override.as_deref().or(allowed_context_fields);
            validate_block_dynamic_options_in_tx(
                conn,
                &descriptor.schema.fields,
                &node.props,
                prev_vals,
                effective_allowed,
            )
            .await?;
            if node.block_id == "core/contact-form"
                && let Some(slug) = node
                    .props
                    .get("form_slug")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                let prev_same = prev_vals
                    .and_then(|pv| pv.get("form_slug"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    == Some(slug);
                if !prev_same {
                    if !opendash_core::id::valid_kebab_segment_with_limit(slug, 64) {
                        return Err(ApiError::bad_request("Slug form liên hệ không hợp lệ."));
                    }
                    let exists: i64 = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM contact_forms WHERE slug = ? AND status = 'active')",
                    )
                    .bind(slug)
                    .fetch_one(&mut *conn)
                    .await?;
                    if exists == 0 {
                        return Err(ApiError::bad_request(
                            "Form liên hệ tham chiếu không tồn tại hoặc chưa kích hoạt.",
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

pub async fn validate_comment_block_refs_in_conn(
    conn: &mut SqliteConnection,
    raw_body: &str,
    previous_body: Option<&str>,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    required_locale: Option<&str>,
    allowed_context_fields: Option<&[String]>,
) -> ApiResult<()> {
    let doc = parse_blocks_lenient_with_schemas(raw_body, catalog).document;
    let prev_doc = previous_body.map(|b| parse_blocks_lenient_with_schemas(b, catalog).document);
    validate_document_block_refs_in_conn(
        conn,
        &doc,
        prev_doc.as_ref(),
        catalog,
        required_locale,
        allowed_context_fields,
    )
    .await
}
