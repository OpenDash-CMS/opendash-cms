use super::*;
use crate::storage::{builder, content, fields, page, theme};
use opendash_core::{
    block_schema::RegisteredBlockSchema,
    builder::{
        BlockNode, BuilderContextTarget, BuilderDiagnostic as Issue, BuilderDocument,
        validate_import_blocks,
    },
    builder_blocks::{parse_blocks_to_builder_document, serialize_builder_document_to_blocks},
    registry::{DeclarationState, OwnedDescriptor, ProviderStatus, RegistryCatalog, ResourceOwner},
};
use opendash_core::{content::ContentSupport, field_schema::FieldRole};
use sqlx::SqliteConnection;
use std::collections::BTreeSet;

pub(in crate::storage) type Catalog = RegistryCatalog<RegisteredBlockSchema>;
type Result<T> = std::result::Result<T, BlueprintApplyError>;
fn invalid_theme() -> BlueprintApplyError {
    BlueprintApplyError::Validation(vec![BlueprintFieldError {
        path: "theme.activate".into(),
        message: "Cannot validate candidate theme".into(),
    }])
}
pub(in crate::storage) struct Candidate {
    pub id: String,
    pub digest: String,
    manifest: String,
    blocks: Vec<RegisteredBlockSchema>,
    types: BTreeSet<String>,
}
pub(super) async fn candidate(root: &Path, slug: Option<&str>) -> Result<Option<Candidate>> {
    let Some(slug) = slug else { return Ok(None) };
    let _guard = crate::package_fs::gate().read().await;
    let (pkg, _, digest) =
        theme::read_folder_theme_package(root, slug).map_err(|_| invalid_theme())?;
    package_candidate(&pkg, digest).map(Some)
}
pub(in crate::storage) fn package_candidate(
    pkg: &crate::theme::ThemePackage,
    digest: String,
) -> Result<Candidate> {
    let decl =
        crate::theme::parse_theme_declarations(&pkg.manifest_json).map_err(|_| invalid_theme())?;
    let policy = crate::theme::build_theme_block_url_policy(
        &pkg.manifest_json,
        &pkg.manifest.assets,
        &pkg.manifest.theme_id,
        &decl,
    )
    .map_err(|_| invalid_theme())?
    .with_block_loader_templates(crate::theme::filter_block_loader_templates(
        &pkg.loader_templates,
    ));
    let blocks = crate::theme::collect_package_blocks_detailed_for_manifest(
        &pkg.files,
        &pkg.manifest,
        Some(&policy),
    )
    .map_err(|_| invalid_theme())?
    .into_iter()
    .map(|(schema, _)| RegisteredBlockSchema { schema })
    .collect();
    Ok(Candidate {
        manifest: pkg.manifest_json.to_string(),
        id: pkg.manifest.theme_id.clone(),
        digest,
        blocks,
        types: decl
            .content_types
            .into_iter()
            .filter(|t| {
                t.settings
                    .as_ref()
                    .is_some_and(|s| s.supports.contains(&ContentSupport::Builder))
            })
            .map(|t| t.key)
            .collect(),
    })
}
pub(in crate::storage) async fn catalog(
    conn: &mut SqliteConnection,
    next: Option<&Candidate>,
) -> Result<Catalog> {
    let current = page::load_unified_block_catalog_in_conn(conn)
        .await
        .map_err(|_| invalid_theme())?;
    let Some(next) = next else { return Ok(current) };
    let mut out = Catalog::new();
    for (k, reg) in current.iter() {
        if !matches!(reg.owner, ResourceOwner::Theme(_)) {
            out.insert_loaded(k.clone(), reg.clone());
        }
    }
    for b in &next.blocks {
        if out.get(&b.schema.id).is_some() {
            return Err(invalid_theme());
        }
        out.insert_loaded(
            b.schema.id.clone(),
            OwnedDescriptor {
                owner: ResourceOwner::Theme(next.id.clone()),
                status: ProviderStatus::Active,
                declaration_state: DeclarationState::Declared,
                descriptor: b.clone(),
            },
        );
    }
    Ok(out)
}

fn inspect(
    doc: &BuilderDocument,
    base: &str,
    schemas: &Catalog,
    forms: &BTreeMap<String, i64>,
    assets: &BTreeMap<String, String>,
) -> Option<Issue> {
    fn walk(
        nodes: &[BlockNode],
        base: &str,
        schemas: &Catalog,
        forms: &BTreeMap<String, i64>,
        assets: &BTreeMap<String, String>,
    ) -> Option<Issue> {
        for (i, node) in nodes.iter().enumerate() {
            let path = format!("{base}[{i}]");
            let html_field = match node.block_id.as_str() {
                "core/text" => Some("content"),
                "core/html" => Some("html"),
                _ => None,
            };
            if let Some(key) = html_field
                && let Some(raw) = node.props.get(key).and_then(Value::as_str)
            {
                use opendash_core::richtext::{
                    MAX_RICHTEXT_INPUT_BYTES, MAX_RICHTEXT_OUTPUT_BYTES,
                    sanitize_richtext_with_limits,
                };
                // The sanitizer always adds rel to ordinary links and encodes bare `&`.
                // Permit those additive normalizations only, never stripped markup.
                let allowed = sanitize_richtext_with_limits(
                    raw,
                    MAX_RICHTEXT_INPUT_BYTES,
                    MAX_RICHTEXT_OUTPUT_BYTES,
                )
                .is_ok_and(|clean| {
                    let stripped = clean.replace(" rel=\"noopener noreferrer\"", "");
                    clean == raw || stripped == raw || stripped == escape_bare_ampersands(raw)
                });
                if !allowed {
                    return Some(Issue::new(
                        "builder.invalid_field",
                        format!("{path}.props.{key}"),
                        "Builder HTML requires elevated permissions",
                    ));
                }
            }
            if let Some(reg) = schemas.get(&node.block_id)
                && reg.status == ProviderStatus::Active
                && reg.declaration_state == DeclarationState::Declared
            {
                let refs = reg.descriptor.schema.collect_media_ids(&node.props);
                for (ids, kind) in [
                    (&refs.image_ids, "image"),
                    (&refs.video_ids, "video"),
                    (&refs.file_ids, ""),
                    (&refs.any_ids, ""),
                ] {
                    for mid in ids {
                        if !assets
                            .get(mid)
                            .is_some_and(|v| kind.is_empty() || kind == v)
                        {
                            let field = node
                                .props
                                .iter()
                                .find(|(_, v)| v.as_str() == Some(mid.as_str()))
                                .map(|(k, _)| format!(".{k}"))
                                .unwrap_or_default();
                            return Some(Issue::new(
                                "builder.invalid_media",
                                format!("{path}.props{field}"),
                                "Missing or incompatible media",
                            ));
                        }
                    }
                }
                if node.block_id == "core/contact-form" {
                    let fid = node
                        .props
                        .get("form_id")
                        .and_then(|v| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()))
                        .filter(|&id| id > 0);
                    let fslug = node
                        .props
                        .get("form_slug")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if let Some(id) = fid {
                        if !forms.values().any(|&v| v == id) {
                            return Some(Issue::new(
                                "builder.invalid_reference",
                                format!("{path}.props.form_id"),
                                "Unknown contact form",
                            ));
                        }
                    } else if let Some(slug) = fslug {
                        if !forms.contains_key(slug) {
                            return Some(Issue::new(
                                "builder.invalid_reference",
                                format!("{path}.props.form_slug"),
                                "Unknown contact form",
                            ));
                        }
                    } else {
                        return Some(Issue::new(
                            "builder.invalid_reference",
                            format!("{path}.props.form_id"),
                            "Unknown contact form",
                        ));
                    }
                }
            }
            if let Some(d) = walk(
                &node.children,
                &format!("{path}.children"),
                schemas,
                forms,
                assets,
            ) {
                return Some(d);
            }
        }
        None
    }
    if let Some(d) = walk(&doc.blocks, base, schemas, forms, assets) {
        return Some(d);
    }
    let roundtrip = serialize_builder_document_to_blocks(doc)
        .ok()
        .and_then(|s| parse_blocks_to_builder_document(&s).ok());
    if !roundtrip.is_some_and(|p| p.document == *doc && !p.had_recovery) {
        return Some(Issue::new(
            "builder.invalid_body",
            base,
            "Document cannot round-trip through the editor",
        ));
    }
    None
}

pub(super) async fn validate(
    conn: &mut SqliteConnection,
    bp: &SiteBlueprintV1,
    locale: &str,
    media: &media::IngestedBlueprintMedia,
    forms: &BTreeMap<String, i64>,
    next: Option<&Candidate>,
    final_check: bool,
    deferred: bool,
    allow_initial: bool,
    treat_as_new_stub: bool,
) -> Result<()> {
    if let Some(opts) = bp.theme.as_ref().and_then(|t| t.options.as_ref()) {
        let specs = option_specs(conn, next).await?;
        let mut values = Value::Object(opts.clone().into_iter().collect());
        forms::resolve_blueprint_placeholders(
            &mut values,
            "theme.options",
            &media.media_map,
            forms,
        )
        .map_err(BlueprintApplyError::Validation)?;
        if let Value::Object(map) = values {
            for (k, v) in map {
                let mut refs = option_media(&specs, &k, &v);
                for id in &media.planned_images {
                    refs.image_ids.remove(id);
                    refs.any_ids.remove(id);
                    refs.file_ids.remove(id);
                }
                crate::storage::fields::verify_collected_media_ids_in_conn(conn, &refs)
                    .await
                    .map_err(|_| invalid_option(&k))?;
            }
        }
    }
    if !bp.entries.iter().any(|e| e.builder_blocks.is_some()) {
        return Ok(());
    }
    let mut schemas = catalog(conn, next).await?;
    let commerce = bp.commerce.as_ref().and_then(|c| c.enabled);
    if !final_check && let Some(enabled) = commerce {
        for &id in page::COMMERCE_BLOCKS {
            if let Some(mut reg) = schemas.get(id).cloned() {
                reg.status = if enabled {
                    ProviderStatus::Active
                } else {
                    ProviderStatus::ProviderInactive
                };
                schemas.insert_loaded(id, reg);
            }
        }
    }
    let mut ids = BTreeSet::new();
    fn gather(v: &Value, ids: &mut BTreeSet<String>) {
        match v {
            Value::String(s) if crate::storage::media::valid_media_id(s) => {
                ids.insert(s.clone());
            }
            Value::Object(o) => o.values().for_each(|v| gather(v, ids)),
            Value::Array(a) => a.iter().for_each(|v| gather(v, ids)),
            _ => {}
        }
    }
    for entry in &bp.entries {
        for v in entry.builder_blocks.iter().flatten() {
            gather(v, &mut ids)
        }
    }
    ids.extend(media.media_map.values().cloned());
    let mut assets:BTreeMap<String,String>=sqlx::query_as::<_,(String,String)>("SELECT id,kind FROM media_assets WHERE lifecycle_state='active' AND id IN (SELECT value FROM json_each(?))")
       .bind(json!(ids).to_string()).fetch_all(&mut *conn).await?.into_iter().collect();
    for id in &media.planned_images {
        assets.insert(id.clone(), "image".into());
    }
    let mut issues = vec![];
    for (i, e) in bp.entries.iter().enumerate() {
        // Preview and final apply share this guard. The live mixed body is
        // authoritative for entries, the JSON document for patterns.
        let prior:Option<(Option<String>,Option<String>)>=sqlx::query_as(
            "SELECT json_extract(e.values_json,'$.body'),b.document_json FROM content_entries e
             LEFT JOIN entry_builder_documents b ON b.entry_id=e.id WHERE e.content_type_key=? AND e.slug=? AND e.locale=? AND e.trashed_at IS NULL")
            .bind(&e.content_type).bind(&e.slug).bind(e.locale.as_deref().unwrap_or(locale)).fetch_optional(&mut *conn).await?;
        let old = prior
            .as_ref()
            .and_then(|(body, _)| body.as_deref())
            .unwrap_or_default();
        let check_policy = |doc: Option<&BuilderDocument>| -> Result<()> {
            use crate::storage::builder::policy_guard::{guard, guard_body};
            use opendash_core::builder::PolicyIntent;
            let intent = if allow_initial && (prior.is_none() || treat_as_new_stub) {
                PolicyIntent::AdminCreate
            } else {
                PolicyIntent::Preserve
            };
            let result = if e.content_type == "pattern" {
                let previous = prior
                    .as_ref()
                    .and_then(|(_, saved)| saved.as_ref())
                    .map(|s| BuilderDocument::from_json(s.as_bytes()))
                    .transpose()
                    .map_err(|err| BlueprintApplyError::Internal(err.to_string()))?;
                guard(previous.as_ref(), doc, intent).map(|_| ())
            } else {
                let body = doc
                    .map(opendash_core::builder_blocks::serialize_builder_document_to_blocks)
                    .transpose()
                    .map_err(|err| BlueprintApplyError::Internal(err.to_string()))?;
                let raw = body
                    .as_deref()
                    .or_else(|| e.fields.as_ref()?.get("body")?.as_str())
                    .unwrap_or_default();
                guard_body(old, raw, intent)
            };
            result.map_err(|err| {
                let data = serde_json::from_str::<Value>(&err.1).unwrap_or_default();
                let mut d = Issue::new(
                    "builder_policy_violation",
                    format!("entries[{i}].{}", data["path"].as_str().unwrap_or("body")),
                    data["reason"].as_str().unwrap_or("policy"),
                );
                d.node_id = data["node_id"].as_str().map(str::to_owned);
                BlueprintApplyError::Builder(vec![d], false)
            })
        };
        let Some(blocks) = &e.builder_blocks else {
            check_policy(None)?;
            continue;
        };
        let base = format!("entries[{i}].builder_blocks");
        if issues.len() >= 32 {
            return Err(BlueprintApplyError::Builder(issues, true));
        }
        let mut raw = Value::Array(blocks.clone());
        if let Err(err) =
            forms::resolve_blueprint_placeholders(&mut raw, &base, &media.media_map, forms)
        {
            let path = err
                .first()
                .map(|e| e.path.as_str())
                .filter(|p| {
                    p.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.[]".contains(&b))
                })
                .unwrap_or(&base);
            issues.push(Issue::new(
                "builder.invalid_reference",
                path,
                "Unknown media or form reference",
            ));
            continue;
        }
        let schema = content::load_effective_content_schema_in_tx(conn, &e.content_type)
            .await
            .map_err(|_| BlueprintApplyError::Internal("Cannot read entry schema".into()))?;
        let supports = schema.as_ref().is_some_and(|s| {
            s.base.status == ProviderStatus::Active
                && s.base.declaration_state == DeclarationState::Declared
                && (next.is_none() || !matches!(s.base.owner, ResourceOwner::Theme(_)))
                && s.base
                    .descriptor
                    .settings
                    .supports
                    .contains(&ContentSupport::Builder)
        });
        let supports = if e.content_type == "product" && !final_check {
            commerce.unwrap_or(supports)
        } else {
            supports
        };
        if bp.content_types.iter().any(|ct| ct.key == e.content_type)
            || (!supports && !next.is_some_and(|c| c.types.contains(&e.content_type)))
        {
            issues.push(Issue::new(
                "builder.invalid_context",
                format!("entries[{i}].content_type"),
                "Content type does not support Builder",
            ));
            continue;
        }
        let prev=sqlx::query_scalar::<_,String>("SELECT b.document_json FROM entry_builder_documents b JOIN content_entries e ON b.entry_id=e.id WHERE e.content_type_key=? AND e.slug=? AND e.locale=? AND e.trashed_at IS NULL")
            .bind(&e.content_type).bind(&e.slug).bind(e.locale.as_deref().unwrap_or(locale)).fetch_optional(&mut *conn).await?
            .and_then(|s|BuilderDocument::from_json(s.as_bytes()).ok());
        let ctx = if e.content_type == "pattern" {
            BuilderContextTarget::Pattern
        } else {
            BuilderContextTarget::EntryBody {
                content_type: e.content_type.clone(),
            }
        };
        match validate_import_blocks(raw, &base, &schemas, &ctx, prev.as_ref()) {
            Err(d) => issues.push(d),
            Ok(doc) => {
                check_policy(Some(&doc))?;
                if let Some(d) = inspect(&doc, &base, &schemas, forms, &assets) {
                    issues.push(d);
                    continue;
                }
                let refs = builder::pattern_ids_with_schemas(&doc, &schemas);
                let previous = prev
                    .as_ref()
                    .map(|d| builder::pattern_ids_with_schemas(d, &schemas))
                    .unwrap_or_default();
                let mut invalid = e.content_type == "pattern"
                    && builder::has_nested_pattern_or_list_with_schemas(&doc, &schemas);
                for id in refs.difference(&previous) {
                    invalid|=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM content_entries WHERE id=? AND content_type_key='pattern' AND trashed_at IS NULL").bind(id).fetch_one(&mut *conn).await?==0;
                }
                if invalid {
                    issues.push(Issue::new(
                        "builder.invalid_reference",
                        &base,
                        "Invalid pattern reference",
                    ));
                    continue;
                }
                if final_check
                    || (!deferred
                        && next.is_none()
                        && commerce.is_none()
                        && bp.contact_forms.is_empty()
                        && bp.content_types.is_empty()
                        && bp.field_groups.is_empty()
                        && bp.terms.is_empty()
                        && bp.media.is_empty())
                {
                    let allowed: Vec<String> = schema
                        .as_ref()
                        .map(|s| {
                            s.effective_fields
                                .keys()
                                .filter(|k| builder::visible_builder_field(s, k, FieldRole::Admin))
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    if fields::validate_document_block_refs_in_conn(
                        conn,
                        &doc,
                        prev.as_ref(),
                        &schemas,
                        None,
                        Some(&allowed),
                    )
                    .await
                    .is_err()
                    {
                        issues.push(Issue::new(
                            "builder.invalid_reference",
                            &base,
                            "Invalid block reference",
                        ))
                    }
                }
            }
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(BlueprintApplyError::Builder(issues, false))
    }
}

use opendash_core::field_schema::{CollectedMediaIds, FieldSpec, collect_media_ids};
pub(super) fn invalid_option(key: &str) -> BlueprintApplyError {
    BlueprintApplyError::Validation(vec![BlueprintFieldError {
        path: format!("theme.options.{key}"),
        message: "Invalid theme option media".into(),
    }])
}
pub(super) async fn option_specs(
    conn: &mut SqliteConnection,
    next: Option<&Candidate>,
) -> Result<Vec<FieldSpec>> {
    let raw = if let Some(c) = next {
        c.manifest.clone()
    } else {
        sqlx::query_scalar::<_,String>("SELECT r.manifest_json FROM runtime_theme_selection a JOIN runtime_theme_revisions r ON r.revision_id=a.revision_id WHERE a.id=1").fetch_optional(conn).await?.unwrap_or_else(||"{}".into())
    };
    crate::storage::settings::parse_theme_options_schema(&raw).map_err(|_| invalid_theme())
}
pub(super) fn option_media(specs: &[FieldSpec], key: &str, v: &Value) -> CollectedMediaIds {
    let Some(spec) = specs.iter().find(|s| s.key == key) else {
        return CollectedMediaIds::default();
    };
    collect_media_ids(
        std::slice::from_ref(spec),
        &BTreeMap::from([(key.to_owned(), v.clone())]),
    )
}

fn html_entity_end(bytes: &[u8], start: usize) -> Option<usize> {
    let (body_start, pred): (usize, fn(&u8) -> bool) = if bytes.get(start + 1) == Some(&b'#') {
        if matches!(bytes.get(start + 2), Some(b'x' | b'X')) {
            (start + 3, u8::is_ascii_hexdigit)
        } else {
            (start + 2, u8::is_ascii_digit)
        }
    } else {
        (start + 1, u8::is_ascii_alphanumeric)
    };
    let len = bytes
        .get(body_start..)?
        .iter()
        .take_while(|b| pred(b))
        .count();
    (len > 0 && bytes.get(body_start + len) == Some(&b';')).then_some(body_start + len + 1)
}

fn escape_bare_ampersands(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(end) = html_entity_end(bytes, i) {
                out.push_str(&raw[i..end]);
                i = end;
            } else {
                out.push_str("&amp;");
                i += 1;
            }
        } else if let Some(rel) = raw[i..].find('&') {
            out.push_str(&raw[i..i + rel]);
            i += rel;
        } else {
            out.push_str(&raw[i..]);
            break;
        }
    }
    out
}

#[cfg(test)]
mod ampersand_preflight_tests {
    use super::escape_bare_ampersands;

    #[test]
    fn escapes_only_bare_and_unterminated_ampersands() {
        assert_eq!(escape_bare_ampersands("C & E"), "C &amp; E");
        assert_eq!(
            escape_bare_ampersands("C & E &amp; &#38; &#x26; &#X2A; &copy"),
            "C &amp; E &amp; &#38; &#x26; &#X2A; &amp;copy"
        );
    }
}
