//! Keep source diagnostics independent from the public media projection. Unusable
//! overrides and unresolved calls must appear in the report even when not rendered.
use super::{audit::Report, source_media_graph::Catalog, *};
use crate::storage::{builder, fields, overrides};
use opendash_core::{
    builder::{BlockNode, BuilderContextTarget, BuilderDocument, validate_preview_document},
    registry::{DeclarationState, ProviderStatus},
};
use sqlx::SqliteConnection;

pub(super) struct Checks<'a> {
    pub theme: &'a ActiveTheme,
    pub catalog: &'a Catalog,
    pub active: bool,
}
impl Checks<'_> {
    pub async fn source(
        &self,
        conn: &mut SqliteConnection,
        out: &mut Report,
        key: &str,
        raw: &str,
    ) -> ApiResult<bool> {
        out.inventory.begin("source", key);
        let Ok(t) = overrides::target_from_key(key) else {
            out.issue(
                "source",
                key,
                "",
                "theme.target",
                "Unsupported target",
                true,
            );
            return Ok(false);
        };
        out.inventory.describe("invalid", Some(key), None, None);
        let ctx = crate::theme::builder_context_for_manifest(&t, Some(&self.theme.manifest));
        let doc = if t
            .part_key
            .as_deref()
            .is_some_and(|p| crate::theme::is_builder_part(self.theme, p))
        {
            match overrides::theme_part_document(Some(self.theme), &t, self.catalog) {
                Ok(d) => {
                    out.inventory.describe("block_part", Some(key), None, None);
                    d
                }
                Err(_) => {
                    out.issue(
                        "source",
                        key,
                        "",
                        "theme.invalid_part",
                        "Invalid Builder part",
                        false,
                    );
                    return Ok(false);
                }
            }
        } else {
            let Ok(region) = crate::theme::parse_optional_layout_region_preserving_inactive(
                raw,
                self.catalog,
                &ctx,
            ) else {
                out.issue(
                    "source",
                    key,
                    "",
                    "theme.invalid_region",
                    "Invalid editable region",
                    false,
                );
                return Ok(false);
            };
            if let Some(r) = &region {
                let outside = !raw[..r.source_range.start].trim().is_empty()
                    || !raw[r.source_range.end..].trim().is_empty();
                out.inventory.describe(
                    "layout",
                    Some(key),
                    overrides::layout_region(&t),
                    Some(outside),
                );
            } else {
                out.inventory.describe("html", Some(key), None, None);
            }
            let shell = region.as_ref().map_or(raw, |r| r.compiled_source.as_str());
            let calls = source_media_calls::classify(shell, key, self.theme);
            if calls.opaque {
                out.issue(
                    "source",
                    key,
                    "",
                    "theme.dynamic_part",
                    "Part call cannot be verified statically",
                    true,
                );
            }
            for target in calls.diagnostic_literals {
                if !self
                    .theme
                    .parts
                    .contains_key(target.trim_start_matches("part:"))
                {
                    out.issue(
                        "source",
                        key,
                        "",
                        "theme.missing_part",
                        "Declared part is missing",
                        false,
                    );
                }
            }
            region.map(|r| r.document)
        };
        if let Some(doc) = doc {
            self.document(conn, out, "source", key, &doc, &ctx).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub async fn document(
        &self,
        conn: &mut SqliteConnection,
        out: &mut Report,
        k: &'static str,
        target: &str,
        doc: &BuilderDocument,
        ctx: &BuilderContextTarget,
    ) -> ApiResult<()> {
        out.inventory.document(doc, self.catalog);
        if let Err(d) = validate_preview_document(doc, self.catalog, ctx, None, true) {
            out.issue(
                k,
                target,
                &d.path,
                d.code,
                "Builder validation failed",
                false,
            );
        }
        let mut stack: Vec<(&BlockNode, String)> = doc
            .blocks
            .iter()
            .enumerate()
            .map(|(i, n)| (n, format!("blocks[{i}]")))
            .collect();
        while let Some((node, path)) = stack.pop() {
            stack.extend(
                node.children
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (n, format!("{path}.children[{i}]"))),
            );
            let id = node.block_id.as_str();
            let Some(reg) = self.catalog.get(id) else {
                out.issue(
                    k,
                    target,
                    &path,
                    "builder.unknown_block",
                    "Block is not registered",
                    false,
                );
                continue;
            };
            if reg.status != ProviderStatus::Active
                || reg.declaration_state != DeclarationState::Declared
            {
                out.issue(
                    k,
                    target,
                    &path,
                    "builder.inactive_provider",
                    "Block provider unavailable",
                    false,
                );
                continue;
            }
            if id == "core/template-part"
                && node
                    .props
                    .get("part_key")
                    .and_then(|v| v.as_str())
                    .is_none_or(|p| !self.theme.parts.contains_key(p))
            {
                out.issue(
                    k,
                    target,
                    &path,
                    "theme.missing_part",
                    "Template part is missing",
                    false,
                );
            }
            let media = reg.descriptor.schema.collect_media_ids(&node.props);
            if fields::verify_collected_media_ids_in_conn(conn, &media)
                .await
                .is_err()
            {
                out.issue(
                    k,
                    target,
                    &path,
                    "builder.invalid_media",
                    "Missing or incompatible media",
                    false,
                );
            }
            if !self.active {
                // The ordinary option validator consults the active manifest for slots
                // and parts. Never attribute that manifest to an inactive candidate.
                use opendash_core::field_schema::SelectOptionsSource;
                let specs = reg
                    .descriptor
                    .schema
                    .fields
                    .iter()
                    .filter(|s| {
                        !matches!(
                            s.options_source,
                            Some(
                                SelectOptionsSource::MenuSlots
                                    | SelectOptionsSource::TemplateParts
                                    | SelectOptionsSource::ContextFields
                            )
                        )
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                if fields::validate_relational_refs_in_conn(conn, &specs, &node.props, None, None)
                    .await
                    .is_err()
                    || fields::validate_block_dynamic_options_in_tx(
                        conn,
                        &specs,
                        &node.props,
                        None,
                        None,
                    )
                    .await
                    .is_err()
                {
                    out.issue(
                        k,
                        target,
                        &path,
                        "builder.invalid_reference",
                        "Unresolved reference",
                        false,
                    );
                }
            }
            if id == "core/contact-form"
                && let Some(slug) = node
                    .props
                    .get("form_slug")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                && crate::storage::contact::get_form_by_slug_in_conn(conn, slug)
                    .await?
                    .is_none_or(|r| r.status != "active")
            {
                out.issue(
                    k,
                    target,
                    &path,
                    "builder.invalid_reference",
                    "Unresolved contact form slug",
                    false,
                );
            }
        }
        if self.active
            && fields::validate_document_block_refs_in_conn(
                conn,
                doc,
                None,
                self.catalog,
                None,
                None,
            )
            .await
            .is_err()
        {
            out.issue(
                k,
                target,
                "blocks",
                "builder.invalid_reference",
                "Unresolved dynamic field reference",
                false,
            );
        }
        for pid in builder::pattern_ids_with_schemas(doc, self.catalog) {
            if !sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM content_entries WHERE id=? AND content_type_key='pattern' AND trashed_at IS NULL)").bind(pid).fetch_one(&mut *conn).await?{
            out.issue(k,target,"blocks","builder.missing_pattern","Referenced pattern unavailable",false);
        }
        }
        Ok(())
    }
}
