use std::collections::HashMap;

use opendash_core::{
    backup::PortableRuntimeConfigV1,
    block_schema::RegisteredBlockSchema,
    builder::{BlockNode, BuilderDocument},
    builder_blocks::{
        contains_blocks, parse_blocks_lenient_with_schemas, serialize_builder_document_to_blocks,
    },
    field_schema::{FieldSpec, FieldType},
    registry::RegistryCatalog,
    richtext::{
        MAX_RICHTEXT_INPUT_BYTES, MAX_RICHTEXT_OUTPUT_BYTES, sanitize_richtext,
        sanitize_richtext_with_limits,
    },
};

use super::*;

pub async fn load_entry_values_by_id(
    db: &SqlitePool,
    type_key: &str,
    id: i64,
) -> ApiResult<Option<BTreeMap<String, Value>>> {
    let raw: Option<String> = sqlx::query_scalar(
        "SELECT values_json FROM content_entries WHERE content_type_key = ? AND id = ? AND trashed_at IS NULL",
    )
    .bind(type_key)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(json_str) = raw else {
        return Ok(None);
    };
    let parsed: BTreeMap<String, Value> = serde_json::from_str(&json_str).unwrap_or_default();
    Ok(Some(parsed))
}

pub async fn resolve_caller_unfiltered_html(
    db: &SqlitePool,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
    role: auth::Role,
) -> bool {
    let policy =
        crate::storage::settings::effective_unfiltered_html_policy(db, cfg, recovery_safe_mode)
            .await;
    policy.allows_admin_role(role == auth::Role::Admin)
}

pub async fn resolve_caller_unfiltered_html_in_conn(
    conn: &mut SqliteConnection,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
    role: auth::Role,
) -> bool {
    let policy = crate::storage::settings::effective_unfiltered_html_policy_in_conn(
        conn,
        cfg,
        recovery_safe_mode,
    )
    .await;
    policy.allows_admin_role(role == auth::Role::Admin)
}

fn index_nodes_by_id<'a>(nodes: &'a [BlockNode], out: &mut HashMap<&'a str, &'a BlockNode>) {
    for node in nodes {
        out.insert(node.id.as_str(), node);
        index_nodes_by_id(&node.children, out);
    }
}

fn sanitize_builder_nodes_rec(
    nodes: &mut [BlockNode],
    prev_map: &HashMap<&str, &BlockNode>,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
) -> ApiResult<()> {
    for node in nodes {
        let prev_node = prev_map.get(node.id.as_str()).copied();
        let prop_key = match node.block_id.as_str() {
            "core/text" => Some("content"),
            "core/html" => Some("html"),
            _ => None,
        };
        if let Some(key) = prop_key
            && let Some(Value::String(raw)) = node.props.get_mut(key)
            && !raw.is_empty()
        {
            let prev_same = prev_node.is_some_and(|prev| {
                prev.block_id == node.block_id
                    && prev.props.get(key).and_then(Value::as_str) == Some(raw.as_str())
            });
            if !prev_same {
                let clean = sanitize_richtext_with_limits(
                    raw,
                    MAX_RICHTEXT_INPUT_BYTES,
                    MAX_RICHTEXT_OUTPUT_BYTES,
                )
                .map_err(|_| {
                    ApiError::bad_request("HTML content could not be safely sanitized.")
                })?;
                *raw = clean;
            }
        }
        if let Some(cat) = catalog
            && let Some(entry) = cat.get(&node.block_id)
            && entry.status == opendash_core::registry::ProviderStatus::Active
            && entry.declaration_state == opendash_core::registry::DeclarationState::Declared
        {
            let prev_props = prev_node
                .filter(|prev| prev.block_id == node.block_id)
                .map(|prev| &prev.props);
            for spec in &entry.descriptor.schema.fields {
                if prop_key == Some(spec.key.as_str()) {
                    continue;
                }
                let Some(val) = node.props.get_mut(&spec.key) else {
                    continue;
                };
                let prev_val = prev_props.and_then(|p| p.get(&spec.key));
                sanitize_nested_field_value(spec, val, prev_val)?;
            }
        }
        sanitize_builder_nodes_rec(&mut node.children, prev_map, catalog)?;
    }
    Ok(())
}

pub fn sanitize_disallowed_builder_doc(
    doc: &mut BuilderDocument,
    previous: Option<&BuilderDocument>,
    allow_unfiltered_html: bool,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
) -> ApiResult<()> {
    if allow_unfiltered_html {
        return Ok(());
    }
    let mut prev_map = HashMap::new();
    if let Some(prev) = previous {
        index_nodes_by_id(&prev.blocks, &mut prev_map);
    }
    sanitize_builder_nodes_rec(&mut doc.blocks, &prev_map, catalog)
}

fn sanitize_nested_specs_in_map(
    specs: &[FieldSpec],
    map: &mut serde_json::Map<String, Value>,
    prev_map: Option<&serde_json::Map<String, Value>>,
) -> ApiResult<()> {
    for spec in specs {
        let Some(val) = map.get_mut(&spec.key) else {
            continue;
        };
        let prev_val = prev_map.and_then(|p| p.get(&spec.key));
        sanitize_nested_field_value(spec, val, prev_val)?;
    }
    Ok(())
}

fn sanitize_nested_field_value(
    spec: &FieldSpec,
    val: &mut Value,
    prev_val: Option<&Value>,
) -> ApiResult<()> {
    match spec.field_type {
        FieldType::Richtext => {
            if let Some(s) = val.as_str()
                && !s.is_empty()
                && !prev_val.and_then(Value::as_str).is_some_and(|p| p == s)
            {
                let clean = sanitize_richtext(s).map_err(|_| {
                    ApiError::bad_request("HTML content could not be safely sanitized.")
                })?;
                *val = Value::String(clean);
            }
        }
        FieldType::Group => {
            if let Some(obj) = val.as_object_mut() {
                sanitize_nested_specs_in_map(
                    &spec.fields,
                    obj,
                    prev_val.and_then(Value::as_object),
                )?;
            }
        }
        FieldType::Repeater => {
            let prev_arr = prev_val.and_then(Value::as_array);
            if let Some(arr) = val.as_array_mut() {
                for (idx, item) in arr.iter_mut().enumerate() {
                    if let Some(obj) = item.as_object_mut() {
                        let prev_item = prev_arr
                            .and_then(|items| items.get(idx))
                            .and_then(Value::as_object);
                        sanitize_nested_specs_in_map(&spec.fields, obj, prev_item)?;
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn sanitize_disallowed_entry_values(
    effective: &EffectiveContentSchema,
    values: &mut BTreeMap<String, Value>,
    previous_values: Option<&BTreeMap<String, Value>>,
    allow_unfiltered_html: bool,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
) -> ApiResult<()> {
    if allow_unfiltered_html {
        return Ok(());
    }
    let empty_catalog = RegistryCatalog::new();
    let cat = catalog.unwrap_or(&empty_catalog);
    for (key, fe) in &effective.effective_fields {
        let Some(val) = values.get_mut(key) else {
            continue;
        };
        let prev_val = previous_values.and_then(|p| p.get(key));
        if key == "body" && fe.definition.field_type == FieldType::Richtext {
            if let Some(s) = val.as_str()
                && !s.is_empty()
                && !prev_val.and_then(Value::as_str).is_some_and(|p| p == s)
            {
                if contains_blocks(s) {
                    let mut parsed = parse_blocks_lenient_with_schemas(s, cat);
                    let prev_doc = prev_val
                        .and_then(Value::as_str)
                        .filter(|p| contains_blocks(p))
                        .map(|p| parse_blocks_lenient_with_schemas(p, cat).document);
                    sanitize_disallowed_builder_doc(
                        &mut parsed.document,
                        prev_doc.as_ref(),
                        false,
                        Some(cat),
                    )?;
                    let rebuilt =
                        serialize_builder_document_to_blocks(&parsed.document).map_err(|_| {
                            ApiError::bad_request("HTML content could not be safely sanitized.")
                        })?;
                    *val = Value::String(rebuilt);
                } else {
                    let clean = sanitize_richtext_with_limits(
                        s,
                        MAX_RICHTEXT_INPUT_BYTES,
                        MAX_RICHTEXT_OUTPUT_BYTES,
                    )
                    .map_err(|_| {
                        ApiError::bad_request("HTML content could not be safely sanitized.")
                    })?;
                    *val = Value::String(clean);
                }
            }
        } else {
            sanitize_nested_field_value(&fe.definition, val, prev_val)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendash_core::{
        block_schema::{BlockSchema, RegisteredBlockSchema},
        builder::{BlockNode, BuilderDocument},
        registry::{RegistryCatalog, ResourceOwner},
    };

    fn custom_block_catalog() -> RegistryCatalog<RegisteredBlockSchema> {
        let mut catalog = RegistryCatalog::new();
        let schema: BlockSchema = serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "id": "acme/callout",
            "title": "Callout",
            "category": "content",
            "render": "template.html",
            "fields": [
                { "key": "body_html", "label": "Body", "type": "richtext" },
                {
                    "key": "meta",
                    "label": "Meta",
                    "type": "group",
                    "fields": [
                        { "key": "note", "label": "Note", "type": "richtext" }
                    ]
                }
            ]
        }))
        .expect("valid block schema JSON");
        catalog
            .register(
                "acme/callout",
                ResourceOwner::Core,
                RegisteredBlockSchema { schema },
            )
            .expect("register custom block schema");
        catalog
    }

    #[test]
    fn custom_block_richtext_and_group_are_sanitized_for_disallowed_roles() {
        let catalog = custom_block_catalog();
        let mut props = BTreeMap::new();
        props.insert(
            "body_html".to_owned(),
            Value::String("<p>Hi</p><script>alert(1)</script>".to_owned()),
        );
        props.insert(
            "meta".to_owned(),
            serde_json::json!({ "note": "<img src=x onerror=alert(2)>ok" }),
        );
        let mut doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![BlockNode {
                id: "b1".to_owned(),
                block_id: "acme/callout".to_owned(),
                props,
                meta: None,
                children: vec![],
            }],
        };

        let mut admin_doc = doc.clone();
        sanitize_disallowed_builder_doc(&mut admin_doc, None, true, Some(&catalog)).unwrap();
        assert!(
            admin_doc.blocks[0].props["body_html"]
                .as_str()
                .unwrap()
                .contains("<script>")
        );

        sanitize_disallowed_builder_doc(&mut doc, None, false, Some(&catalog)).unwrap();
        let body = doc.blocks[0].props["body_html"].as_str().unwrap();
        assert!(!body.contains("<script>"), "{body}");
        let note = doc.blocks[0].props["meta"]["note"].as_str().unwrap();
        assert!(!note.contains("onerror"), "{note}");
    }

    #[test]
    fn oversized_richtext_fails_closed() {
        let mut props = BTreeMap::new();
        props.insert(
            "content".to_owned(),
            Value::String("a".repeat(MAX_RICHTEXT_INPUT_BYTES + 16)),
        );
        let mut doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![BlockNode {
                id: "t1".to_owned(),
                block_id: "core/text".to_owned(),
                props,
                meta: None,
                children: vec![],
            }],
        };
        assert!(sanitize_disallowed_builder_doc(&mut doc, None, false, None).is_err());
    }
}
