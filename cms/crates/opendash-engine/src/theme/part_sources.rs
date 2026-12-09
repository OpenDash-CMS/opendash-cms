use super::*;

pub fn builder_context_for_target(
    target: &opendash_core::theme::TemplateCandidate,
) -> BuilderContextTarget {
    BuilderContextTarget::Template {
        kind: target.kind,
        content_type: target.content_type.clone(),
        taxonomy: target.taxonomy.clone(),
        part_key: target.part_key.clone(),
    }
}

fn parse_theme_block_part_inner(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
    preserve_inactive: bool,
) -> Result<BuilderDocument, opendash_core::builder_blocks::BuilderBlockError> {
    let key = source_cache_key(source, catalog, target, false, preserve_inactive);
    if let Some(ParsedThemeSource::Part(document)) = cached_source(&key) {
        return Ok(document);
    }
    let document = if preserve_inactive {
        opendash_core::builder_blocks::parse_blocks_strict_preserving_inactive_with_schemas(
            source, catalog, target,
        )?
    } else {
        opendash_core::builder_blocks::parse_blocks_strict_with_schemas(source, catalog, target)?
    };
    cache_source(key, ParsedThemeSource::Part(document.clone()));
    Ok(document)
}

pub fn parse_theme_block_part(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
) -> Result<BuilderDocument, opendash_core::builder_blocks::BuilderBlockError> {
    parse_theme_block_part_inner(source, catalog, target, false)
}

pub fn parse_theme_block_part_preserving_inactive(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
) -> Result<BuilderDocument, opendash_core::builder_blocks::BuilderBlockError> {
    parse_theme_block_part_inner(source, catalog, target, true)
}

pub(crate) fn is_builder_part(active: &crate::storage::theme::ActiveTheme, key: &str) -> bool {
    active.manifest.part_formats.get(key) == Some(&opendash_core::theme::ThemePartFormat::Blocks)
}

/// Resolve the authored document integrations before handing a root to the
/// neutral template compiler. Strict AST validation belongs to the source owner.
pub(crate) fn prepare_template_root_for_compile(source: &str) -> Result<String, &'static str> {
    let source = replace_optional_layout_region(source)
        .map_err(|_| "Invalid main layout boundary.")?
        .unwrap_or_else(|| source.to_owned());
    crate::document::prepare_full_document_source_for_template(&source)
}

pub fn target_data_context(target: &opendash_core::theme::TemplateCandidate) -> &'static str {
    use opendash_core::theme::TemplateCandidateKind as K;
    match target.kind {
        K::Single | K::SingleCustom | K::Singular | K::Page | K::PageLayout => "entry",
        K::Index | K::Archive => "listing",
        K::Taxonomy => "taxonomy",
        K::Search => "search",
        K::NotFound => "not_found",
        K::Part => "site",
    }
}
pub fn builder_context_for_manifest(
    target: &opendash_core::theme::TemplateCandidate,
    manifest: Option<&opendash_core::theme::ThemeManifest>,
) -> BuilderContextTarget {
    if target.kind != opendash_core::theme::TemplateCandidateKind::Part {
        return builder_context_for_target(target);
    }
    let key = target.part_key.clone().unwrap_or_default();
    let role = manifest
        .and_then(|m| m.part_editor.get(&key))
        .map(|p| p.data_context.clone())
        .unwrap_or_else(|| "site".into());
    BuilderContextTarget::Part {
        part_key: key,
        data_context: role,
        caller_tokens: Vec::new(),
    }
}
