//! Read-only identities for contextual shared-component previews.
use super::*;
use sha2::{Digest, Sha256};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_identity_distinguishes_shell_calls_nodes_and_source_changes() {
        let id = |kind, origin, source| reference_id("index", source, kind, origin, "header");
        assert_ne!(id("shell_call", "0", "a"), id("block_ref", "0", "a"));
        assert_ne!(id("shell_call", "0", "a"), id("shell_call", "0", "b"));
        assert_ne!(id("shell_call", "0", "a"), id("shell_call", "1", "a"));
        assert_eq!(id("shell_call", "0", "a").len(), 64);
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartReferenceStep {
    pub kind: String,
    pub reference_id: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct PartReference {
    pub kind: String,
    pub reference_id: String,
    pub target_key: String,
    pub node_id: Option<String>,
    pub label: String,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplatePreviewContext {
    pub parent_target_key: String,
    pub part_path: Vec<PartReferenceStep>,
}
fn reference_id(parent: &str, source: &str, kind: &str, origin: &str, key: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(1, parent, source, kind, origin, key)).expect("tuple"))
    )
}

pub(in crate::storage) fn template_references(
    target: &TemplateCandidate,
    source: Option<&str>,
    document: Option<&BuilderDocument>,
    active: Option<&ActiveTheme>,
) -> ApiResult<Vec<PartReference>> {
    let parent = target.canonical_key().map_err(ApiError::bad_request)?;
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(source, document))?)
    );
    let mut refs = Vec::new();
    fn walk(nodes: &[opendash_core::builder::BlockNode], found: &mut Vec<(String, String)>) {
        for node in nodes {
            if node.block_id == "core/template-part"
                && let Some(key) = node
                    .props
                    .get("part_key")
                    .and_then(serde_json::Value::as_str)
            {
                found.push((node.id.clone(), key.into()));
            }
            walk(&node.children, found);
        }
    }
    let mut nodes = Vec::new();
    if let Some(doc) = document {
        walk(&doc.blocks, &mut nodes);
    }
    let label = |key: &str| {
        active
            .and_then(|a| a.manifest.part_editor.get(key))
            .map(|e| e.label.clone())
            .unwrap_or_else(|| key.replace('-', " "))
    };
    for (node, key) in nodes {
        refs.push(PartReference {
            kind: "block_ref".into(),
            reference_id: reference_id(&parent, &fingerprint, "block_ref", &node, &key),
            target_key: format!("part:{key}"),
            label: label(&key),
            node_id: Some(node),
        });
    }
    if let Some(raw) = source {
        let raw = if target.kind == TemplateCandidateKind::Part {
            if document.is_none() {
                Some(raw.to_owned())
            } else {
                None
            }
        } else {
            Some(
                crate::theme::prepare_template_root_for_compile(raw)
                    .map_err(ApiError::bad_request)?
                    .replace("{{ od_content() }}", ""),
            )
        };
        if let Some(raw) = raw {
            let policy = active_theme_url_policy_for_target(active, Some(&parent), None)?;
            let empty_loader = BTreeMap::new();
            let loader = active.map_or(&empty_loader, |a| &a.loader_templates);
            for (ordinal, key) in
                template_sec::preview_template_part_keys_with_loader(&parent, &raw, loader, &policy)
                    .map_err(ApiError::bad_request)?
                    .into_iter()
                    .enumerate()
            {
                refs.push(PartReference {
                    kind: "shell_call".into(),
                    reference_id: reference_id(
                        &parent,
                        &fingerprint,
                        "shell_call",
                        &ordinal.to_string(),
                        &key,
                    ),
                    target_key: format!("part:{key}"),
                    label: label(&key),
                    node_id: None,
                });
            }
        }
    }
    Ok(refs)
}

pub(in crate::storage) async fn contextual_parent_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    selected: &TemplateCandidate,
    context: &TemplatePreviewContext,
    active: Option<&ActiveTheme>,
) -> ApiResult<TemplateCandidate> {
    let active =
        active.ok_or_else(|| ApiError::bad_request("No active theme for component preview"))?;
    if selected.kind != TemplateCandidateKind::Part
        || context.part_path.is_empty()
        || context.part_path.len() > 8
    {
        return Err(ApiError::bad_request("Invalid component preview path"));
    }
    let parent = root_target(active, &context.parent_target_key)?;
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
    let mut current = parent.clone();
    for step in &context.part_path {
        if !matches!(step.kind.as_str(), "block_ref" | "shell_call")
            || (step.reference_id.len() != 64
                || !step
                    .reference_id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        {
            return Err(ApiError::bad_request(
                "Invalid component reference identity",
            ));
        }
        let key = current.canonical_key().map_err(ApiError::bad_request)?;
        let source = theme_source_for_candidate(
            &current,
            &key,
            Some(&active.templates),
            Some(&active.parts),
            Some(&active.page_layouts),
        );
        let saved = get_typed_override_on_connection(&mut **tx, &key).await?;
        let default = if saved.is_none() {
            if current.kind == TemplateCandidateKind::Part {
                theme_part_document(Some(active), &current, &schemas)?
            } else {
                source
                    .map(|s| {
                        crate::theme::parse_optional_layout_region_preserving_inactive(
                            s,
                            &schemas,
                            &crate::theme::builder_context_for_target(&current),
                        )
                    })
                    .transpose()
                    .map_err(|e| ApiError::bad_request(e.to_string()))?
                    .flatten()
                    .map(|p| p.document)
            }
        } else {
            None
        };
        let doc = saved.as_ref().map(|r| &r.document).or(default.as_ref());
        let edge = template_references(&current, source, doc, Some(active))?
            .into_iter()
            .find(|edge| edge.kind == step.kind && edge.reference_id == step.reference_id)
            .ok_or_else(|| {
                ApiError::precondition_failed("The component reference changed; reload its parent.")
            })?;
        current = target_from_key(&edge.target_key)?;
    }
    if current.canonical_key().map_err(ApiError::bad_request)?
        != selected.canonical_key().map_err(ApiError::bad_request)?
    {
        return Err(ApiError::bad_request(
            "Component preview path does not select this part",
        ));
    }
    Ok(parent)
}

pub(in crate::storage) fn preview_data_target(
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
) -> ApiResult<TemplateCandidate> {
    if target.kind != TemplateCandidateKind::Part {
        return Ok(target.clone());
    }
    let editor = active.and_then(|a| {
        target
            .part_key
            .as_ref()
            .and_then(|k| a.manifest.part_editor.get(k))
    });
    if let Some(key) = editor.and_then(|e| e.preview_target.as_deref()) {
        return target_from_key(key);
    }
    let kind = match editor.map(|e| e.data_context.as_str()).unwrap_or("site") {
        "entry" => TemplateCandidateKind::Single,
        "taxonomy" => TemplateCandidateKind::Taxonomy,
        "search" => TemplateCandidateKind::Search,
        "not_found" => TemplateCandidateKind::NotFound,
        _ => TemplateCandidateKind::Index,
    };
    Ok(candidate(kind))
}

#[derive(Serialize)]
pub struct StudioPreviewResult {
    #[serde(flatten)]
    pub layout: RenderedLayout,
    pub resolved_sample: serde_json::Value,
    pub resolution_details: serde_json::Value,
    pub candidate_token: Option<String>,
}
impl std::ops::Deref for StudioPreviewResult {
    type Target = RenderedLayout;
    fn deref(&self) -> &Self::Target {
        &self.layout
    }
}
