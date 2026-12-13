//! Source locations for errors from the same walk used by Builder save.
use super::*;
use crate::field_schema::{FieldContext, FieldSpec, validate_field_value};

#[derive(Debug, Clone, Serialize)]
pub struct BuilderDiagnostic {
    pub code: &'static str,
    pub path: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_path: Option<String>,
}
impl BuilderDiagnostic {
    pub fn new(code: &'static str, path: impl Into<String>, msg: &str) -> Self {
        let mut path = path.into();
        while path.len() > 1024 {
            path.truncate(path.rfind(['.', '[']).unwrap_or(0));
        }
        Self {
            code,
            path,
            message: msg.chars().take(256).collect(),
            node_id: None,
            related_path: None,
        }
    }
}

fn check_shape(
    nodes: &[Value],
    base: &str,
    depth: usize,
    seen: &mut HashMap<String, String>,
    paths: &mut Vec<String>,
) -> Result<(), BuilderDiagnostic> {
    for (i, v) in nodes.iter().enumerate() {
        let path = format!("{base}[{i}]");
        if depth > MAX_BUILDER_DEPTH || paths.len() >= MAX_BUILDER_NODES {
            return Err(BuilderDiagnostic::new(
                "builder.tree_limit",
                path,
                "Builder tree exceeds its limits",
            ));
        }
        let Some(obj) = v.as_object() else {
            return Err(BuilderDiagnostic::new(
                "builder.invalid_shape",
                path,
                "Expected a block object",
            ));
        };
        let id = v["id"]
            .as_str()
            .filter(|id| valid_package_id(id))
            .ok_or_else(|| {
                BuilderDiagnostic::new(
                    "builder.invalid_id",
                    format!("{path}.id"),
                    "Invalid Builder node ID",
                )
            })?;
        if let Some(first) = seen.insert(id.to_string(), format!("{path}.id")) {
            let mut d = BuilderDiagnostic::new(
                "builder.duplicate_node_id",
                format!("{path}.id"),
                "Duplicate Builder node ID",
            );
            d.related_path = Some(first);
            d.node_id = Some(id.into());
            return Err(d);
        }
        let bad = if !v["block_id"]
            .as_str()
            .is_some_and(valid_namespaced_block_id)
        {
            Some(".block_id")
        } else if obj.get("props").is_some_and(|p| !p.is_object()) {
            Some(".props")
        } else if obj.get("children").is_some_and(|p| !p.is_array()) {
            Some(".children")
        } else if obj
            .get("meta")
            .is_some_and(|m| !m.is_null() && serde_json::from_value::<NodeMeta>(m.clone()).is_err())
        {
            Some(".meta")
        } else if obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "id" | "block_id" | "props" | "children" | "meta"
            )
        }) {
            Some("")
        } else {
            None
        };
        if let Some(field) = bad {
            return Err(BuilderDiagnostic::new(
                "builder.invalid_shape",
                format!("{path}{field}"),
                "Invalid block structure",
            ));
        }
        paths.push(path.clone());
        if let Some(children) = v["children"].as_array() {
            check_shape(
                children,
                &format!("{path}.children"),
                depth + 1,
                seen,
                paths,
            )?;
        }
    }
    Ok(())
}

fn bad_field(fields: &[FieldSpec], vals: &BTreeMap<String, Value>, error: &str) -> Option<String> {
    for k in vals.keys() {
        if !fields.iter().any(|f| f.key == *k) && crate::id::valid_snake_key(k) {
            return Some(k.clone());
        }
    }
    for f in fields.iter().filter(|f| !f.is_ui_only()) {
        let v = vals.get(&f.key).unwrap_or(&Value::Null);
        if let Err(e) = validate_field_value(
            f,
            FieldContext::StudioBlock,
            v,
            true,
            true,
            false,
            None,
            fields,
            vals,
            None,
            true,
        ) && e == error
        {
            if !f.fields.is_empty() {
                for (i, val) in v
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(std::slice::from_ref(v))
                    .iter()
                    .enumerate()
                {
                    if let Some(map) = val.as_object()
                        && let Some(sub) =
                            bad_field(&f.fields, &map.clone().into_iter().collect(), error)
                    {
                        let index = if v.is_array() {
                            format!("[{i}]")
                        } else {
                            String::new()
                        };
                        return Some(format!("{}{index}.{sub}", f.key));
                    }
                }
            }
            return Some(f.key.clone());
        }
    }
    None
}

pub fn validate_import_blocks(
    blocks: Value,
    base: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx: &BuilderContextTarget,
    previous: Option<&BuilderDocument>,
) -> Result<BuilderDocument, BuilderDiagnostic> {
    let mut paths = vec![];
    check_shape(
        blocks.as_array().ok_or_else(|| {
            BuilderDiagnostic::new("builder.invalid_shape", base, "Expected blocks")
        })?,
        base,
        1,
        &mut HashMap::new(),
        &mut paths,
    )?;
    let doc = BuilderDocument {
        schema_version: BUILDER_SCHEMA_VERSION,
        blocks: serde_json::from_value(blocks).map_err(|_| {
            BuilderDiagnostic::new("builder.invalid_shape", base, "Invalid block structure")
        })?,
    };
    checked(&doc, base, catalog, ctx, previous, false, &paths)?;
    Ok(doc)
}

/// Reuse Builder policy for previews, including the editor's HTML permission.
pub fn validate_preview_document(
    doc: &BuilderDocument,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx: &BuilderContextTarget,
    previous: Option<&BuilderDocument>,
    allow_html: bool,
) -> Result<(), BuilderDiagnostic> {
    checked(
        doc,
        "document.blocks",
        catalog,
        ctx,
        previous,
        allow_html,
        &[],
    )
}

fn checked(
    doc: &BuilderDocument,
    base: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx: &BuilderContextTarget,
    previous: Option<&BuilderDocument>,
    allow_html: bool,
    paths: &[String],
) -> Result<(), BuilderDiagnostic> {
    let mut fault = (0, "builder.invalid_body");
    if let Err(e) = doc.validate_traced(catalog, ctx, previous, allow_html, &mut fault) {
        let mut computed = Vec::new();
        let paths = if paths.is_empty() {
            fn visit(nodes: &[BlockNode], prefix: &str, out: &mut Vec<String>, depth: usize) {
                if depth > MAX_BUILDER_DEPTH {
                    return;
                }
                for (index, node) in nodes.iter().enumerate() {
                    if out.len() >= MAX_BUILDER_NODES {
                        return;
                    }
                    let path = format!("{prefix}[{index}]");
                    out.push(path.clone());
                    if !node.children.is_empty() {
                        visit(&node.children, &format!("{path}.children"), out, depth + 1)
                    }
                }
            }
            visit(&doc.blocks, base, &mut computed, 1);
            &computed
        } else {
            paths
        };
        let mut d = BuilderDiagnostic::new(
            fault.1,
            paths.get(fault.0).map(String::as_str).unwrap_or(base),
            &e.to_string(),
        );
        let mut i = 0;
        fn locate<'a>(
            nodes: &'a [BlockNode],
            offset: usize,
            i: &mut usize,
        ) -> Option<&'a BlockNode> {
            for n in nodes {
                if *i == offset {
                    return Some(n);
                }
                *i += 1;
                if let Some(node) = locate(&n.children, offset, i) {
                    return Some(node);
                }
            }
            None
        }
        if let Some(node) = locate(&doc.blocks, fault.0, &mut i) {
            d.node_id = Some(node.id.clone());
            if d.code == "builder.invalid_field"
                && let Some(reg) = catalog.get(canonical_legacy_block_id(&node.block_id))
            {
                let schema = &reg.descriptor.schema;
                d.path.push_str(".props");
                if let Some(k) = bad_field(
                    &schema.fields,
                    &schema.apply_field_defaults(&node.props),
                    &d.message,
                ) && d.path.len() + 1 + k.len() <= 1024
                {
                    d.path.push('.');
                    d.path.push_str(&k)
                }
            }
        }
        return Err(d);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_ids_use_core_policy() {
        let cases: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../../contracts/blueprint-builder-cases.json"
        ))
        .unwrap();
        for case in cases {
            let nodes = vec![serde_json::json!({"id":case["id"],"block_id":"core/heading"})];
            assert_eq!(
                check_shape(&nodes, "items", 1, &mut HashMap::new(), &mut vec![]).is_ok(),
                case["accept"].as_bool().unwrap(),
                "{case}"
            );
        }
    }
}
