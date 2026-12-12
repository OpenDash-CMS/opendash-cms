//! Pure-Rust Cloud Template Library exporter: AST portability validation,
//! deterministic `$media:<key>` placeholder rewriting, and package verification.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    CLOUD_LIBRARY_SCHEMA_VERSION, CLOUD_MEDIA_PREFIX, CloudLibraryError, CloudTemplateAssetV1,
    CloudTemplateKind, CloudTemplatePackageV1, MAX_CLOUD_PACKAGE_ASSETS, is_portable_cloud_block,
    parse_semver_triplet, valid_cloud_asset_key, valid_cloud_asset_mime, valid_sha256_hex,
    valid_text_bounded, validate_template_package_assets,
};
use crate::{
    block_schema::RegisteredBlockSchema,
    builder::{BlockNode, BuilderDocument},
    field_schema::{FieldSpec, FieldType},
    id::{valid_kebab_segment_with_limit, valid_namespaced_block_id},
    registry::{DeclarationState, ProviderStatus, RegistryCatalog},
};

pub const CLOUD_FALLBACK_MEDIA_PROP_KEYS: &[&str] = &[
    "image",
    "images",
    "bg_image",
    "avatar",
    "logo",
    "logo_inverse",
    "poster",
    "media",
    "media_id",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudExportMetaInput {
    pub slug: String,
    pub title: String,
    pub kind: CloudTemplateKind,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cms_version: Option<String>,
}

fn valid_package_kebab_key(value: &str, max_len: usize) -> bool {
    valid_kebab_segment_with_limit(value, max_len) && !value.ends_with('-') && !value.contains("--")
}

fn is_safe_relative_asset_path(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('/')
        && !rel.contains('\\')
        && !rel.chars().any(char::is_control)
        && rel
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

/// Sanitizes an arbitrary slug into a valid `CloudTemplatePackageV1` slug (`[a-z][a-z0-9-]*`, max 64).
pub fn sanitize_cloud_export_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(64));
    let mut prev_dash = true;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 64 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        return "template".to_owned();
    }
    if out.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        out = format!("t-{out}");
        if out.len() > 64 {
            out.truncate(64);
            while out.ends_with('-') {
                out.pop();
            }
        }
    }
    if valid_package_kebab_key(&out, 64) {
        out
    } else {
        "template".to_owned()
    }
}

#[derive(Default)]
struct MediaRewriteCollector {
    media_to_key: BTreeMap<String, String>,
    ordered: Vec<(String, String)>,
}

impl MediaRewriteCollector {
    fn placeholder_for(&mut self, media_id: &str) -> Result<String, CloudLibraryError> {
        if let Some(existing_key) = self.media_to_key.get(media_id) {
            return Ok(format!("{CLOUD_MEDIA_PREFIX}{existing_key}"));
        }
        if self.ordered.len() >= MAX_CLOUD_PACKAGE_ASSETS {
            return Err(CloudLibraryError::TooManyAssets);
        }
        let key = format!("asset_{}", self.ordered.len() + 1);
        self.media_to_key.insert(media_id.to_owned(), key.clone());
        self.ordered.push((key.clone(), media_id.to_owned()));
        Ok(format!("{CLOUD_MEDIA_PREFIX}{key}"))
    }
}

fn rewrite_field_spec_value(
    spec: &FieldSpec,
    val: &mut Value,
    collector: &mut MediaRewriteCollector,
) -> Result<(), CloudLibraryError> {
    match spec.field_type {
        FieldType::Media => {
            if let Value::String(s) = val
                && valid_sha256_hex(s)
            {
                *s = collector.placeholder_for(s)?;
            }
        }
        FieldType::Gallery => {
            if let Value::Array(items) = val {
                for item in items {
                    if let Value::String(s) = item
                        && valid_sha256_hex(s)
                    {
                        *s = collector.placeholder_for(s)?;
                    }
                }
            }
        }
        FieldType::Group => {
            if let Value::Object(obj) = val {
                for sub in &spec.fields {
                    if let Some(child_val) = obj.get_mut(sub.key.as_str()) {
                        rewrite_field_spec_value(sub, child_val, collector)?;
                    }
                }
            }
        }
        FieldType::Repeater => {
            if let Value::Array(items) = val {
                for item in items {
                    if let Value::Object(obj) = item {
                        for sub in &spec.fields {
                            if let Some(child_val) = obj.get_mut(sub.key.as_str()) {
                                rewrite_field_spec_value(sub, child_val, collector)?;
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn rewrite_fallback_value(
    val: &mut Value,
    is_media_key: bool,
    collector: &mut MediaRewriteCollector,
) -> Result<(), CloudLibraryError> {
    match val {
        Value::String(s) => {
            if is_media_key && valid_sha256_hex(s) {
                *s = collector.placeholder_for(s)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite_fallback_value(item, is_media_key, collector)?;
            }
        }
        Value::Object(obj) => {
            for (k, v) in obj.iter_mut() {
                let nested_media = CLOUD_FALLBACK_MEDIA_PROP_KEYS.contains(&k.as_str());
                rewrite_fallback_value(v, nested_media, collector)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn rewrite_nodes_recursive(
    nodes: &mut [BlockNode],
    kind: CloudTemplateKind,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
    collector: &mut MediaRewriteCollector,
) -> Result<(), CloudLibraryError> {
    for node in nodes {
        if !valid_namespaced_block_id(&node.block_id) || !node.block_id.starts_with("core/") {
            return Err(CloudLibraryError::InvalidBlockId(node.block_id.clone()));
        }
        if !is_portable_cloud_block(&node.block_id, kind) {
            return Err(CloudLibraryError::ForbiddenBlock(node.block_id.clone()));
        }
        if let Some(cat) = catalog
            && let Some(entry) = cat.get(&node.block_id)
            && entry.status == ProviderStatus::Active
            && entry.declaration_state == DeclarationState::Declared
        {
            for spec in &entry.descriptor.schema.fields {
                if let Some(val) = node.props.get_mut(spec.key.as_str()) {
                    rewrite_field_spec_value(spec, val, collector)?;
                }
            }
        }
        for (key, val) in node.props.iter_mut() {
            let is_media_key = CLOUD_FALLBACK_MEDIA_PROP_KEYS.contains(&key.as_str());
            rewrite_fallback_value(val, is_media_key, collector)?;
        }
        rewrite_nodes_recursive(&mut node.children, kind, catalog, collector)?;
    }
    Ok(())
}

/// Validates block portability recursively, extracts unique 64-hex local `media_id`s
/// in deterministic encounter order, and rewrites them to `$media:asset_<N>`.
pub fn extract_cloud_media_ids_and_rewrite(
    doc: &BuilderDocument,
    kind: CloudTemplateKind,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
) -> Result<(BuilderDocument, Vec<(String, String)>), CloudLibraryError> {
    if doc.blocks.is_empty() {
        return Err(CloudLibraryError::EmptyDocument);
    }
    let mut out = doc.clone();
    let mut collector = MediaRewriteCollector::default();
    rewrite_nodes_recursive(&mut out.blocks, kind, catalog, &mut collector)?;
    Ok((out, collector.ordered))
}

/// Validates metadata, asset entries, and rewritten Builder AST into a portable `CloudTemplatePackageV1`.
pub fn build_verified_export_package(
    meta: CloudExportMetaInput,
    rewritten_doc: BuilderDocument,
    assets: Vec<CloudTemplateAssetV1>,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
) -> Result<CloudTemplatePackageV1, CloudLibraryError> {
    if !valid_package_kebab_key(&meta.slug, 64) {
        return Err(CloudLibraryError::InvalidSlug);
    }
    let clean_title = meta.title.trim().to_owned();
    if !valid_text_bounded(&clean_title, 1, 200) {
        return Err(CloudLibraryError::InvalidTitle);
    }
    if !valid_package_kebab_key(&meta.category, 48) {
        return Err(CloudLibraryError::InvalidCategory);
    }
    if let Some(col) = meta.collection.as_deref()
        && !valid_package_kebab_key(col, 48)
    {
        return Err(CloudLibraryError::InvalidCategory);
    }
    if meta.tags.len() > 12 {
        return Err(CloudLibraryError::TooManyTags);
    }
    if let Some(desc) = meta.description.as_deref()
        && (desc.chars().count() > 500
            || desc
                .chars()
                .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t')))
    {
        return Err(CloudLibraryError::InvalidDescription);
    }
    if let Some(ver) = meta.min_cms_version.as_deref()
        && parse_semver_triplet(ver).is_none()
    {
        return Err(CloudLibraryError::InvalidSemver);
    }
    if assets.len() > MAX_CLOUD_PACKAGE_ASSETS {
        return Err(CloudLibraryError::TooManyAssets);
    }
    let mut seen_keys = BTreeSet::new();
    for asset in &assets {
        if !valid_cloud_asset_key(&asset.key) {
            return Err(CloudLibraryError::InvalidAssetKey(asset.key.clone()));
        }
        if !seen_keys.insert(asset.key.as_str()) {
            return Err(CloudLibraryError::DuplicateAssetKey(asset.key.clone()));
        }
        if !is_safe_relative_asset_path(&asset.url) {
            return Err(CloudLibraryError::UnsafeAssetUrl);
        }
        if !valid_cloud_asset_mime(&asset.mime_type) {
            return Err(CloudLibraryError::InvalidAssetMimeType(
                asset.mime_type.clone(),
            ));
        }
        if !valid_sha256_hex(&asset.sha256) {
            return Err(CloudLibraryError::InvalidSha256);
        }
    }

    let pkg = CloudTemplatePackageV1 {
        schema_version: CLOUD_LIBRARY_SCHEMA_VERSION,
        slug: meta.slug,
        title: clean_title,
        kind: meta.kind,
        category: meta.category,
        collection: meta.collection,
        description: meta.description,
        min_cms_version: meta.min_cms_version,
        assets,
        document: rewritten_doc,
    };
    let used_keys = validate_template_package_assets(&pkg, catalog)?;
    for asset in &pkg.assets {
        if !used_keys.contains(&asset.key) {
            return Err(CloudLibraryError::InvalidAssetKey(asset.key.clone()));
        }
    }
    Ok(pkg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_schema::{BlockCategory, BlockSchema};
    use crate::builder::BUILDER_SCHEMA_VERSION;
    use crate::cloud_library::{CloudTemplatePackageRawV1, parse_template_package};
    use crate::registry::ResourceOwner;
    use serde_json::json;

    fn sha(ch: char) -> String {
        std::iter::repeat_n(ch, 64).collect()
    }

    fn node(id: &str, block_id: &str, props: Value, children: Vec<BlockNode>) -> BlockNode {
        let props = props
            .as_object()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        BlockNode {
            id: id.to_owned(),
            block_id: block_id.to_owned(),
            props,
            meta: None,
            children,
        }
    }

    fn doc_of(blocks: Vec<BlockNode>) -> BuilderDocument {
        BuilderDocument {
            schema_version: BUILDER_SCHEMA_VERSION,
            blocks,
        }
    }

    fn meta(slug: &str) -> CloudExportMetaInput {
        CloudExportMetaInput {
            slug: slug.to_owned(),
            title: "Hero Export".to_owned(),
            kind: CloudTemplateKind::Section,
            category: "hero".to_owned(),
            collection: Some("starter".to_owned()),
            tags: vec!["hero".to_owned()],
            description: Some("Portable hero".to_owned()),
            min_cms_version: Some("0.2.0".to_owned()),
        }
    }

    fn schema_catalog() -> RegistryCatalog<RegisteredBlockSchema> {
        let mut catalog = RegistryCatalog::default();
        let mut rep = FieldSpec::new(FieldType::Repeater, "items", "Items");
        rep.fields = vec![FieldSpec::new(FieldType::Media, "logo", "Logo")];
        let mut grp = FieldSpec::new(FieldType::Group, "badge", "Badge");
        grp.fields = vec![FieldSpec::new(FieldType::Media, "icon_img", "Icon")];
        for (id, children, fields) in [
            ("core/section", true, vec![]),
            ("core/row", true, vec![]),
            ("core/column", true, vec![]),
            (
                "core/heading",
                false,
                vec![FieldSpec::new(FieldType::Text, "text", "Text")],
            ),
            (
                "core/image",
                false,
                vec![FieldSpec::new(FieldType::Media, "image", "Image")],
            ),
            (
                "core/gallery",
                false,
                vec![FieldSpec::new(FieldType::Gallery, "photos", "Photos")],
            ),
            ("core/list", false, vec![]),
            ("core/logo-strip", false, vec![rep, grp]),
        ] {
            let schema = BlockSchema {
                schema_version: 1,
                id: id.to_owned(),
                title: id.to_owned(),
                category: BlockCategory::Content,
                icon: None,
                render: "native".to_owned(),
                supports_children: children,
                allowed_parents: None,
                provides_context: vec![],
                requires_context: vec![],
                allowed_children: None,
                allowed_contexts: None,
                default_children: Vec::new(),
                presets: Vec::new(),
                fields,
            };
            catalog
                .register(id, ResourceOwner::Core, RegisteredBlockSchema { schema })
                .unwrap();
        }
        catalog
    }

    #[test]
    fn extracts_dedups_and_rewrites_schema_and_fallback_media_deterministically() {
        let cat = schema_catalog();
        let (m1, m2, m3, m4) = (sha('1'), sha('2'), sha('3'), sha('4'));
        let doc = doc_of(vec![node(
            "sec-1",
            "core/section",
            json!({"bg_image": m1}),
            vec![node(
                "row-1",
                "core/row",
                json!({}),
                vec![node(
                    "col-1",
                    "core/column",
                    json!({}),
                    vec![
                        node("img-1", "core/image", json!({"image": m1}), vec![]),
                        node("gal-1", "core/gallery", json!({"photos": [m2, m1]}), vec![]),
                        node(
                            "strip-1",
                            "core/logo-strip",
                            json!({"items": [{"logo": m3}], "badge": {"icon_img": m4}}),
                            vec![],
                        ),
                    ],
                )],
            )],
        )]);

        let (rewritten, extracted) =
            extract_cloud_media_ids_and_rewrite(&doc, CloudTemplateKind::Section, Some(&cat))
                .unwrap();
        assert_eq!(
            extracted,
            vec![
                ("asset_1".to_owned(), m1),
                ("asset_2".to_owned(), m2),
                ("asset_3".to_owned(), m3),
                ("asset_4".to_owned(), m4),
            ]
        );
        let sec = &rewritten.blocks[0];
        assert_eq!(sec.props.get("bg_image").unwrap(), &json!("$media:asset_1"));
        let col = &sec.children[0].children[0];
        assert_eq!(
            col.children[0].props.get("image").unwrap(),
            &json!("$media:asset_1")
        );
        assert_eq!(
            col.children[1].props.get("photos").unwrap(),
            &json!(["$media:asset_2", "$media:asset_1"])
        );
        assert_eq!(
            col.children[2].props.get("items").unwrap(),
            &json!([{"logo": "$media:asset_3"}])
        );
        assert_eq!(
            col.children[2].props.get("badge").unwrap(),
            &json!({"icon_img": "$media:asset_4"})
        );

        let assets = extracted
            .iter()
            .enumerate()
            .map(|(i, (k, _))| CloudTemplateAssetV1 {
                key: k.clone(),
                url: format!("assets/hero-{}.png", i + 1),
                sha256: sha('a'),
                mime_type: "image/png".to_owned(),
                filename: None,
                title: None,
                alt: None,
            })
            .collect();
        let pkg = build_verified_export_package(meta("hero-export"), rewritten, assets, Some(&cat))
            .unwrap();
        let raw: CloudTemplatePackageRawV1 =
            serde_json::from_value(serde_json::to_value(&pkg).unwrap()).unwrap();
        let roundtrip = parse_template_package(raw, "0.2.0").unwrap();
        assert_eq!(roundtrip.slug, "hero-export");
        assert_eq!(roundtrip.assets.len(), 4);
    }

    #[test]
    fn rewrites_fallback_props_without_catalog_and_enforces_portability() {
        let m1 = sha('5');
        let doc = doc_of(vec![node(
            "img-1",
            "core/image",
            json!({"image": m1}),
            vec![],
        )]);
        let (rewritten, extracted) =
            extract_cloud_media_ids_and_rewrite(&doc, CloudTemplateKind::Section, None).unwrap();
        assert_eq!(extracted, vec![("asset_1".to_owned(), m1)]);
        assert_eq!(
            rewritten.blocks[0].props.get("image").unwrap(),
            &json!("$media:asset_1")
        );

        let list_doc = doc_of(vec![node("l1", "core/list", json!({}), vec![])]);
        assert!(matches!(
            extract_cloud_media_ids_and_rewrite(&list_doc, CloudTemplateKind::Section, None),
            Err(CloudLibraryError::ForbiddenBlock(ref id)) if id == "core/list"
        ));
        assert!(
            extract_cloud_media_ids_and_rewrite(&list_doc, CloudTemplateKind::Page, None).is_ok()
        );

        let custom_doc = doc_of(vec![node("c1", "starter/hero", json!({}), vec![])]);
        assert!(matches!(
            extract_cloud_media_ids_and_rewrite(&custom_doc, CloudTemplateKind::Page, None),
            Err(CloudLibraryError::InvalidBlockId(ref id)) if id == "starter/hero"
        ));

        let ref_doc = doc_of(vec![node("p1", "core/pattern-ref", json!({}), vec![])]);
        assert!(matches!(
            extract_cloud_media_ids_and_rewrite(&ref_doc, CloudTemplateKind::Page, None),
            Err(CloudLibraryError::ForbiddenBlock(ref id)) if id == "core/pattern-ref"
        ));
    }

    #[test]
    fn enforces_asset_cap_meta_validation_and_slug_sanitization() {
        let blocks: Vec<BlockNode> = (0..=MAX_CLOUD_PACKAGE_ASSETS)
            .map(|i| {
                node(
                    &format!("img-{i}"),
                    "core/image",
                    json!({"image": format!("{i:064x}")}),
                    vec![],
                )
            })
            .collect();
        assert!(matches!(
            extract_cloud_media_ids_and_rewrite(&doc_of(blocks), CloudTemplateKind::Page, None),
            Err(CloudLibraryError::TooManyAssets)
        ));
        assert_eq!(
            sanitize_cloud_export_slug("2026_Hero__Banner!"),
            "t-2026-hero-banner"
        );
        assert_eq!(sanitize_cloud_export_slug("---"), "template");

        let clean_doc = doc_of(vec![node("h1", "core/heading", json!({}), vec![])]);
        assert!(matches!(
            build_verified_export_package(meta("bad--slug"), clean_doc.clone(), vec![], None),
            Err(CloudLibraryError::InvalidSlug)
        ));
        let unused_asset = CloudTemplateAssetV1 {
            key: "asset_1".to_owned(),
            url: "assets/unused.png".to_owned(),
            sha256: sha('a'),
            mime_type: "image/png".to_owned(),
            filename: None,
            title: None,
            alt: None,
        };
        assert!(matches!(
            build_verified_export_package(meta("good-slug"), clean_doc, vec![unused_asset], None),
            Err(CloudLibraryError::InvalidAssetKey(_))
        ));
    }
}
