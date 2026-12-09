use super::*;
use crate::builder::BuilderContextTarget;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_sources_never_recover_or_wrap_free_html() {
        let catalog = RegistryCatalog::new();
        let ctx = BuilderContextTarget::ThemePattern;
        for source in [
            "<p>unmarked</p>",
            "<!--od:core/text {} /-->",
            "<!-- od:core/text {bad} /-->",
        ] {
            assert!(parse_blocks_strict_with_schemas(source, &catalog, &ctx).is_err());
        }
    }
    #[test]
    fn strict_schemas_validate_props_contexts_and_duplicate_ids() {
        use crate::{
            block_schema::BlockSchema,
            registry::{OwnedDescriptor, ResourceOwner},
        };
        let schema:BlockSchema=serde_json::from_value(serde_json::json!({
            "schema_version":1,"id":"core/heading","title":"Heading","category":"content","render":"native",
            "allowed_contexts":["part"],"fields":[{"type":"text","key":"text","label":"Text","required":true}]
        })).unwrap();
        let mut catalog = RegistryCatalog::new();
        catalog.insert_loaded(
            "core/heading",
            OwnedDescriptor {
                owner: ResourceOwner::Core,
                status: ProviderStatus::Active,
                declaration_state: DeclarationState::Declared,
                descriptor: RegisteredBlockSchema { schema },
            },
        );
        let ctx = BuilderContextTarget::Template {
            kind: crate::theme::TemplateCandidateKind::Part,
            content_type: None,
            taxonomy: None,
            part_key: Some("header".into()),
        };
        let valid = "<!-- od:core/heading {\"id\":\"heading\",\"props\":{\"text\":\"Brand\"}} /-->";
        assert_eq!(
            parse_blocks_strict_with_schemas(valid, &catalog, &ctx)
                .unwrap()
                .blocks[0]
                .props["text"],
            "Brand"
        );
        assert!(
            parse_blocks_strict_with_schemas(&format!("{valid}\n{valid}"), &catalog, &ctx).is_err()
        );
        assert!(
            parse_blocks_strict_with_schemas(&valid.replace("\"Brand\"", "7"), &catalog, &ctx)
                .is_err()
        );
        assert!(
            parse_blocks_strict_with_schemas(valid, &catalog, &BuilderContextTarget::ThemePattern)
                .is_err()
        );
    }
    #[test]
    fn strict_sources_reject_unknown_and_duplicate_nodes() {
        let catalog = RegistryCatalog::new();
        let ctx = BuilderContextTarget::ThemePattern;
        let one = "<!-- od:missing/leaf {\"id\":\"same\"} /-->";
        assert!(parse_blocks_strict_with_schemas(one, &catalog, &ctx).is_err());
        let raw = format!("{one}\n{one}");
        assert!(parse_blocks_strict_with_schemas(&raw, &catalog, &ctx).is_err());
    }
}

fn ensure_all_nodes_registered(
    nodes: &[BlockNode],
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
) -> Result<(), BuilderBlockError> {
    for node in nodes {
        let canonical_id = crate::builder::canonical_legacy_block_id(&node.block_id);
        if catalog.get(canonical_id).is_none() {
            return Err(BuilderBlockError::Json(
                "Block descriptor is unavailable or inactive".to_owned(),
            ));
        }
        ensure_all_nodes_registered(&node.children, catalog)?;
    }
    Ok(())
}

/// Strict package sources are never recovered like editor entry content. The
/// caller supplies the complete package catalog and its actual target context.
pub fn parse_blocks_strict_with_schemas(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    context: &BuilderContextTarget,
) -> Result<BuilderDocument, BuilderBlockError> {
    let parsed = parse_blocks_internal(source, true, catalog)?;
    if parsed.had_freeform_wrap || parsed.had_recovery || !parsed.diagnostics.is_empty() {
        return Err(BuilderBlockError::Invalid(
            "Strict block source contains unmarked HTML or recovery",
        ));
    }
    parsed
        .document
        .validate_for_save(catalog, context, None)
        .map_err(|e| BuilderBlockError::Json(e.to_string()))?;
    Ok(parsed.document)
}

/// Strict parser for already-installed theme templates and Studio parts at runtime:
/// rejects unmarked HTML, recovery, unknown block IDs, and invalid active props,
/// while preserving registered `ProviderInactive` / `Withdrawn` blocks in-place.
pub fn parse_blocks_strict_preserving_inactive_with_schemas(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    context: &BuilderContextTarget,
) -> Result<BuilderDocument, BuilderBlockError> {
    let parsed = parse_blocks_internal(source, true, catalog)?;
    if parsed.had_freeform_wrap || parsed.had_recovery || !parsed.diagnostics.is_empty() {
        return Err(BuilderBlockError::Invalid(
            "Strict block source contains unmarked HTML or recovery",
        ));
    }
    ensure_all_nodes_registered(&parsed.document.blocks, catalog)?;
    parsed
        .document
        .validate_for_save(catalog, context, Some(&parsed.document))
        .map_err(|e| BuilderBlockError::Json(e.to_string()))?;
    Ok(parsed.document)
}
