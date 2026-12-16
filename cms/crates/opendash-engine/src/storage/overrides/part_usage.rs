//! Bounded, read-only impact disclosure from the active theme's effective graph.
use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct PartUsage {
    pub items: Vec<String>,
    pub total: usize,
}

pub(super) async fn part_usage_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
) -> ApiResult<Option<PartUsage>> {
    if target.kind != TemplateCandidateKind::Part {
        return Ok(None);
    }
    let Some(active) = active else {
        return Ok(None);
    };
    let selected = target.canonical_key().map_err(ApiError::bad_request)?;
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(tx).await?;
    let overrides: BTreeMap<_, _> = list_overrides_in_conn(tx)
        .await?
        .into_iter()
        .map(|row| (row.canonical_target_key.clone(), row.document))
        .collect();
    let mut owners: Vec<_> = active
        .manifest
        .templates
        .iter()
        .map(|decl| decl.candidate())
        .collect();
    owners.extend(active.manifest.parts.keys().map(|key| {
        let mut target = candidate(TemplateCandidateKind::Part);
        target.part_key = Some(key.clone());
        target
    }));
    owners.extend(
        opendash_core::theme::merged_page_layouts(Some(&active.manifest))
            .into_iter()
            .map(|layout| {
                let mut target = candidate(TemplateCandidateKind::PageLayout);
                target.layout_key = Some(layout.key);
                target
            }),
    );
    let mut graph = BTreeMap::new();
    for owner in owners {
        let key = owner.canonical_key().map_err(ApiError::bad_request)?;
        let source = effective_layout_source_for_candidate(&owner, &key, Some(active))
            .map(|(html, _)| html);
        let ctx = crate::theme::builder_context_for_manifest(&owner, Some(&active.manifest));
        let doc = overrides.get(&key).cloned().or_else(|| {
            source.and_then(|source| {
                if owner.kind == TemplateCandidateKind::Part {
                    crate::theme::parse_theme_block_part_preserving_inactive(source, &schemas, &ctx)
                        .ok()
                } else {
                    crate::theme::parse_optional_layout_region_preserving_inactive(
                        source, &schemas, &ctx,
                    )
                    .ok()
                    .flatten()
                    .map(|parsed| parsed.document)
                }
            })
        });
        let edges = template_references(&owner, source, doc.as_ref(), Some(active))?
            .into_iter()
            .map(|reference| reference.target_key)
            .collect::<BTreeSet<_>>();
        graph.insert(key, edges);
    }
    let mut parents = Vec::new();
    for key in graph.keys().filter(|key| **key != selected) {
        let mut pending = vec![key.clone()];
        let mut seen = BTreeSet::new();
        while let Some(next) = pending.pop() {
            if !seen.insert(next.clone()) {
                continue;
            }
            if graph
                .get(&next)
                .is_some_and(|edges| edges.contains(&selected))
            {
                parents.push(key.clone());
                break;
            }
            if let Some(edges) = graph.get(&next) {
                pending.extend(edges.iter().cloned());
            }
        }
    }
    let total = parents.len();
    parents.truncate(50);
    Ok(Some(PartUsage {
        items: parents,
        total,
    }))
}
