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

pub fn parse_theme_block_part(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
) -> Result<BuilderDocument, opendash_core::builder_blocks::BuilderBlockError> {
    let key = source_cache_key(source, catalog, target, false);
    if let Some(ParsedThemeSource::Part(document)) = cached_source(&key) {
        return Ok(document);
    }
    let document =
        opendash_core::builder_blocks::parse_blocks_strict_with_schemas(source, catalog, target)?;
    cache_source(key, ParsedThemeSource::Part(document.clone()));
    Ok(document)
}

pub(crate) fn is_builder_part(active: &crate::storage::theme::ActiveTheme, key: &str) -> bool {
    active.manifest.part_formats.get(key) == Some(&opendash_core::theme::ThemePartFormat::Blocks)
}

/// Resolve the authored document integrations before handing a root to the
/// neutral C-SEC compiler. Strict AST validation belongs to the source owner.
pub(crate) fn prepare_template_root_for_csec(source: &str) -> Result<String, &'static str> {
    let source = if source.contains("od:layout") {
        replace_layout_region(source).map_err(|_| "Invalid main layout boundary.")?
    } else {
        source.to_owned()
    };
    crate::document::prepare_full_document_source(&source)
}
