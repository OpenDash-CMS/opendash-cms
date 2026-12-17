//! Repeatable in-process projection/serialization measurements; no network/SQL is involved.
use super::{metadata_projection::*, metadata_sources::*};
use opendash_core::{
    block_schema::BlockSchema,
    field_schema::{FieldContext, FieldSpec, validate_field_specs},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

fn measure(
    raw: &[Value],
    packages: &PackageSources,
    view: &AdminLocaleView,
    overlay: bool,
) -> Value {
    let mut samples = Vec::new();
    let mut bytes = 0;
    let mut keys = 0;
    for _ in 0..41 {
        let start = Instant::now();
        let mut result = raw.to_vec();
        keys = 0;
        if overlay {
            for item in &mut result {
                let sources = metadata_sources(item, packages, None);
                let display = project_admin_metadata(item, &sources, view);
                keys += display.labels.len();
                item["display_i18n"] = serde_json::to_value(display).unwrap();
            }
        }
        bytes = std::hint::black_box(serde_json::to_vec(&result).unwrap()).len();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    json!({"p50_ms":samples[20], "p95_ms":samples[38], "bytes":bytes, "overlay_keys":keys, "projection_sql_queries":0})
}

#[test]
fn measure_shipped_catalog_and_maximum_nested_field_option_counts() {
    let core = crate::storage::page::embedded_core_block_defs();
    let mut raw: Vec<Value> = core
        .values()
        .map(|block| json!({"owner_kind":"core","schema":block.schema.schema}))
        .collect();
    let files = crate::builtin_themes::builtin_starter_theme_files();
    let mut schemas = BTreeMap::new();
    for (name, bytes) in files
        .iter()
        .filter(|(name, _)| name.ends_with("/block.json"))
    {
        let schema: BlockSchema =
            serde_json::from_slice(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let id = schema.id.clone();
        let schema = serde_json::to_value(schema).unwrap();
        schemas.insert(id, schema.clone());
        raw.push(json!({"owner_kind":"theme","owner_id":"opendash-starter","schema":schema}));
    }
    assert_eq!(
        raw.len(),
        100,
        "current source contains 100 Core + 0 Starter resources"
    );
    let mut packages = PackageSources::new();
    packages.insert(
        ("theme".into(), "opendash-starter".into()),
        PackageSource {
            scope: super::L10nScope::Theme,
            domain: "opendash-starter".into(),
            version: "3.0.0".into(),
            schemas: Arc::new(schemas),
            field_set_origins: Arc::new(BTreeMap::new()),
        },
    );
    let view = AdminLocaleView::new("vi".into(), Arc::new(super::CatalogSnapshot::default()));
    let baseline = measure(&raw, &packages, &view, false);
    let projected = measure(&raw, &packages, &view, true);
    let current_raw = measure(&raw, &packages, &view, false);
    let current_overlay = measure(&raw, &packages, &view, true);
    assert!(projected["overlay_keys"].as_u64().unwrap() > 0);
    // Maximum allowed nesting (2 groups), leaf data fields (48), static choices per select (100).
    let options: Vec<Value> = (0..100)
        .map(|i| json!({"value":format!("v{i}"),"label":"Save"}))
        .collect();
    let leaves: Vec<Value> = (0..48).map(|i| json!({"type":"select","key":format!("field_{i}"),"label":"Save","options":options})).collect();
    let fields: Vec<FieldSpec> = serde_json::from_value(json!([{"type":"group","key":"outer","label":"Save","fields":[{"type":"group","key":"inner","label":"Save","fields":leaves}]}])).unwrap();
    validate_field_specs(&fields, FieldContext::StudioBlock)
        .expect("capacity fixture must remain valid under real validators");
    let maximum =
        vec![json!({"owner":{"kind":"core"},"schema":{"fields":fields},"values":{"label":"Save"}})];
    let maximum_before = serde_json::to_vec(&maximum).unwrap();
    let max_raw = measure(&maximum, &packages, &view, false);
    let max_projected = measure(&maximum, &packages, &view, true);
    assert_eq!(max_projected["overlay_keys"], 4850);
    assert_eq!(serde_json::to_vec(&maximum).unwrap(), maximum_before);
    println!(
        "I18N_PROJECTION_BENCH {}",
        json!({"measurement":"in-process clone + projection + serialization, not end-to-end HTTP", "iterations":41,
        "comparison_fixture_73":{"raw":baseline,"overlay":projected}, "current_shipped_74":{"raw":current_raw,"overlay":current_overlay}, "max_nested_48_leaves_100_choices":{"raw":max_raw,"overlay":max_projected}})
    );
}
