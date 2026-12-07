use super::v3_blocks_test::{v3_locale, v3_site, v3_td, v3_tpl_ctx};
use super::*;
use crate::content_render::{EntryView, FieldView};
use opendash_core::{
    content::{
        ContentTypeDefinition, EffectiveContentSchema, EffectiveFieldEntry, EffectiveFieldStatus,
    },
    field_schema::{FieldSpec, FieldType},
    registry::{DeclarationState, OwnedDescriptor, ProviderStatus, ResourceOwner},
};

fn make_spec(key: &str, label: &str, field_type: FieldType, multiple: bool) -> EffectiveFieldEntry {
    let mut def = FieldSpec::new(field_type, key, label);
    def.multiple = multiple;
    EffectiveFieldEntry {
        definition: def,
        owner: ResourceOwner::Core,
        source_id: "test".into(),
        effective_status: EffectiveFieldStatus::Active,
    }
}

#[test]
fn v3_entry_field_affixes_tone_badges_fallback_and_isolation() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let (site, loc) = (v3_site(), v3_locale());
    let (empty_menus, empty_parts) = (BTreeMap::new(), BTreeMap::new());

    let sub_notes = FieldSpec::new(FieldType::Text, "notes", "Notes");
    let mut group_spec = make_spec("specs", "Specs", FieldType::Group, false);
    group_spec.definition.fields = vec![sub_notes];

    let long_urgent = format!("URGENT {}", "x".repeat(320));
    let mut hidden_spec = make_spec("internal_note", "Internal", FieldType::Text, false);
    hidden_spec.definition.acl =
        Some(serde_json::from_value(json!({ "public_exposure": "private" })).unwrap());

    let mut fields = BTreeMap::new();
    fields.insert(
        "long_status".into(),
        make_spec("long_status", "Status", FieldType::Text, false),
    );
    fields.insert(
        "bool_flag".into(),
        make_spec("bool_flag", "Active", FieldType::Boolean, false),
    );
    fields.insert(
        "tags".into(),
        make_spec("tags", "Tags", FieldType::Select, true),
    );
    fields.insert(
        "ext_link".into(),
        make_spec("ext_link", "Website", FieldType::Link, false),
    );
    fields.insert("specs".into(), group_spec);
    fields.insert(
        "empty_pub".into(),
        make_spec("empty_pub", "Empty", FieldType::Text, false),
    );
    fields.insert(
        "api_key".into(),
        make_spec("api_key", "Secret", FieldType::Secret, false),
    );
    fields.insert("internal_note".into(), hidden_spec);

    let ct_def = ContentTypeDefinition {
        key: "service".into(),
        label: "Service".into(),
        singular_label: None,
        description: None,
        settings: Default::default(),
    };
    let schema = EffectiveContentSchema {
        base: OwnedDescriptor {
            owner: ResourceOwner::User,
            status: ProviderStatus::Active,
            declaration_state: DeclarationState::Declared,
            descriptor: ct_def,
        },
        base_version: 1,
        attached_groups: vec![],
        effective_fields: fields,
        ui_fields: vec![],
        schema_token: "tok".into(),
    };
    let entry = EntryView {
        id: 1,
        type_key: "service".into(),
        title: "Root Canal".into(),
        fields: BTreeMap::from([
            ("long_status".into(), json!(long_urgent)),
            ("bool_flag".into(), json!(true)),
            ("tags".into(), json!(["V", "Spicy"])),
            (
                "ext_link".into(),
                json!({ "url": "https://clinic.test/book", "label": "Book" }),
            ),
            ("specs".into(), json!({ "notes": "15 mins" })),
            ("api_key".into(), json!("TOP-SECRET")),
        ]),
        field_list: vec![FieldView {
            key: "fallback_list_key".into(),
            label: "Meta".into(),
            field_type: "text",
            is_entry_content: false,
            text: "15".into(),
            media: None,
            gallery: vec![],
            link: None,
        }],
        ..Default::default()
    };

    let render_single = |children: Vec<BlockNode>, with_schema: bool, in_loop: bool| {
        let doc = if in_loop {
            doc_in_section(
                "s",
                "r",
                "c",
                vec![node(
                    "al",
                    "core/archive-loop",
                    json!({}),
                    vec![node("li", "core/loop-item", json!({}), children)],
                )],
            )
        } else {
            doc_in_section("s", "r", "c", children)
        };
        let archive = [entry.clone()];
        let mut td = v3_td(
            &site,
            &loc,
            &empty_menus,
            if in_loop { &archive } else { &[] },
            &[],
            None,
        );
        td.entry = Some(&entry);
        td.entry_schema = with_schema.then_some(&schema);
        let ctx = v3_tpl_ctx(&empty_parts, &td);
        render_builder_with_template_context(
            &state,
            &doc,
            false,
            &BTreeMap::new(),
            &BTreeMap::new(),
            Some(&ctx),
        )
        .unwrap()
    };

    let map = format!("{long_urgent}:danger\na=b:success");
    let res_long = render_single(
        vec![node(
            "ef1",
            "core/entry-field",
            json!({
                "field_key": "long_status", "display_format": "badge",
                "badge_tone_map": map, "prefix": "Status: ", "suffix": " <x>"
            }),
            vec![],
        )],
        true,
        true,
    );
    assert!(res_long.html.contains("bg-rose-500/10"));
    assert!(res_long.html.contains("Status: URGENT "));
    assert!(res_long.html.contains("… &lt;x&gt;</span>"));

    let res_bool = render_single(
        vec![node(
            "ef2",
            "core/entry-field",
            json!({ "field_key": "bool_flag", "display_format": "badge", "badge_tone_map": "true:success\nfalse:danger" }),
            vec![],
        )],
        true,
        false,
    );
    assert!(res_bool.html.contains("bg-emerald-500/10"));

    let res_pills = render_single(
        vec![node(
            "ef3",
            "core/entry-field",
            json!({
                "field_key": "tags", "display_format": "badge",
                "badge_tone_map": "V:success, Spicy:warning", "prefix": "[", "suffix": "]"
            }),
            vec![],
        )],
        true,
        false,
    );
    assert!(res_pills.html.contains("bg-emerald-500/10"));
    assert!(res_pills.html.contains("bg-amber-500/10"));
    assert!(
        res_pills
            .html
            .contains("<span>[</span><span class=\"inline-flex")
    );
    assert!(res_pills.html.contains("</span><span>]</span>"));

    let res_link_grp = render_single(
        vec![
            node(
                "ef4",
                "core/entry-field",
                json!({ "field_key": "ext_link", "display_format": "badge", "badge_tone": "contrast", "prefix": "Go: " }),
                vec![],
            ),
            node(
                "ef5",
                "core/entry-field",
                json!({ "field_key": "specs", "prefix": "$", "badge_tone": "danger" }),
                vec![],
            ),
        ],
        true,
        false,
    );
    assert!(
        res_link_grp
            .html
            .contains("href=\"https://clinic.test/book\"")
    );
    assert!(
        res_link_grp
            .html
            .contains("bg-od-contrast text-od-contrast-text")
    );
    assert!(res_link_grp.html.contains("Go: Book</a>"));
    assert!(!res_link_grp.html.contains("$15 mins"));

    let res_fb = render_single(
        vec![
            node(
                "ef6",
                "core/entry-field",
                json!({ "field_key": "empty_pub", "prefix": "$", "fallback": "Call <clinic>" }),
                vec![],
            ),
            node(
                "ef7",
                "core/entry-field",
                json!({ "field_key": "api_key", "fallback": "LEAK" }),
                vec![],
            ),
            node(
                "ef8",
                "core/entry-field",
                json!({ "field_key": "internal_note", "fallback": "ACL-LEAK" }),
                vec![],
            ),
        ],
        true,
        false,
    );
    assert!(
        res_fb
            .html
            .contains("<span class=\"text-od-muted\">Call &lt;clinic&gt;</span>")
    );
    assert!(!res_fb.html.contains("$Call"));
    assert!(!res_fb.html.contains("LEAK"));
    assert!(!res_fb.html.contains("TOP-SECRET"));

    let res_no_schema = render_single(
        vec![node(
            "ef9",
            "core/entry-field",
            json!({ "field_key": "fallback_list_key", "display_format": "badge", "badge_tone": "primary", "suffix": " mins" }),
            vec![],
        )],
        false,
        false,
    );
    assert!(
        res_no_schema
            .html
            .contains("bg-od-primary/10 text-od-primary")
    );
    assert!(res_no_schema.html.contains("15 mins</span>"));
}
