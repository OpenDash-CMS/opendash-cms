use super::*;
use std::collections::BTreeMap;

use crate::block_schema::{BlockCategory, BlockSchema, RegisteredBlockSchema};
use crate::field_schema::{FieldSpec, FieldType};
use crate::registry::{RegistryCatalog, ResourceOwner};
use serde_json::json;
use url::Url;

fn sample_catalog(
    block_ids: &[&str],
    fields: Vec<FieldSpec>,
) -> RegistryCatalog<RegisteredBlockSchema> {
    let mut catalog = RegistryCatalog::default();
    for &id in block_ids {
        let mut schema = BlockSchema {
            schema_version: 1,
            id: id.to_owned(),
            title: id.to_owned(),
            category: BlockCategory::Content,
            icon: None,
            render: "native".to_owned(),
            supports_children: matches!(id, "core/section" | "core/row" | "core/column"),
            allowed_parents: None,
            provides_context: vec![],
            requires_context: vec![],
            allowed_children: None,
            allowed_contexts: None,
            default_children: Vec::new(),
            presets: Vec::new(),
            fields: if id == "core/image" || id == "core/logo-strip" {
                fields.clone()
            } else {
                Vec::new()
            },
        };
        if id == "core/image" && schema.fields.is_empty() {
            schema.fields = vec![FieldSpec::new(FieldType::Media, "image", "Image")];
        }
        catalog
            .register(id, ResourceOwner::Core, RegisteredBlockSchema { schema })
            .unwrap();
    }
    catalog
}

fn sha(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn base_url() -> Url {
    Url::parse("https://opendashcms.com/cloud-library/v1/").unwrap()
}

#[test]
fn remote_dtos_ignore_unknown_future_fields() {
    let raw_idx = json!({
        "schema_version": 1,
        "generated_at": "2026-12-06T00:00:00Z",
        "future_banner_flag": true,
        "items": [{
            "slug": "hero-split-token",
            "title": "Hero Split Token",
            "kind": "section",
            "category": "hero",
            "item_url": "items/hero-split-token.json",
            "content_sha256": sha('a'),
            "future_author_handle": "@opendash"
        }]
    });
    let index: CloudCatalogIndexV1 = serde_json::from_value(raw_idx).unwrap();
    validate_catalog_index(&index).unwrap();
    assert_eq!(index.items.len(), 1);
}

#[test]
fn package_validation_blocks_non_core_forbidden_and_leaked_media_ids() {
    let cat = sample_catalog(&["core/section", "core/image", "core/list"], Vec::new());

    // Section containing core/list must be rejected
    let bad_section: CloudTemplatePackageRawV1 = serde_json::from_value(json!({
        "schema_version": 1,
        "slug": "bad-list-section",
        "title": "Bad List Section",
        "kind": "section",
        "category": "hero",
        "assets": [],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "list-1",
                "block_id": "core/list",
                "props": {}
            }]
        }
    }))
    .unwrap();
    let parsed_bad = parse_template_package(bad_section, "0.1.1").unwrap();
    assert!(matches!(
        validate_template_package_assets(&parsed_bad, Some(&cat)),
        Err(CloudLibraryError::ForbiddenBlock(ref id)) if id == "core/list"
    ));

    // Builder V2 context-bound & site-chrome blocks (e.g. core/toc, core/breadcrumbs) must be rejected even in page templates
    let cat_v2 = sample_catalog(
        &["core/section", "core/toc", "core/breadcrumbs"],
        Vec::new(),
    );
    for forbidden_v2 in ["core/toc", "core/breadcrumbs"] {
        let v2_bad: CloudTemplatePackageRawV1 = serde_json::from_value(json!({
            "schema_version": 1,
            "slug": "forbidden-v2",
            "title": "Forbidden V2 Block",
            "kind": "page",
            "category": "landing",
            "assets": [],
            "document": {
                "schema_version": 1,
                "blocks": [{
                    "id": "sec-1",
                    "block_id": "core/section",
                    "props": {},
                    "children": [{"id": "blk-1", "block_id": forbidden_v2, "props": {}}]
                }]
            }
        }))
        .unwrap();
        let parsed_v2 = parse_template_package(v2_bad, "0.1.1").unwrap();
        assert!(matches!(
            validate_template_package_assets(&parsed_v2, Some(&cat_v2)),
            Err(CloudLibraryError::ForbiddenBlock(ref id)) if id == forbidden_v2
        ));
    }

    // Section containing core/pattern-ref or custom theme block must be rejected
    let custom_pkg: CloudTemplatePackageRawV1 = serde_json::from_value(json!({
        "schema_version": 1,
        "slug": "custom-theme-section",
        "title": "Custom Block",
        "kind": "page",
        "category": "hero",
        "assets": [],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "b1",
                "block_id": "starter/hero",
                "props": {}
            }]
        }
    }))
    .unwrap();
    let parsed_custom = parse_template_package(custom_pkg, "0.1.1").unwrap();
    assert!(matches!(
        validate_template_package_assets(&parsed_custom, Some(&cat)),
        Err(CloudLibraryError::InvalidBlockId(_))
    ));

    // Leaked 64-hex media ID in Media field must fail, whereas 64-hex inside Text is fine
    let leaked_pkg: CloudTemplatePackageRawV1 = serde_json::from_value(json!({
        "schema_version": 1,
        "slug": "leaked-media",
        "title": "Leaked Media",
        "kind": "section",
        "category": "hero",
        "assets": [],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "img-1",
                "block_id": "core/image",
                "props": { "image": sha('b') }
            }]
        }
    }))
    .unwrap();
    let parsed_leaked = parse_template_package(leaked_pkg, "0.1.1").unwrap();
    assert!(matches!(
        validate_template_package_assets(&parsed_leaked, Some(&cat)),
        Err(CloudLibraryError::LeakedLocalMediaId(ref id)) if id == "core/image"
    ));
}

#[test]
fn repeater_media_placeholders_validate_and_rewrite_cleanly() {
    let mut logo_item = FieldSpec::new(FieldType::Repeater, "items", "Logos");
    logo_item.fields = vec![FieldSpec::new(FieldType::Media, "logo", "Logo")];
    let cat = sample_catalog(&["core/section", "core/logo-strip"], vec![logo_item]);

    let raw: CloudTemplatePackageRawV1 = serde_json::from_value(json!({
        "schema_version": 1,
        "slug": "logos-row",
        "title": "Logos Row",
        "kind": "section",
        "category": "features",
        "assets": [{
            "key": "acme_logo",
            "url": "assets/acme.webp",
            "sha256": sha('c'),
            "mime_type": "image/webp"
        }],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "logos-1",
                "block_id": "core/logo-strip",
                "props": {
                    "items": [{ "logo": "$media:acme_logo" }]
                }
            }]
        }
    }))
    .unwrap();
    let pkg = parse_template_package(raw, "0.1.1").unwrap();
    let refs = validate_template_package_assets(&pkg, Some(&cat)).unwrap();
    assert_eq!(refs.len(), 1);
    assert!(refs.contains("acme_logo"));

    let local_id = sha('d');
    let map = BTreeMap::from([("acme_logo".to_owned(), local_id.clone())]);
    let rewritten = rewrite_document_media_placeholders(&pkg.document, &map).unwrap();
    assert_eq!(
        rewritten.blocks[0].props["items"][0]["logo"],
        Value::String(local_id)
    );
}

#[test]
fn compatibility_checks_dynamic_blocks_and_semver() {
    let cat = sample_catalog(&["core/section", "core/heading"], Vec::new());
    let ok = evaluate_item_compatibility(
        CloudTemplateKind::Section,
        &["core/section".into(), "core/heading".into()],
        Some("0.1.1"),
        "0.1.1",
        &cat,
    );
    assert!(ok.compatible && !ok.requires_newer_cms && ok.missing_blocks.is_empty());

    let missing = evaluate_item_compatibility(
        CloudTemplateKind::Page,
        &["core/section".into(), "core/future-grid".into()],
        Some("0.1.1"),
        "0.1.1",
        &cat,
    );
    assert!(!missing.compatible);
    assert_eq!(missing.missing_blocks, vec!["core/future-grid".to_owned()]);

    let newer = evaluate_item_compatibility(
        CloudTemplateKind::Section,
        &["core/section".into()],
        Some("0.2.0"),
        "0.1.1",
        &cat,
    );
    assert!(!newer.compatible && newer.requires_newer_cms);
}

#[test]
fn safe_cloud_url_blocks_traversal_and_cross_origin_ssrf() {
    let base = base_url();
    let rel = resolve_safe_cloud_asset_url(&base, "items/hero.json").unwrap();
    assert_eq!(
        rel.as_str(),
        "https://opendashcms.com/cloud-library/v1/items/hero.json"
    );
    let same = resolve_safe_cloud_asset_url(
        &base,
        "https://opendashcms.com/cloud-library/v1/previews/hero.webp",
    )
    .unwrap();
    assert_eq!(
        same.as_str(),
        "https://opendashcms.com/cloud-library/v1/previews/hero.webp"
    );

    for bad in [
        "https://evil.example/cloud-library/v1/items/hero.json",
        "http://opendashcms.com/cloud-library/v1/items/hero.json",
        "https://opendashcms.com/admin/secret",
        "../outside.json",
        "%2e%2e/outside.json",
        "//169.254.169.254/latest/meta-data",
        "https://user:pass@opendashcms.com/cloud-library/v1/items/a.json",
    ] {
        assert!(
            matches!(
                resolve_safe_cloud_asset_url(&base, bad),
                Err(CloudLibraryError::UnsafeAssetUrl)
            ),
            "expected UnsafeAssetUrl for {bad}"
        );
    }
}
