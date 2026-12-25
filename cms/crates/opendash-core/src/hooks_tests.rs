use super::*;
use serde_json::json;

#[test]
fn creates_canonical_hook_envelope() {
    let env = HookEnvelope::new(
        HookEvent::PageAfterSave,
        123,
        "evt_001",
        json!({ "block_type": "sample-theme/hero-banner" }),
    );
    assert_eq!(env.event.as_str(), "page/after_save");
    assert_eq!(env.correlation_id, "evt_001");
    let json = serde_json::to_value(&env).unwrap();
    assert_eq!(json["event"], "page/after_save");
    assert_eq!(json["occurred_at_ms"], 123);
    assert_eq!(serde_json::from_value::<HookEnvelope>(json).unwrap(), env);
}

#[test]
fn spec2_events_helpers_and_envelope_v2_roundtrip() {
    let cases = [
        (HookEvent::PageAfterSave, "page/after_save", false, false),
        (
            HookEvent::ContentBeforeSave,
            "content/before_save",
            false,
            false,
        ),
        (
            HookEvent::ContentAfterSave,
            "content/after_save",
            false,
            false,
        ),
        (
            HookEvent::ContentAfterDelete,
            "content/after_delete",
            false,
            true,
        ),
        (
            HookEvent::ContentAfterPublish,
            "content/after_publish",
            false,
            true,
        ),
        (
            HookEvent::ContentAfterUnpublish,
            "content/after_unpublish",
            false,
            true,
        ),
        (
            HookEvent::ContactAfterSubmit,
            "contact/after_submit",
            false,
            true,
        ),
        (
            HookEvent::PluginAfterEnable,
            "plugin/after_enable",
            false,
            true,
        ),
        (
            HookEvent::PluginAfterDisable,
            "plugin/after_disable",
            false,
            true,
        ),
        (
            HookEvent::SettingsAfterSave,
            "settings/after_save",
            false,
            true,
        ),
        (
            HookEvent::ThemeAfterActivate,
            "theme/after_activate",
            false,
            true,
        ),
        (
            HookEvent::FilterContentPrepareSave,
            "filter:content/prepare_save",
            true,
            false,
        ),
        (
            HookEvent::FilterContactBeforeSubmit,
            "filter:contact/before_submit",
            true,
            false,
        ),
        (HookEvent::FilterSeoHead, "filter:seo/head", true, false),
        (HookEvent::FilterEntryView, "filter:entry/view", true, false),
        (
            HookEvent::FilterRenderHead,
            "filter:render/head",
            true,
            false,
        ),
        (
            HookEvent::FilterRenderFooter,
            "filter:render/footer",
            true,
            false,
        ),
        (
            HookEvent::FilterRenderSlot,
            "filter:render/slot",
            true,
            false,
        ),
    ];
    for (ev, s, is_filter, is_async) in cases {
        assert_eq!(ev.as_str(), s);
        assert_eq!(ev.is_filter(), is_filter);
        assert_eq!(ev.is_async_hook(), is_async);
        let serialized = serde_json::to_value(ev).unwrap();
        assert_eq!(serialized, Value::String(s.to_string()));
        assert_eq!(serde_json::from_value::<HookEvent>(serialized).unwrap(), ev);
    }

    let env2 = PluginEnvelopeV2::new(
        EnvelopeKind::Hook,
        "content/after_publish",
        999,
        "corr_123",
        Some("vi".into()),
        ExecutionPrincipal::Editor,
        1,
        json!({ "entry_id": 42 }),
    );
    assert_eq!(env2.envelope_version, 2);
    let raw = serde_json::to_value(&env2).unwrap();
    assert_eq!(raw["envelope_version"], 2);
    assert_eq!(raw["principal"], "editor");
    assert_eq!(raw["kind"], "hook");
    assert_eq!(
        serde_json::from_value::<PluginEnvelopeV2>(raw).unwrap(),
        env2
    );
}

#[test]
fn wave1_events_all_roundtrip_and_rbac_helpers() {
    assert_eq!(HookEvent::ALL.len(), 50);
    let mut seen = std::collections::BTreeSet::new();
    for &ev in HookEvent::ALL {
        let wire = ev.as_str();
        assert!(seen.insert(wire), "duplicate HookEvent wire name: {wire}");
        assert_eq!(HookEvent::from_str(wire), Some(ev));
        assert_eq!(ev.is_filter(), wire.starts_with("filter:"));
    }
    assert!(HookEvent::FilterAdminLoginSlot.is_wave1_v071());
    assert!(HookEvent::AuthAfterLogin.is_wave1_v071());
    assert!(HookEvent::MailSendFailed.is_wave1_v071());
    assert!(!HookEvent::FilterSeoHead.is_wave1_v071());
    assert!(HookEvent::FilterAdminLoginSlot.requires_v071_host());

    assert!(HookExecutionMode::FilterAdminUi.skips_db_execution_logs());
    assert!(HookExecutionMode::FilterAuthGuard.skips_db_execution_logs());
    assert!(HookExecutionMode::FilterMailBeforeSend.skips_db_execution_logs());
    assert!(!HookExecutionMode::AsyncPostCommit.skips_db_execution_logs());

    let manifest = crate::plugin::PluginManifest::from_json_str(
        &serde_json::json!({
            "id": "wave1-tester",
            "name": "Wave 1 Tester",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": "0.7.1",
            "actions": [
                { "id": "editor_act", "required_role": "editor", "capabilities": ["content_read"] },
                { "id": "admin_act", "required_role": "admin", "capabilities": ["content_read"] }
            ],
            "filters": ["filter:admin/login_slot", "filter:mail/before_send"]
        })
        .to_string(),
    )
    .expect("valid v0.7.1 manifest");

    assert!(
        manifest
            .action_allowed_for_role("editor_act", crate::content::FieldRole::Editor)
            .is_some()
    );
    assert!(
        manifest
            .action_allowed_for_role("editor_act", crate::content::FieldRole::Admin)
            .is_some()
    );
    assert!(
        manifest
            .action_allowed_for_role("admin_act", crate::content::FieldRole::Editor)
            .is_none()
    );
    assert!(
        manifest
            .action_allowed_for_role("admin_act", crate::content::FieldRole::Admin)
            .is_some()
    );

    let low_ver = serde_json::json!({
        "id": "too-low",
        "name": "Too Low",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": "0.7.0",
        "filters": ["filter:admin/login_slot"]
    });
    assert!(crate::plugin::PluginManifest::from_json_str(&low_ver.to_string()).is_err());
}

#[test]
fn admin_ui_slots_validators_enforce_security_invariants() {
    use crate::admin_ui_slots::*;

    // URL validation: allow_hash = false permits / and https://, rejects http://, //, javascript:
    assert_eq!(
        validate_safe_admin_slot_url("/sso/oidc", false).unwrap(),
        ("/sso/oidc".to_string(), None)
    );
    assert_eq!(
        validate_safe_admin_slot_url("https://auth.example.com/login", false).unwrap(),
        (
            "https://auth.example.com/login".to_string(),
            Some("auth.example.com".to_string())
        )
    );
    for bad in [
        "",
        "http://insecure.example.com",
        "javascript:alert(1)",
        "//evil.example.com",
        "data:text/html,hi",
        "https://user:pass@example.com/",
        "#/posts",
    ] {
        assert!(
            validate_safe_admin_slot_url(bad, false).is_err(),
            "expected error for {bad}"
        );
    }

    // allow_hash = true permits / and #/, rejects external https://
    assert_eq!(
        validate_safe_admin_slot_url("#/posts/10", true).unwrap(),
        ("#/posts/10".to_string(), None)
    );
    assert!(validate_safe_admin_slot_url("https://example.com/", true).is_err());

    // Forbid inside_form and primary button variant on login slots
    assert!(
        serde_json::from_value::<AdminLoginSlotItem>(serde_json::json!({
            "kind": "text",
            "position": "inside_form",
            "text": "no"
        }))
        .is_err()
    );
    assert!(
        serde_json::from_value::<AdminLoginSlotItem>(serde_json::json!({
            "kind": "link_button",
            "label": "Fake Login",
            "href": "/auth",
            "variant": "primary"
        }))
        .is_err()
    );
    assert_eq!(percent_encode_url_segment("a b/c?d"), "a%20b%2Fc%3Fd");
}

#[test]
fn wave2_events_gates_modes_and_taxonomy_field_acls() {
    use crate::content::{
        AttachedFieldGroupSnapshot, EffectiveTermSchema, FieldRole, PublicExposure,
        TaxonomyDeclaration, TaxonomyDefinition, TaxonomySettings,
    };
    use crate::field_schema::{FieldSpec, FieldType};
    use crate::hooks::ExtensionOwnerKind;
    use crate::plugin::{
        PluginManifest, plugin_can_read_term_field_for_owner, plugin_can_write_term_field_for_owner,
    };
    use crate::registry::{
        DeclarationState, FieldGroupDomain, FieldGroupPresentation, FieldGroupStatus,
        ProviderStatus, ResourceOwner,
    };
    use crate::theme::ThemeFunctionsSpec;

    for ev in [
        HookEvent::ContentAfterTrash,
        HookEvent::ContentAfterRestore,
        HookEvent::FilterContentRenderHtml,
        HookEvent::FilterNavMenuItems,
        HookEvent::FilterMediaBeforeUpload,
        HookEvent::MediaAfterUpload,
        HookEvent::MediaAfterDelete,
        HookEvent::FilterTaxonomyPrepareSave,
        HookEvent::TaxonomyAfterSave,
        HookEvent::TaxonomyAfterDelete,
        HookEvent::FilterSeoRobotsTxt,
        HookEvent::FilterSeoSitemapEntries,
        HookEvent::FilterPublicNotFound,
    ] {
        assert!(!ev.is_wave1_v071());
        assert!(ev.is_wave2_v071());
        assert!(ev.requires_v071_host());
    }

    for mode in [
        HookExecutionMode::FilterPublicEdge,
        HookExecutionMode::FilterSeoSitemap,
        HookExecutionMode::FilterMediaBeforeUpload,
        HookExecutionMode::FilterTaxonomyPrepareSave,
    ] {
        assert!(mode.skips_db_execution_logs());
    }

    let ok_manifest = PluginManifest::from_json_str(
        &json!({
            "id": "w2-plug",
            "name": "W2 Plug",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": "0.7.1",
            "permissions": {
                "taxonomy_read": true,
                "taxonomy_write": true
            },
            "filters": ["filter:taxonomy/prepare_save", "filter:seo/robots_txt"],
            "hooks": ["media/after_upload"]
        })
        .to_string(),
    )
    .expect("valid wave2 manifest");
    assert!(
        PluginManifest::from_json_str(
            &json!({
                "id": "w2-bad-ver",
                "name": "Bad",
                "version": "1.0.0",
                "api_version": 1,
                "manifest_schema": 4,
                "min_host_version": "0.7.0",
                "filters": ["filter:seo/sitemap_entries"]
            })
            .to_string()
        )
        .is_err()
    );
    assert!(
        ThemeFunctionsSpec::from_json_str(
            &json!({
                "api_version": 1,
                "min_host_version": "0.7.0",
                "filters": ["filter:nav/menu_items"]
            })
            .to_string()
        )
        .is_err()
    );

    let make_schema = |public: bool| {
        let mut pub_field = FieldSpec::new_simple("badge", "Badge", FieldType::Text);
        pub_field.min_view_role = Some(FieldRole::Editor);
        pub_field.min_edit_role = Some(FieldRole::Admin);
        pub_field.public_exposure = PublicExposure::Public;

        let mut priv_own = FieldSpec::new_simple("own_note", "Own", FieldType::Text);
        priv_own.min_view_role = Some(FieldRole::Editor);
        priv_own.min_edit_role = Some(FieldRole::Editor);
        priv_own.public_exposure = PublicExposure::Private;

        let mut priv_other = FieldSpec::new_simple("other_note", "Other", FieldType::Text);
        priv_other.min_view_role = Some(FieldRole::Editor);
        priv_other.min_edit_role = Some(FieldRole::Editor);
        priv_other.public_exposure = PublicExposure::Private;

        let decl = TaxonomyDeclaration {
            key: "category".into(),
            label: "Category".into(),
            hierarchical: true,
            public,
            settings: TaxonomySettings::default(),
            version: 1,
        };
        let def = TaxonomyDefinition {
            key: decl.key.clone(),
            label: decl.label.clone(),
            hierarchical: decl.hierarchical,
            public: decl.public,
            settings: decl.settings.clone(),
            version: 1,
            owner: ResourceOwner::Core,
            provider_status: ProviderStatus::Active,
            declaration_state: DeclarationState::Declared,
        };
        let groups = vec![
            AttachedFieldGroupSnapshot {
                group_id: "g_pub".into(),
                owner: ResourceOwner::Plugin("other-plugin".into()),
                local_key: "g_pub".into(),
                title: "Pub".into(),
                description: String::new(),
                domain: FieldGroupDomain::TaxonomyTerm,
                location: Default::default(),
                presentation: FieldGroupPresentation::default(),
                active: true,
                fields: vec![pub_field, priv_other],
                status: FieldGroupStatus::Active,
                association_state: DeclarationState::Declared,
                version: 1,
            },
            AttachedFieldGroupSnapshot {
                group_id: "g_own".into(),
                owner: ResourceOwner::Plugin("w2-plug".into()),
                local_key: "g_own".into(),
                title: "Own".into(),
                description: String::new(),
                domain: FieldGroupDomain::TaxonomyTerm,
                location: Default::default(),
                presentation: FieldGroupPresentation::default(),
                active: true,
                fields: vec![priv_own],
                status: FieldGroupStatus::Active,
                association_state: DeclarationState::Declared,
                version: 1,
            },
        ];
        EffectiveTermSchema::assemble(def, groups).expect("valid term schema")
    };

    let public_schema = make_schema(true);
    let private_schema = make_schema(false);
    assert!(plugin_can_read_term_field_for_owner(
        ExtensionOwnerKind::Plugin,
        &ok_manifest,
        None,
        FieldRole::Editor,
        &public_schema,
        "badge"
    ));
    assert!(!plugin_can_write_term_field_for_owner(
        ExtensionOwnerKind::Plugin,
        &ok_manifest,
        None,
        FieldRole::Editor,
        &public_schema,
        "badge"
    ));
    assert!(plugin_can_write_term_field_for_owner(
        ExtensionOwnerKind::Plugin,
        &ok_manifest,
        None,
        FieldRole::Admin,
        &public_schema,
        "badge"
    ));
    assert!(plugin_can_read_term_field_for_owner(
        ExtensionOwnerKind::Plugin,
        &ok_manifest,
        None,
        FieldRole::Editor,
        &private_schema,
        "own_note"
    ));
    assert!(!plugin_can_read_term_field_for_owner(
        ExtensionOwnerKind::Plugin,
        &ok_manifest,
        None,
        FieldRole::Editor,
        &public_schema,
        "other_note"
    ));
    assert!(plugin_can_read_term_field_for_owner(
        ExtensionOwnerKind::Theme,
        &ok_manifest,
        None,
        FieldRole::Editor,
        &public_schema,
        "badge"
    ));
    assert!(!plugin_can_read_term_field_for_owner(
        ExtensionOwnerKind::Theme,
        &ok_manifest,
        None,
        FieldRole::Editor,
        &private_schema,
        "badge"
    ));
}
