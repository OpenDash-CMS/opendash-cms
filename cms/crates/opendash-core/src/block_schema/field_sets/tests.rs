use serde_json::json;

use super::*;
use crate::block_schema::{normalize_legacy_block_props, normalize_legacy_block_props_for_schema};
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
fn legacy_normalizer_maps_all_wave1_props_idempotently() {
    let list_schema: BlockSchema = serde_json::from_value(json!({
        "schema_version": 1, "id": "core/list", "title": "List", "category": "content", "render": "native",
        "fields": [
            { "use_field_set": "core/entry_query", "flatten": true },
            { "use_field_set": "core/pagination_controls", "flatten": true, "omit": ["align"] },
            { "type": "range", "key": "columns", "label": "Columns", "min": 1, "max": 6, "step": 1, "responsive": true }
        ]
    }))
    .unwrap();
    let mut props = serde_json::from_value(json!({
        "page_size": 4,
        "entry_ids": [1, 2],
        "term_id": 7,
        "show_pagination": true,
        "columns": "4"
    }))
    .unwrap();
    normalize_legacy_block_props_for_schema("core/list", &list_schema, &mut props);
    assert_eq!(props.get("limit"), Some(&json!(4)));
    assert_eq!(props.get("include_ids"), Some(&json!([1, 2])));
    assert_eq!(props.get("term_ids"), Some(&json!([7])));
    assert_eq!(props.get("pagination_mode"), Some(&json!("numbers")));
    assert_eq!(props.get("columns"), Some(&json!(4)));
    assert!(!props.contains_key("term_id"));
    assert!(!props.contains_key("show_pagination"));
    let once = props.clone();
    normalize_legacy_block_props_for_schema("core/list", &list_schema, &mut props);
    assert_eq!(props, once);

    let mut loop_props = serde_json::from_value(json!({ "surface_style": "unstyled" })).unwrap();
    normalize_legacy_block_props("core/loop-item", &mut loop_props);
    assert_eq!(loop_props.get("surface"), Some(&json!("none")));
    assert!(!loop_props.contains_key("surface_style"));

    let mut rev_props =
        serde_json::from_value(json!({ "product_id": 0, "title": "Reviews" })).unwrap();
    normalize_legacy_block_props("core/product-reviews", &mut rev_props);
    assert_eq!(rev_props.get("source_mode"), Some(&json!("current")));
    assert_eq!(rev_props.get("heading"), Some(&json!("Reviews")));
    assert!(!rev_props.contains_key("product_id"));
    assert!(!rev_props.contains_key("title"));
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
fn wave2_legacy_normalizer_handles_responsive_slider_gallery_card_and_media_landscape() {
    let mut slider = serde_json::from_value(json!({
        "slides_per_view": { "desktop": "5", "mobile": "2" },
        "gap": "16",
        "autoplay_seconds": "5"
    }))
    .unwrap();
    normalize_legacy_block_props("core/slider", &mut slider);
    assert_eq!(
        slider.get("slides_per_view"),
        Some(&json!({ "desktop": 5, "mobile": 2 }))
    );
    assert_eq!(slider.get("gap"), Some(&json!(16)));
    assert_eq!(slider.get("autoplay_seconds"), Some(&json!(5)));

    let mut gallery = serde_json::from_value(json!({
        "columns": { "desktop": "4", "tablet": "2" },
        "gap": "24",
        "aspect_ratio": "landscape"
    }))
    .unwrap();
    normalize_legacy_block_props("core/gallery", &mut gallery);
    assert_eq!(
        gallery.get("columns"),
        Some(&json!({ "desktop": 4, "tablet": 2 }))
    );
    assert_eq!(gallery.get("gap"), Some(&json!(24)));
    assert_eq!(gallery.get("aspect_ratio"), Some(&json!("16_9")));

    let mut prod = serde_json::from_value(json!({ "aspect_ratio": "landscape" })).unwrap();
    normalize_legacy_block_props("core/product-list", &mut prod);
    assert_eq!(prod.get("aspect_ratio"), Some(&json!("4_3")));

    let mut card = serde_json::from_value(json!({
        "surface_style": "flat",
        "tone": "outline",
        "media_ratio": "landscape",
        "icon": { "name": "sparkles" }
    }))
    .unwrap();
    normalize_legacy_block_props("core/card", &mut card);
    assert_eq!(card.get("tone"), Some(&json!("default")));
    assert_eq!(card.get("surface"), Some(&json!("bordered")));
    assert_eq!(card.get("bg_color"), Some(&json!("transparent")));
    assert_eq!(card.get("aspect_ratio"), Some(&json!("16_9")));
    assert_eq!(card.get("icon"), Some(&json!("sparkles")));
    assert!(!card.contains_key("surface_style"));
    assert!(!card.contains_key("media_ratio"));
    let card_once = card.clone();
    normalize_legacy_block_props("core/card", &mut card);
    assert_eq!(card, card_once);

    let mut ghost_card = serde_json::from_value(json!({
        "surface_style": "elevated",
        "tone": "ghost"
    }))
    .unwrap();
    normalize_legacy_block_props("core/card", &mut ghost_card);
    assert_eq!(ghost_card.get("surface"), Some(&json!("none")));
    assert_eq!(ghost_card.get("tone"), Some(&json!("default")));
}
