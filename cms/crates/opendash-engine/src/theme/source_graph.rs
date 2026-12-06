//! One bounded default-source graph across block and HTML part boundaries.
use super::*;
use opendash_core::builder::BlockNode;

pub(super) fn document_source_edges(
    document: &BuilderDocument,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
) -> Vec<String> {
    fn walk(
        nodes: &[BlockNode],
        catalog: &RegistryCatalog<RegisteredBlockSchema>,
        out: &mut Vec<String>,
    ) {
        for node in nodes {
            if node.block_id == "core/template-part" {
                if let Some(key) = node
                    .props
                    .get("part_key")
                    .and_then(serde_json::Value::as_str)
                    .filter(|k| !k.is_empty())
                {
                    out.push(key.to_owned());
                }
            } else if let Some(block) = catalog.get(&node.block_id) {
                out.extend(
                    block
                        .descriptor
                        .schema
                        .collect_template_part_keys(&node.props),
                );
            }
            walk(&node.children, catalog, out);
        }
    }
    let mut edges = Vec::new();
    walk(&document.blocks, catalog, &mut edges);
    edges
}

pub(super) fn validate_default_source_graph(
    parts: &BTreeMap<String, Vec<String>>,
    roots: &[Vec<String>],
) -> Result<(), String> {
    fn visit(
        edges: &[String],
        parts: &BTreeMap<String, Vec<String>>,
        stack: &mut Vec<String>,
        count: &mut usize,
    ) -> Result<(), String> {
        for key in edges {
            *count += 1;
            if *count > 128 {
                return Err("Template part graph exceeds 128 occurrences.".into());
            }
            if stack.len() >= 8 {
                return Err("Template part graph exceeds depth 8.".into());
            }
            if stack.contains(key) {
                return Err(format!("Template part cycle at {key}."));
            }
            let children = parts
                .get(key)
                .ok_or_else(|| format!("Template references missing part {key}."))?;
            stack.push(key.clone());
            visit(children, parts, stack, count)?;
            stack.pop();
        }
        Ok(())
    }
    // Check dormant part definitions as well as every complete root. A latent
    // cross-language cycle must not become active after another layout edit.
    for key in parts.keys() {
        visit(&[key.clone()], parts, &mut Vec::new(), &mut 0)?;
    }
    for edges in roots {
        visit(edges, parts, &mut Vec::new(), &mut 0)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_default_graph_rejects_missing_cycles_and_repeated_expansion_overflow() {
        assert!(
            validate_default_source_graph(
                &BTreeMap::from([
                    ("html".into(), vec!["blocks".into()]),
                    ("blocks".into(), vec!["html".into()])
                ]),
                &[]
            )
            .is_err()
        );
        assert!(
            validate_default_source_graph(&BTreeMap::new(), &[vec!["missing".into()]]).is_err()
        );
        let parts = BTreeMap::from([("leaf".into(), vec![])]);
        assert!(validate_default_source_graph(&parts, &[vec!["leaf".into(); 128]]).is_ok());
        assert!(validate_default_source_graph(&parts, &[vec!["leaf".into(); 129]]).is_err());
    }
}

pub(crate) fn caller_tokens(context: &BuilderContextTarget) -> Vec<String> {
    if let BuilderContextTarget::Part { caller_tokens, .. } = context {
        return caller_tokens.clone();
    }
    let mut tokens = Vec::new();
    for token in [
        "single",
        "single_custom",
        "singular",
        "page",
        "page_layout",
        "archive",
        "index",
        "taxonomy",
        "search",
        "not_found",
        "template",
    ] {
        if context.matches_token(token) {
            tokens.push(token.into());
        }
    }
    if let BuilderContextTarget::Template {
        content_type,
        taxonomy,
        ..
    } = context
    {
        for (prefix, key) in [
            ("single", content_type),
            ("archive", content_type),
            ("taxonomy", taxonomy),
        ] {
            if let Some(key) = key {
                let token = format!("{prefix}:{key}");
                if context.matches_token(&token) {
                    tokens.push(token);
                }
            }
        }
    }
    tokens
}
pub(crate) fn validate_part_role_edge(
    manifest: &opendash_core::theme::ThemeManifest,
    parent_role: &str,
    key: &str,
) -> Result<String, String> {
    let role = manifest
        .part_editor
        .get(key)
        .map(|p| p.data_context.as_str())
        .unwrap_or("site");
    if role != "site" && role != parent_role {
        return Err(format!(
            "Part {key} requires {role} data, unavailable in {parent_role} context."
        ));
    }
    Ok(role.into())
}
