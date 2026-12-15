use serde_json::json;

use super::*;
use crate::theme::ThemeManifest;

#[test]
fn core_field_set_registry_registers_all_20_sets_and_passes_studio_validation() {
    let reg = core_field_set_registry();
    assert_eq!(reg.len(), 20);
    for (id, def) in reg {
        assert!(id.starts_with("core/"));
        assert!(!def.title.is_empty());
        assert!(is_core_field_set_msgid(def.title));
        crate::field_schema::validate_field_specs(
            &def.fields,
            crate::field_schema::FieldContext::StudioBlock,
        )
        .unwrap_or_else(|e| panic!("Core set {id} invalid: {e}"));
    }
    assert!(!is_core_field_set_msgid("Totally Custom Theme Label"));
}

#[test]
fn expands_scoped_and_flatten_directives_with_pick_omit_defaults_and_static_pruning() {
    let raw = r#"{
        "schema_version": 1,
        "id": "acme-shop/promo-grid",
        "title": "Promo Grid",
        "category": "marketing",
        "render": "render.html",
        "fields": [
            {
                "use_field_set": "core/product_query",
                "key": "query",
                "label": "Featured Query",
                "defaults": { "limit": 6, "on_sale_only": true },
                "omit": ["offset"]
            },
            {
                "use_field_set": "core/product_query",
                "key": "backup_query"
            },
            {
                "type": "radio_buttons",
                "key": "layout",
                "label": "Layout",
                "options": [{"value": "grid", "label": "Grid"}, {"value": "list", "label": "List"}],
                "default": "grid"
            },
            {
                "use_field_set": "core/grid_layout",
                "flatten": true,
                "label": "Layout Grid",
                "open_by_default": true,
                "field_conditions": {
                    "columns": [[{ "field": "layout", "op": "eq", "value": "grid" }]]
                }
            },
            {
                "use_field_set": "core/entry_card_display",
                "flatten": true,
                "omit": ["show_image"],
                "defaults": { "aspect_ratio": "4_3" }
            }
        ]
    }"#;

    let expanded = parse_block_schema_with_field_sets(raw, "acme-shop", None).unwrap();
    expanded.schema.validate("acme-shop").unwrap();

    // Two scoped query groups do not collide
    assert_eq!(expanded.schema.fields[0].key, "query");
    assert_eq!(expanded.schema.fields[1].key, "backup_query");
    // Scoped group with custom label does NOT mark group key itself, but marks inner core fields
    assert!(!expanded.field_set_origins.contains_key("query"));
    assert_eq!(
        expanded
            .field_set_origins
            .get("query.limit")
            .map(String::as_str),
        Some("core/product_query")
    );
    // Scoped group without custom label marks both group key and inner core fields
    assert_eq!(
        expanded
            .field_set_origins
            .get("backup_query")
            .map(String::as_str),
        Some("core/product_query")
    );

    // Flatten with label emits lowercase monotonic od_fs_acc_0 / od_fs_end_0
    let acc_idx = expanded
        .schema
        .fields
        .iter()
        .position(|f| f.key == "od_fs_acc_0")
        .unwrap();
    let end_idx = expanded
        .schema
        .fields
        .iter()
        .position(|f| f.key == "od_fs_end_0")
        .unwrap();
    assert!(acc_idx < end_idx);
    assert!(expanded.schema.fields[acc_idx].open_by_default);
    assert!(expanded.schema.fields[end_idx].endpoint);

    // Static pruning: `show_image` defaults to `true`, so `aspect_ratio` cond `show_image == true`
    // is pruned to `None`!
    let aspect = expanded
        .schema
        .fields
        .iter()
        .find(|f| f.key == "aspect_ratio")
        .unwrap();
    assert!(aspect.conditions.is_none());
    assert_eq!(aspect.default, Some(json!("4_3")));

    // Round-trip serialized expanded BlockSchema (containing od_fs_acc_0) through DB reload!
    let db_json = serde_json::to_string(&expanded.schema).unwrap();
    let reloaded: BlockSchema = serde_json::from_str(&db_json).unwrap();
    reloaded.validate("acme-shop").unwrap();
    assert_eq!(reloaded, expanded.schema);
}

#[test]
fn enforces_safety_rejections_cycles_responsive_in_scoped_and_dead_pruned_fields() {
    // 1. Omitting `query_mode` while keeping `include_ids` (`query_mode == manual`) leaves it unreachable
    let dead_field = r#"{
        "schema_version": 1, "id": "acme/bad", "title": "Bad", "category": "content", "render": "render.html",
        "fields": [{ "use_field_set": "core/entry_query", "flatten": true, "omit": ["query_mode"] }]
    }"#;
    assert!(parse_block_schema_with_field_sets(dead_field, "acme", None).is_err());

    // 2. Omitting `taxonomy_key` while keeping `term_ids` (taxonomy_from_field) is rejected
    let missing_tax = r#"{
        "schema_version": 1, "id": "acme/bad-tax", "title": "Bad", "category": "content", "render": "render.html",
        "fields": [{ "use_field_set": "core/term_query", "flatten": true, "omit": ["taxonomy_key"] }]
    }"#;
    assert!(parse_block_schema_with_field_sets(missing_tax, "acme", None).is_err());

    // 3. Scoped responsive set is rejected
    let scoped_resp = r#"{
        "schema_version": 1, "id": "acme/bad-scope", "title": "Bad", "category": "layout", "render": "render.html",
        "fields": [{ "use_field_set": "core/grid_layout", "key": "grid" }]
    }"#;
    assert!(parse_block_schema_with_field_sets(scoped_resp, "acme", None).is_err());

    // 4. Hand-authored od_fs_* key is rejected
    let sneaky_od_fs = r#"{
        "schema_version": 1, "id": "acme/sneaky", "title": "Bad", "category": "content", "render": "render.html",
        "fields": [{ "type": "accordion", "key": "od_fs_acc_0", "label": "Sneaky" }]
    }"#;
    assert!(parse_block_schema_with_field_sets(sneaky_od_fs, "acme", None).is_err());

    // 5. ThemeManifest cycle DFS detection & resolution
    let bad_theme: Result<ThemeManifest, _> = serde_json::from_value(json!({
        "manifest_version": 1,
        "theme_id": "acme",
        "name": "Acme",
        "version": "1.0.0",
        "block_field_sets": {
            "a": { "title": "A", "fields": [{ "use_field_set": "acme/b", "flatten": true }] },
            "b": { "title": "B", "fields": [{ "use_field_set": "acme/a", "flatten": true }] }
        }
    }));
    assert!(bad_theme.unwrap().validate_structural().is_err());

    let ok_theme: ThemeManifest = serde_json::from_value(json!({
        "manifest_version": 1,
        "theme_id": "acme",
        "name": "Acme",
        "version": "1.0.0",
        "block_field_sets": {
            "promo_header": {
                "title": "Promo Header",
                "fields": [
                    { "use_field_set": "core/section_header", "flatten": true, "omit": ["cta"] },
                    { "type": "color", "key": "badge_color", "label": "Badge Color" }
                ]
            }
        }
    }))
    .unwrap();
    ok_theme.validate_structural().unwrap();
    let sets = resolve_theme_field_sets(&ok_theme.theme_id, &ok_theme.block_field_sets).unwrap();
    let promo_block = r#"{
        "schema_version": 1, "id": "acme/hero", "title": "Hero", "category": "marketing", "render": "render.html",
        "fields": [{ "use_field_set": "acme/promo_header", "key": "header" }]
    }"#;
    let expanded = parse_block_schema_with_field_sets(promo_block, "acme", Some(&sets)).unwrap();
    assert_eq!(
        expanded
            .field_set_origins
            .get("header.heading")
            .map(String::as_str),
        Some("core/section_header")
    );
    assert!(
        !expanded
            .field_set_origins
            .contains_key("header.badge_color")
    );
}

#[test]
fn enforces_field_css_vars_and_updated_layout_set_bounds() {
    let reg = super::core_field_set_registry();
    let spacing = reg.get("core/box_spacing").expect("box_spacing");
    assert_eq!(spacing.fields[0].max, Some(256.0));
    assert_eq!(spacing.fields[1].min, Some(-128.0));
    assert_eq!(spacing.fields[1].max, Some(256.0));

    let bg = reg.get("core/background_media").expect("background_media");
    let fx = bg.fields.iter().find(|f| f.key == "bg_focal_x").unwrap();
    assert_eq!(fx.step, Some(1.0));
    assert_eq!(fx.unit, Some(crate::field_schema::CssUnit::Percent));

    let override_block = r#"{
        "schema_version": 1, "id": "acme/tile", "title": "Tile", "category": "layout", "render": "native",
        "fields": [{
            "use_field_set": "core/box_surface",
            "flatten": true,
            "field_css_vars": { "bg_color": "--od-tile-bg" }
        }]
    }"#;
    let parsed =
        super::super::parse_block_schema_with_field_sets(override_block, "acme", None).unwrap();
    let bg_spec = parsed
        .schema
        .fields
        .iter()
        .find(|f| f.key == "bg_color")
        .unwrap();
    assert_eq!(bg_spec.css_var.as_deref(), Some("--od-tile-bg"));

    let clear_theme: crate::theme::ThemeManifest = serde_json::from_value(json!({
        "manifest_version": 1,
        "theme_id": "acme",
        "name": "Acme",
        "version": "1.0.0",
        "block_field_sets": {
            "scoped_surface": {
                "title": "Surface",
                "fields": [{
                    "use_field_set": "core/box_surface",
                    "flatten": true,
                    "field_css_vars": { "bg_color": "" }
                }]
            }
        }
    }))
    .unwrap();
    let sets =
        resolve_theme_field_sets(&clear_theme.theme_id, &clear_theme.block_field_sets).unwrap();
    let cleared = serde_json::json!({
        "schema_version": 1, "id": "acme/box", "title": "Box", "category": "layout", "render": "native",
        "fields": [{ "use_field_set": "acme/scoped_surface", "key": "surface_group" }]
    });
    assert!(
        super::super::parse_block_schema_with_field_sets(&cleared.to_string(), "acme", Some(&sets))
            .is_ok()
    );

    for bad in [
        r#"{"schema_version":1,"id":"acme/b1","title":"B1","category":"layout","render":"native","fields":[{"use_field_set":"core/box_surface","key":"s","field_css_vars":{"bg_color":"--od-b"}}]}"#,
        r#"{"schema_version":1,"id":"acme/b2","title":"B2","category":"layout","render":"native","fields":[{"use_field_set":"core/box_surface","flatten":true,"field_css_vars":{"bg_color":"--theme-tile-bg"}}]}"#,
        r#"{"schema_version":1,"id":"acme/b3","title":"B3","category":"layout","render":"native","fields":[{"use_field_set":"core/section_header","flatten":true,"field_css_vars":{"heading":"--od-hdr"}}]}"#,
        r#"{"schema_version":1,"id":"acme/b4","title":"B4","category":"layout","render":"native","fields":[{"type":"repeater","key":"items","label":"Items","fields":[{"use_field_set":"core/box_surface","flatten":true,"field_css_vars":{"bg_color":"--od-it"}}]}]}"#,
    ] {
        assert!(
            super::super::parse_block_schema_with_field_sets(bad, "acme", None).is_err(),
            "expected err: {bad}"
        );
    }
}

#[test]
fn wave3_set_caps_and_button_draft_compatibility() {
    let reg = super::core_field_set_registry();
    let filter_bar = reg
        .get("core/taxonomy_filter_bar")
        .expect("taxonomy_filter_bar");
    assert_eq!(
        filter_bar
            .fields
            .iter()
            .find(|f| f.key == "filter_all_label")
            .unwrap()
            .max_chars,
        Some(60)
    );
    assert_eq!(
        filter_bar
            .fields
            .iter()
            .find(|f| f.key == "filter_all_url")
            .unwrap()
            .max_chars,
        Some(200)
    );
    let pagination = reg
        .get("core/pagination_controls")
        .expect("pagination_controls");
    assert_eq!(
        pagination
            .fields
            .iter()
            .find(|f| f.key == "prev_label")
            .unwrap()
            .max_chars,
        Some(512)
    );
    assert_eq!(
        pagination
            .fields
            .iter()
            .find(|f| f.key == "next_label")
            .unwrap()
            .max_chars,
        Some(512)
    );
    let empty_fb = reg.get("core/empty_fallback").expect("empty_fallback");
    assert_eq!(
        empty_fb
            .fields
            .iter()
            .find(|f| f.key == "empty_message")
            .unwrap()
            .max_chars,
        Some(512)
    );

    let btn_schema: BlockSchema = serde_json::from_value(json!({
        "schema_version": 1, "id": "core/button", "title": "Button", "category": "content", "render": "native",
        "fields": [
            { "type": "radio_buttons", "key": "link_source", "label": "Link Source", "options": [{"value":"custom","label":"Custom"}], "default": "custom" },
            { "type": "link", "key": "cta", "label": "CTA", "required": true },
            { "use_field_set": "core/cta_button", "flatten": true, "omit": ["link"] }
        ]
    }))
    .unwrap();
    let draft_btn = serde_json::from_value(json!({
        "link_source": "custom",
        "cta": { "url": "/contact", "label": "Go" },
        "icon": "",
        "icon_pos": "left"
    }))
    .unwrap();
    btn_schema
        .validate_values(&draft_btn, None)
        .expect("draft button with hidden icon_pos must validate");
}
