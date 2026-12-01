//! Validate live-edit defaults after all package block descriptors are loaded.
use super::*;
use crate::template_sec::{
    CsecContentKind, ThemeUrlPolicy, validate_and_compile_csec_composition_with_context,
};
use opendash_core::theme::{TemplateCandidate, ThemePartFormat};

pub(crate) fn validate_theme_source_maps(
    manifest: &ThemeManifest,
    templates: &BTreeMap<String, String>,
    parts: &BTreeMap<String, String>,
    layouts: &BTreeMap<String, String>,
    blocks: &[(BlockSchema, String)],
    policy: &ThemeUrlPolicy,
    declarations: &ThemeDeclarations,
) -> Result<(), String> {
    let mut catalog = RegistryCatalog::new();
    for block in crate::storage::page::embedded_core_block_defs().values() {
        catalog.insert_loaded(
            block.block_id.clone(),
            OwnedDescriptor {
                owner: ResourceOwner::Core,
                status: ProviderStatus::Active,
                declaration_state: DeclarationState::Declared,
                descriptor: block.schema.clone(),
            },
        );
    }
    for (schema, _) in blocks {
        catalog.insert_loaded(
            schema.id.clone(),
            OwnedDescriptor {
                owner: ResourceOwner::Theme(manifest.theme_id.clone()),
                status: ProviderStatus::Active,
                declaration_state: DeclarationState::Declared,
                descriptor: RegisteredBlockSchema {
                    schema: schema.clone(),
                },
            },
        );
    }
    let mut html_parts = parts.clone();
    let mut part_edges = BTreeMap::new();
    let mut root_edges = Vec::new();
    let mut root_contexts = Vec::new();
    for (key, source) in parts {
        if manifest.part_formats.get(key) == Some(&ThemePartFormat::Blocks) {
            let target = TemplateCandidate {
                part_key: Some(key.clone()),
                ..TemplateCandidate::new(TemplateCandidateKind::Part)
            };
            let document = parse_theme_block_part(
                source,
                &catalog,
                &builder_context_for_manifest(&target, Some(manifest)),
            )
            .map_err(|e| format!("{}:1:1: {e}", manifest.parts[key]))?;
            part_edges.insert(key.clone(), document_source_edges(&document, &catalog));
            html_parts.insert(
                key.clone(),
                "<!-- Builder part rendered by graph -->".into(),
            );
        } else if source.to_ascii_lowercase().contains("<!doctype")
            || source.to_ascii_lowercase().contains("<html")
        {
            return Err(format!(
                "{}:1:1: Parts cannot contain a full HTML document.",
                manifest.parts[key]
            ));
        }
    }
    for (key, source) in parts {
        if !part_edges.contains_key(key) {
            part_edges.insert(
                key.clone(),
                crate::template_sec::preview_csec_part_keys_with_theme_urls(key, source, policy)
                    .map_err(|e| format!("{}: {e}", manifest.parts[key]))?,
            );
        }
    }
    for declaration in &manifest.templates {
        let key = declaration.canonical_key().map_err(str::to_owned)?;
        let source = templates
            .get(&key)
            .ok_or_else(|| format!("Missing declared root {}", declaration.file))?;
        let parsed = parse_layout_region(
            source,
            &catalog,
            &builder_context_for_target(&declaration.candidate()),
        )
        .map_err(|e| {
            format!(
                "{}:{}:{}: {}",
                declaration.file, e.line, e.column, e.message
            )
        })?;
        let mut edges = document_source_edges(&parsed.document, &catalog);
        let source = prepare_template_root_for_csec(&parsed.compiled_source)
            .map_err(|e| format!("{}: {e}", declaration.file))?;
        let mut effective_policy = policy.clone();
        if let Some(cpt) = cpt_scope_for_target_key(manifest, &key) {
            effective_policy =
                effective_policy.with_cpt_entry_fields(&declared_fields_for_cpt(declarations, cpt));
        }
        let taxonomy = declaration.kind == TemplateCandidateKind::Taxonomy;
        if taxonomy {
            effective_policy =
                effective_policy.with_taxonomy_term_fields(&declared_fields_for_taxonomy(
                    declarations,
                    declaration
                        .taxonomy
                        .as_deref()
                        .or_else(|| taxonomy_scope_for_target_key(&key)),
                ));
        }
        edges.extend(
            crate::template_sec::preview_csec_part_keys_with_theme_urls(
                &declaration.file,
                &source.replace("{{ od_content() }}", ""),
                &effective_policy,
            )
            .map_err(str::to_owned)?,
        );
        root_contexts.push((
            builder_context_for_target(&declaration.candidate()),
            target_data_context(&declaration.candidate()),
            edges.clone(),
        ));
        root_edges.push(edges);
        validate_and_compile_csec_composition_with_context(
            &declaration.file,
            &source,
            &html_parts,
            CsecContentKind::Entry,
            &effective_policy,
            taxonomy,
        )
        .map_err(|e| format!("{}: {e}", declaration.file))?;
    }
    for layout in &manifest.page_layouts {
        let source = layouts
            .get(&layout.key)
            .ok_or_else(|| format!("Missing layout {}", layout.file))?;
        let target = TemplateCandidate {
            layout_key: Some(layout.key.clone()),
            ..TemplateCandidate::new(TemplateCandidateKind::PageLayout)
        };
        let parsed = parse_layout_region(
            source,
            &catalog,
            &builder_context_for_manifest(&target, Some(manifest)),
        )
        .map_err(|e| format!("{}:{}:{}: {}", layout.file, e.line, e.column, e.message))?;
        let mut edges = document_source_edges(&parsed.document, &catalog);
        let source = prepare_template_root_for_csec(&parsed.compiled_source)
            .map_err(|e| format!("{}: {e}", layout.file))?;
        edges.extend(
            crate::template_sec::preview_csec_part_keys_with_theme_urls(
                &layout.file,
                &source.replace("{{ od_content() }}", ""),
                policy,
            )
            .map_err(str::to_owned)?,
        );
        root_contexts.push((builder_context_for_target(&target), "entry", edges.clone()));
        root_edges.push(edges);
        validate_and_compile_csec_composition_with_context(
            &layout.file,
            &source,
            &html_parts,
            CsecContentKind::Entry,
            policy,
            false,
        )
        .map_err(|e| format!("{}: {e}", layout.file))?;
    }
    for (key, source) in &html_parts {
        validate_and_compile_csec_composition_with_context(
            key,
            source,
            &html_parts,
            CsecContentKind::NonEntry,
            policy,
            false,
        )
        .map_err(|e| format!("{}: {e}", manifest.parts[key]))?;
    }
    validate_default_source_graph(&part_edges, &root_edges)?;
    for (caller, role, edges) in root_contexts {
        let mut pending = vec![(role.to_owned(), edges, 0)];
        while let Some((parent_role, edges, depth)) = pending.pop() {
            if depth > 3 {
                return Err("Part context graph exceeds depth 3".into());
            }
            for key in edges {
                let child_role = validate_part_role_edge(manifest, &parent_role, &key)?;
                if manifest.part_formats.get(&key) == Some(&ThemePartFormat::Blocks) {
                    let context = BuilderContextTarget::Part {
                        part_key: key.clone(),
                        data_context: child_role.clone(),
                        caller_tokens: caller_tokens(&caller),
                    };
                    parse_theme_block_part(&parts[&key], &catalog, &context)
                        .map_err(|e| format!("{}: {e}", manifest.parts[&key]))?;
                }
                pending.push((
                    child_role,
                    part_edges.get(&key).cloned().unwrap_or_default(),
                    depth + 1,
                ));
            }
        }
    }
    Ok(())
}
