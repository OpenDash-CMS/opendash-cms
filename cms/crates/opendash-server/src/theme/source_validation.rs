//! Validate live-edit defaults after all package block descriptors are loaded.
use super::*;
use crate::template_sec::{
    CsecContentKind, ThemeUrlPolicy, preview_csec_part_keys_with_loader,
    validate_and_compile_csec_composition_with_loader,
};
use opendash_core::theme::{TemplateCandidate, TemplateDiagnostic, ThemePartFormat};

pub(crate) fn validate_theme_source_maps(
    manifest: &ThemeManifest,
    templates: &BTreeMap<String, String>,
    parts: &BTreeMap<String, String>,
    layouts: &BTreeMap<String, String>,
    blocks: &[(BlockSchema, String)],
    policy: &ThemeUrlPolicy,
    declarations: &ThemeDeclarations,
) -> Result<(), String> {
    validate_theme_source_maps_detailed(
        manifest,
        templates,
        parts,
        layouts,
        blocks,
        policy,
        declarations,
    )
    .map_err(|e| e.summary)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_theme_source_maps_with_loader(
    manifest: &ThemeManifest,
    templates: &BTreeMap<String, String>,
    parts: &BTreeMap<String, String>,
    layouts: &BTreeMap<String, String>,
    loader_templates: &BTreeMap<String, String>,
    blocks: &[(BlockSchema, String)],
    policy: &ThemeUrlPolicy,
    declarations: &ThemeDeclarations,
) -> Result<(), String> {
    validate_theme_source_maps_detailed_with_loader(
        manifest,
        templates,
        parts,
        layouts,
        loader_templates,
        blocks,
        policy,
        declarations,
    )
    .map_err(|e| e.summary)
}

pub(crate) fn validate_theme_source_maps_detailed(
    manifest: &ThemeManifest,
    templates: &BTreeMap<String, String>,
    parts: &BTreeMap<String, String>,
    layouts: &BTreeMap<String, String>,
    blocks: &[(BlockSchema, String)],
    policy: &ThemeUrlPolicy,
    declarations: &ThemeDeclarations,
) -> Result<(), ThemeValidationError> {
    let empty_loader = BTreeMap::new();
    validate_theme_source_maps_detailed_with_loader(
        manifest,
        templates,
        parts,
        layouts,
        &empty_loader,
        blocks,
        policy,
        declarations,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_theme_source_maps_detailed_with_loader(
    manifest: &ThemeManifest,
    templates: &BTreeMap<String, String>,
    parts: &BTreeMap<String, String>,
    layouts: &BTreeMap<String, String>,
    loader_templates: &BTreeMap<String, String>,
    blocks: &[(BlockSchema, String)],
    policy: &ThemeUrlPolicy,
    declarations: &ThemeDeclarations,
) -> Result<(), ThemeValidationError> {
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
            .map_err(|e| {
                let msg = format!("{}:1:1: {e}", manifest.parts[key]);
                ThemeValidationError::from_diag(
                    msg.clone(),
                    TemplateDiagnostic::new(
                        &manifest.parts[key],
                        "block_part_error",
                        e.to_string(),
                    )
                    .with_location(Some(1), Some(1), Some(source)),
                    V2ZipError::SourceDiagnostic(msg),
                )
            })?;
            part_edges.insert(key.clone(), document_source_edges(&document, &catalog));
            html_parts.insert(
                key.clone(),
                "<!-- Builder part rendered by graph -->".into(),
            );
        } else if source.to_ascii_lowercase().contains("<!doctype")
            || source.to_ascii_lowercase().contains("<html")
        {
            let msg = format!(
                "{}:1:1: Parts cannot contain a full HTML document.",
                manifest.parts[key]
            );
            return Err(ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new(
                    &manifest.parts[key],
                    "invalid_part_markup",
                    "Parts cannot contain a full HTML document.",
                )
                .with_location(Some(1), Some(1), Some(source)),
                V2ZipError::SourceDiagnostic(msg),
            ));
        }
    }
    for (key, source) in parts {
        if !part_edges.contains_key(key) {
            let part_file = manifest.parts[key].as_str();
            part_edges.insert(
                key.clone(),
                preview_csec_part_keys_with_loader(key, source, loader_templates, policy).map_err(
                    |e| {
                        let msg = format!("{part_file}: {e}");
                        ThemeValidationError::from_diag(
                            msg.clone(),
                            diag_from_template_message(part_file, source, e),
                            V2ZipError::SourceDiagnostic(msg),
                        )
                    },
                )?,
            );
        }
    }
    for declaration in &manifest.templates {
        let key = declaration
            .canonical_key()
            .map_err(|e| bad_request_err("theme.json", "invalid_template_key", e))?;
        let source = templates.get(&key).ok_or_else(|| {
            let msg = format!("Missing declared root {}", declaration.file);
            ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new(&declaration.file, "missing_template", msg.clone()),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
        let parsed = parse_optional_layout_region(
            source,
            &catalog,
            &builder_context_for_target(&declaration.candidate()),
        )
        .map_err(|e| {
            let msg = format!(
                "{}:{}:{}: {}",
                declaration.file, e.line, e.column, e.message
            );
            ThemeValidationError::from_diag(
                msg.clone(),
                diag_from_layout_error(&declaration.file, source, &e),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
        let mut edges = parsed
            .as_ref()
            .map_or_else(Vec::new, |p| document_source_edges(&p.document, &catalog));
        let root_src = parsed
            .as_ref()
            .map_or(source.as_str(), |p| p.compiled_source.as_str());
        let prepared_source =
            prepare_template_root_for_csec(root_src).map_err(|e| {
                let msg = format!("{}: {e}", declaration.file);
                ThemeValidationError::from_diag(
                    msg.clone(),
                    diag_from_template_message(&declaration.file, source, e),
                    V2ZipError::SourceDiagnostic(msg),
                )
            })?;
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
            preview_csec_part_keys_with_loader(
                &declaration.file,
                &prepared_source.replace("{{ od_content() }}", ""),
                loader_templates,
                &effective_policy,
            )
            .map_err(|e| {
                let msg = format!("{}: {e}", declaration.file);
                ThemeValidationError::from_diag(
                    msg.clone(),
                    diag_from_template_message(&declaration.file, source, e),
                    V2ZipError::SourceDiagnostic(msg),
                )
            })?,
        );
        root_contexts.push((
            builder_context_for_target(&declaration.candidate()),
            target_data_context(&declaration.candidate()),
            edges.clone(),
        ));
        root_edges.push(edges);
        validate_and_compile_csec_composition_with_loader(
            &declaration.file,
            &prepared_source,
            &html_parts,
            loader_templates,
            CsecContentKind::Entry,
            &effective_policy,
            taxonomy,
        )
        .map_err(|e| {
            let msg = format!("{}: {e}", declaration.file);
            ThemeValidationError::from_diag(
                msg.clone(),
                diag_from_template_message(&declaration.file, source, e),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
    }
    for layout in &manifest.page_layouts {
        let source = layouts.get(&layout.key).ok_or_else(|| {
            let msg = format!("Missing layout {}", layout.file);
            ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new(&layout.file, "missing_layout", msg.clone()),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
        let target = TemplateCandidate {
            layout_key: Some(layout.key.clone()),
            ..TemplateCandidate::new(TemplateCandidateKind::PageLayout)
        };
        let parsed = parse_optional_layout_region(
            source,
            &catalog,
            &builder_context_for_manifest(&target, Some(manifest)),
        )
        .map_err(|e| {
            let msg = format!("{}:{}:{}: {}", layout.file, e.line, e.column, e.message);
            ThemeValidationError::from_diag(
                msg.clone(),
                diag_from_layout_error(&layout.file, source, &e),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
        let mut edges = parsed
            .as_ref()
            .map_or_else(Vec::new, |p| document_source_edges(&p.document, &catalog));
        let root_src = parsed
            .as_ref()
            .map_or(source.as_str(), |p| p.compiled_source.as_str());
        let prepared_source =
            prepare_template_root_for_csec(root_src).map_err(|e| {
                let msg = format!("{}: {e}", layout.file);
                ThemeValidationError::from_diag(
                    msg.clone(),
                    diag_from_template_message(&layout.file, source, e),
                    V2ZipError::SourceDiagnostic(msg),
                )
            })?;
        edges.extend(
            preview_csec_part_keys_with_loader(
                &layout.file,
                &prepared_source.replace("{{ od_content() }}", ""),
                loader_templates,
                policy,
            )
            .map_err(|e| {
                let msg = format!("{}: {e}", layout.file);
                ThemeValidationError::from_diag(
                    msg.clone(),
                    diag_from_template_message(&layout.file, source, e),
                    V2ZipError::SourceDiagnostic(msg),
                )
            })?,
        );
        root_contexts.push((builder_context_for_target(&target), "entry", edges.clone()));
        root_edges.push(edges);
        validate_and_compile_csec_composition_with_loader(
            &layout.file,
            &prepared_source,
            &html_parts,
            loader_templates,
            CsecContentKind::Entry,
            policy,
            false,
        )
        .map_err(|e| {
            let msg = format!("{}: {e}", layout.file);
            ThemeValidationError::from_diag(
                msg.clone(),
                diag_from_template_message(&layout.file, source, e),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
    }
    for (key, source) in &html_parts {
        let part_file = manifest.parts[key].as_str();
        validate_and_compile_csec_composition_with_loader(
            key,
            source,
            &html_parts,
            loader_templates,
            CsecContentKind::NonEntry,
            policy,
            false,
        )
        .map_err(|e| {
            let msg = format!("{part_file}: {e}");
            ThemeValidationError::from_diag(
                msg.clone(),
                diag_from_template_message(part_file, source, e),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
    }
    validate_default_source_graph(&part_edges, &root_edges).map_err(|msg| {
        ThemeValidationError::from_diag(
            msg.clone(),
            TemplateDiagnostic::new("theme.json", "part_graph_error", msg.clone()),
            V2ZipError::SourceDiagnostic(msg),
        )
    })?;
    for (caller, role, edges) in root_contexts {
        let mut pending = vec![(role.to_owned(), edges, 0)];
        while let Some((parent_role, edges, depth)) = pending.pop() {
            if depth > 8 {
                let msg = "Part context graph exceeds depth 8".to_owned();
                return Err(ThemeValidationError::from_diag(
                    msg.clone(),
                    TemplateDiagnostic::new("theme.json", "part_graph_depth", msg.clone()),
                    V2ZipError::SourceDiagnostic(msg),
                ));
            }
            for key in edges {
                let child_role =
                    validate_part_role_edge(manifest, &parent_role, &key).map_err(|msg| {
                        ThemeValidationError::from_diag(
                            msg.clone(),
                            TemplateDiagnostic::new(
                                manifest
                                    .parts
                                    .get(&key)
                                    .map(String::as_str)
                                    .unwrap_or("theme.json"),
                                "part_role_error",
                                msg.clone(),
                            ),
                            V2ZipError::SourceDiagnostic(msg),
                        )
                    })?;
                if manifest.part_formats.get(&key) == Some(&ThemePartFormat::Blocks) {
                    let context = BuilderContextTarget::Part {
                        part_key: key.clone(),
                        data_context: child_role.clone(),
                        caller_tokens: caller_tokens(&caller),
                    };
                    parse_theme_block_part(&parts[&key], &catalog, &context).map_err(|e| {
                        let part_file = manifest.parts[&key].as_str();
                        let msg = format!("{part_file}: {e}");
                        ThemeValidationError::from_diag(
                            msg.clone(),
                            TemplateDiagnostic::new(part_file, "block_part_error", e.to_string())
                                .with_location(Some(1), Some(1), Some(&parts[&key])),
                            V2ZipError::SourceDiagnostic(msg),
                        )
                    })?;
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
