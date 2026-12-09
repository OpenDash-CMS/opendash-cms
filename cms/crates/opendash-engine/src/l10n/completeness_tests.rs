use super::{metadata_projection::*, metadata_sources::*, registry::*};
use opendash_core::l10n::parse_po;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

fn view(locale: &str) -> AdminLocaleView {
    let mut snapshot = CatalogSnapshot::default();
    for (scope, domain, translated) in [
        (L10nScope::Core, "opendash", "Lưu"),
        (L10nScope::Theme, "example", "Lưu của theme"),
    ] {
        let catalog = parse_po(&format!("msgid \"Save\"\nmsgstr \"{translated}\"\n")).unwrap();
        snapshot.catalogs.insert(
            CatalogKey {
                scope,
                domain: domain.into(),
                locale: "vi".into(),
            },
            LoadedCatalog {
                catalog: Arc::new(catalog),
                sha256_etag: domain.into(),
                source: CatalogSource::PackageBundled,
            },
        );
    }
    AdminLocaleView::new(locale.into(), Arc::new(snapshot))
}

#[test]
fn projection_preserves_raw_values_tokens_domains_and_pointer_escaping() {
    let raw = json!({"a/b": {"~label": "Save"}, "label": "Save", "values": {"label": "Save"}, "schema_token": "unchanged"});
    let before = serde_json::to_vec(&raw).unwrap();
    let bindings = vec![MetadataBinding {
        pointer: "/a~1b/~0label".into(),
        scope: L10nScope::Theme,
        domain: "example".into(),
        msgid: "Save".into(),
        allow_core_fallback: false,
    }];
    let vi = project_admin_metadata(&raw, &bindings, &view("vi-vn"));
    assert_eq!(vi.labels["/a~1b/~0label"], "Lưu của theme");
    assert_eq!(vi.labels.len(), 1);
    assert_eq!(serde_json::to_vec(&raw).unwrap(), before);
    assert_eq!(
        project_admin_metadata(&raw, &bindings, &view("en")).labels["/a~1b/~0label"],
        "Save"
    );
    let mut missing = bindings;
    missing[0].domain = "unrelated".into();
    assert_eq!(
        project_admin_metadata(&raw, &missing, &view("vi")).labels["/a~1b/~0label"],
        "Save"
    );
    assert_eq!(pointer_segment("a/~b"), "a~1~0b");
}

#[test]
fn user_owned_metadata_and_authored_subtrees_have_no_bindings() {
    let packages = PackageSources::new();
    let user =
        json!({"owner":{"kind":"user"},"schema":{"label":"Save","fields":[{"label":"Save"}]}});
    assert!(metadata_sources(&user, &packages, None).is_empty());
    let core = json!({"owner":{"kind":"core"},"definition":{"label":"Save", "default":{"label":"Save"},"values":{"label":"Save"}}});
    let bindings = metadata_sources(&core, &packages, None);
    assert_eq!(bindings.len(), 1);
    assert_eq!(bindings[0].pointer, "/definition/label");
}

#[test]
fn complete_legacy_references_match_but_every_customization_is_literal() {
    let fixture: Value =
        serde_json::from_str(include_str!("references/starter-1.2.0-blocks.json")).unwrap();
    let index: Value =
        serde_json::from_str(include_str!("references/reference-index.json")).unwrap();
    assert_eq!(fixture["schemas"].as_array().unwrap().len(), 10);
    assert_eq!(index["references"].as_array().unwrap().len(), 10);
    let mut packages = PackageSources::new();
    packages.insert(
        ("theme".into(), "opendash-starter".into()),
        PackageSource {
            scope: L10nScope::Theme,
            domain: "opendash-starter".into(),
            version: "1.2.0".into(),
            schemas: Arc::new(BTreeMap::new()),
            field_set_origins: Arc::new(BTreeMap::new()),
        },
    );
    for source in fixture["schemas"].as_array().unwrap() {
        let schema: opendash_core::block_schema::BlockSchema =
            serde_json::from_value(source.clone()).unwrap();
        let canonical = serde_json::to_value(schema).unwrap();
        let raw = json!({"owner_kind":"theme","owner_id":"opendash-starter","schema":canonical});
        let sources = metadata_sources(&raw, &packages, None);
        assert!(!sources.is_empty(), "reference failed: {}", source["id"]);
        assert!(sources.iter().all(|s| s.domain == "opendash-starter"));
        let mut modified = raw.clone();
        modified["schema"]["title"] = json!("My title");
        assert!(metadata_sources(&modified, &packages, None).is_empty());
        let mut owner = raw.clone();
        owner["owner_kind"] = json!("user");
        assert!(metadata_sources(&owner, &packages, None).is_empty());
        let mut values = raw.clone();
        values["schema"]["fields"][0]["help"] = json!("Save");
        assert!(metadata_sources(&values, &packages, None).is_empty());
    }
}

#[test]
fn migrated_core_references_are_parseable_and_require_complete_descriptor_equality() {
    let references: Value =
        serde_json::from_str(include_str!("references/core-descriptors-baseline.json")).unwrap();
    assert_eq!(references["references"].as_array().unwrap().len(), 2);
    for entry in references["references"].as_array().unwrap() {
        let descriptor: opendash_core::content::ContentTypeDefinition =
            serde_json::from_value(entry["descriptor"].clone()).unwrap();
        let mut raw = json!({"owner":{"kind":"core"}, "descriptor":descriptor});
        assert!(super::metadata_references::core_descriptor_label(&raw).is_some());
        raw["descriptor"]["label"] = json!("Save");
        assert!(super::metadata_references::core_descriptor_label(&raw).is_none());
    }
    // Post-0081 Core 'post' retains DB-seeded label "Bài viết" alongside ContentSupport::Excerpt
    // and must continue resolving to canonical English msgid "Posts".
    let post_0081 = json!({
        "owner": {"kind": "core"},
        "descriptor": {
            "key": "post",
            "label": "Bài viết",
            "singular_label": null,
            "description": null,
            "settings": {
                "public": true,
                "has_archive": true,
                "publication": "draft_publish",
                "supports": ["editor", "featured_image", "excerpt"],
                "hierarchical": false,
                "archive_per_page": 20
            }
        }
    });
    assert_eq!(
        super::metadata_references::core_descriptor_label(&post_0081),
        Some(("/descriptor/label", "Posts".to_owned()))
    );
    let mut customized_post = post_0081;
    customized_post["descriptor"]["label"] = json!("News");
    assert!(super::metadata_references::core_descriptor_label(&customized_post).is_none());
}

#[test]
fn core_taxonomy_signature_preserves_custom_and_user_owned_labels() {
    let raw = json!({"key":"category","label":"Category","hierarchical":true,"public":true,
        "settings":{},"content_types":["post"],"version":1,"owner":{"kind":"core"},
        "provider_status":"active","declaration_state":"declared"});
    assert_eq!(
        super::metadata_references::core_taxonomy_label(&raw).as_deref(),
        Some("Category")
    );
    for (pointer, value) in [
        ("/label", json!("Save")),
        ("/owner/kind", json!("user")),
        ("/version", json!(2)),
        ("/content_types", json!(["page", "post"])),
    ] {
        let mut changed = raw.clone();
        *changed.pointer_mut(pointer).unwrap() = value;
        assert!(
            super::metadata_references::core_taxonomy_label(&changed).is_none(),
            "{pointer}"
        );
    }
}

#[test]
fn native_extraction_includes_markers_finite_tables_and_correct_package_domain() {
    let root = std::env::temp_dir().join(format!("od_i18n_extract_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("theme/blocks/x")).unwrap();
    std::fs::write(
        root.join("theme/theme.json"),
        r#"{"theme_id":"demo","text_domain":"demo"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("theme/blocks/x/block.json"),
        r#"{"title":"Save","fields":[{"label":"Nested","default":{"label":"Authored"}}]}"#,
    )
    .unwrap();
    std::fs::write(root.join("theme/render.html"), "{{ __('Package only') }}").unwrap();
    std::fs::write(root.join("core.ts"), "const label = N__('Core only');").unwrap();
    std::fs::write(
        root.join("tinyMceMessages.json"),
        r#"{"messages":{"Finite key":"Nhãn"}}"#,
    )
    .unwrap();
    let pot = root.join("out.pot");
    super::extract::run_extract_cli(&root, &pot, Some("demo")).unwrap();
    let text = std::fs::read_to_string(&pot).unwrap();
    assert!(text.contains("Package only") && text.contains("Nested"));
    assert!(
        !text.contains("Authored") && !text.contains("Core only") && !text.contains("Finite key")
    );
    super::extract::run_extract_cli(&root, &pot, Some("opendash")).unwrap();
    let text = std::fs::read_to_string(&pot).unwrap();
    assert!(text.contains("Core only") && text.contains("Finite key"));
    assert!(!text.contains("Package only"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn host_provenance_is_not_serialized_and_guest_codes_never_establish_trust() {
    use super::error_policy::{
        ErrorLocalizationPolicy, plugin_error_response, runtime_error_is_core,
    };
    use axum::{http::StatusCode, response::IntoResponse};
    let host = plugin_error_response(
        (StatusCode::BAD_REQUEST, "Cần đăng nhập.").into_response(),
        Some("disabled"),
        true,
    );
    assert!(
        matches!(host.extensions().get::<ErrorLocalizationPolicy>(), Some(ErrorLocalizationPolicy::CoreJson { pointers }) if pointers == &["/error"])
    );
    let guest = plugin_error_response(
        (StatusCode::BAD_REQUEST, "Cần đăng nhập.").into_response(),
        Some("auth.unauthorized"),
        false,
    );
    assert!(matches!(
        guest.extensions().get::<ErrorLocalizationPolicy>(),
        Some(ErrorLocalizationPolicy::Opaque)
    ));
    assert_eq!(guest.status(), StatusCode::BAD_REQUEST);
    assert!(runtime_error_is_core(&crate::plugin::PluginError::Disabled));
    assert!(!runtime_error_is_core(
        &crate::plugin::PluginError::InvalidOutput("Cần đăng nhập.".into())
    ));
    let result = crate::plugin::manager::PluginRunResponse {
        core_origin: true,
        success: false,
        data: None,
        error: Some("Host error".into()),
        code: Some("disabled".into()),
        correlation_id: "test".into(),
        confirmation: None,
    };
    assert!(
        serde_json::to_value(result)
            .unwrap()
            .get("core_origin")
            .is_none()
    );
}

#[test]
fn before_save_execution_failure_carries_origin_through_the_http_veto_adapter() {
    use super::error_policy::{ErrorLocalizationPolicy, HostErrorCode, veto_response};
    for origin in [false, true] {
        let result = crate::plugin::manager::PluginRunResponse {
            core_origin: origin,
            success: false,
            data: None,
            error: Some("Cần đăng nhập.".into()),
            code: Some("required_field_missing".into()),
            correlation_id: "test".into(),
            confirmation: None,
        };
        let veto = crate::hooks::ContentBeforeSaveVeto::from_run_failure(result);
        assert_eq!(veto.core_origin, origin);
        assert_eq!(veto.message, "Cần đăng nhập.");
        let response = veto_response(veto, axum::http::HeaderMap::new());
        match response
            .extensions()
            .get::<ErrorLocalizationPolicy>()
            .unwrap()
        {
            ErrorLocalizationPolicy::CoreJson { pointers } => {
                assert_eq!(pointers.contains(&"/message".to_owned()), origin)
            }
            other => panic!("Unexpected policy {other:?}"),
        }
        assert_eq!(
            response.extensions().get::<HostErrorCode>().unwrap().0,
            if origin {
                "revision.required_field_missing"
            } else {
                "hook.before_save_veto"
            }
        );
    }
}
