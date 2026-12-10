use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{
    builder::{BlockNode, BuilderDocument, canonical_legacy_block_id},
    field_schema::{FieldSpec, FieldType},
    registry::{DeclarationState, ProviderStatus, RegistryCatalog},
};

use super::{BlockSchema, RegisteredBlockSchema};

fn schema_field<'a>(schema: Option<&'a BlockSchema>, key: &str) -> Option<&'a FieldSpec> {
    schema?
        .fields
        .iter()
        .find(|f| !f.is_ui_only() && f.key == key)
}

fn has_target_field(schema: Option<&BlockSchema>, key: &str) -> bool {
    match schema {
        Some(s) => s.fields.iter().any(|f| !f.is_ui_only() && f.key == key),
        None => true,
    }
}

fn parse_integer_value(val: &Value) -> Option<i64> {
    val.as_i64()
        .or_else(|| {
            val.as_f64()
                .filter(|f| f.is_finite() && f.fract() == 0.0)
                .map(|f| f as i64)
        })
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn normalize_numeric_prop(
    schema: Option<&BlockSchema>,
    props: &mut BTreeMap<String, Value>,
    key: &str,
) {
    if let Some(spec) = schema_field(schema, key)
        && !matches!(spec.field_type, FieldType::Range | FieldType::Number)
    {
        return;
    }
    if let Some(raw_str) = props.get(key).and_then(Value::as_str).map(str::trim)
        && let Ok(parsed) = raw_str.parse::<i64>()
    {
        props.insert(key.to_owned(), json!(parsed));
        return;
    }
    if let Some(Value::Object(obj)) = props.get_mut(key) {
        for bp in ["desktop", "tablet", "mobile"] {
            if let Some(raw_str) = obj.get(bp).and_then(Value::as_str).map(str::trim)
                && let Ok(parsed) = raw_str.parse::<i64>()
            {
                obj.insert(bp.to_owned(), json!(parsed));
            }
        }
    }
}

fn normalize_aspect_ratio_with_landscape(
    props: &mut BTreeMap<String, Value>,
    landscape_target: &'static str,
) {
    let Some(raw) = props.get("aspect_ratio").and_then(Value::as_str) else {
        return;
    };
    let mapped = match raw {
        "square" => Some("1_1"),
        "portrait" => Some("3_4"),
        "classic" => Some("4_3"),
        "landscape" => Some(landscape_target),
        _ => None,
    };
    if let Some(next) = mapped {
        props.insert("aspect_ratio".to_owned(), json!(next));
    }
}

fn normalize_aspect_ratio_value(props: &mut BTreeMap<String, Value>) {
    normalize_aspect_ratio_with_landscape(props, "4_3");
}

fn normalize_media_aspect_ratio_value(props: &mut BTreeMap<String, Value>) {
    normalize_aspect_ratio_with_landscape(props, "16_9");
}

fn normalize_typography_base_size(props: &mut BTreeMap<String, Value>) {
    if props.get("size").and_then(Value::as_str) == Some("base") {
        props.insert("size".to_owned(), json!("md"));
        return;
    }
    if let Some(Value::Object(obj)) = props.get_mut("size") {
        for bp in ["desktop", "tablet", "mobile"] {
            if obj.get(bp).and_then(Value::as_str) == Some("base") {
                obj.insert(bp.to_owned(), json!("md"));
            }
        }
    }
}

fn normalize_inner(
    block_id: &str,
    schema: Option<&BlockSchema>,
    props: &mut BTreeMap<String, Value>,
) {
    let canonical = canonical_legacy_block_id(block_id);
    if matches!(
        canonical,
        "core/product-list" | "core/product-categories" | "core/related-products" | "core/list"
    ) {
        normalize_numeric_prop(schema, props, "columns");
        normalize_numeric_prop(schema, props, "gap");
    }

    match canonical {
        "core/product-list" => {
            if has_target_field(schema, "aspect_ratio") {
                normalize_aspect_ratio_value(props);
            }
        }
        "core/list" => {
            if has_target_field(schema, "limit")
                && let Some(ps) = props.remove("page_size")
                && !props.contains_key("limit")
            {
                props.insert("limit".to_owned(), ps);
            }
            if has_target_field(schema, "include_ids")
                && let Some(ids) = props.remove("entry_ids")
                && !props.contains_key("include_ids")
            {
                props.insert("include_ids".to_owned(), ids);
            }
            if has_target_field(schema, "term_ids")
                && let Some(term_val) = props.get("term_id").cloned()
            {
                if term_val.is_null() {
                    props.remove("term_id");
                } else if let Some(id) = parse_integer_value(&term_val).filter(|n| *n > 0) {
                    props.remove("term_id");
                    if !props.contains_key("term_ids") {
                        props.insert("term_ids".to_owned(), json!([id]));
                    }
                }
            }
            if has_target_field(schema, "pagination_mode")
                && let Some(show_pag) = props.remove("show_pagination")
                && let Some(flag) = show_pag.as_bool()
                && !props.contains_key("pagination_mode")
            {
                props.insert(
                    "pagination_mode".to_owned(),
                    json!(if flag { "numbers" } else { "none" }),
                );
            }
        }
        "core/loop-item" => {
            if has_target_field(schema, "surface")
                && let Some(style) = props.remove("surface_style")
                && !props.contains_key("surface")
            {
                let next = match style.as_str() {
                    Some("unstyled") => json!("none"),
                    _ => style,
                };
                props.insert("surface".to_owned(), next);
            }
        }
        "core/product-gallery"
        | "core/product-buy-box"
        | "core/related-products"
        | "core/product-reviews" => {
            if matches!(canonical, "core/product-gallery" | "core/related-products")
                && has_target_field(schema, "aspect_ratio")
            {
                normalize_aspect_ratio_value(props);
            }
            if has_target_field(schema, "source_mode")
                && let Some(pid_val) = props.get("product_id")
            {
                let parsed_id = parse_integer_value(pid_val);
                if pid_val.is_null() || parsed_id == Some(0) {
                    props.remove("product_id");
                    if !props.contains_key("source_mode") {
                        props.insert("source_mode".to_owned(), json!("current"));
                    }
                } else if parsed_id.is_some_and(|n| n > 0) && !props.contains_key("source_mode") {
                    props.insert("source_mode".to_owned(), json!("specific"));
                }
            }
            if canonical == "core/product-reviews"
                && has_target_field(schema, "heading")
                && let Some(title) = props.remove("title")
                && !props.contains_key("heading")
            {
                props.insert("heading".to_owned(), title);
            }
        }
        "core/gallery" => {
            normalize_numeric_prop(schema, props, "columns");
            normalize_numeric_prop(schema, props, "gap");
            if has_target_field(schema, "aspect_ratio") {
                normalize_media_aspect_ratio_value(props);
            }
        }
        "core/slider" => {
            normalize_numeric_prop(schema, props, "slides_per_view");
            normalize_numeric_prop(schema, props, "gap");
            normalize_numeric_prop(schema, props, "autoplay_seconds");
        }
        "core/image" | "core/video" => {
            if has_target_field(schema, "aspect_ratio") {
                normalize_media_aspect_ratio_value(props);
            }
        }
        "core/card" => {
            if has_target_field(schema, "tone") {
                match props.get("tone").and_then(Value::as_str) {
                    Some("outline") => {
                        props.insert("tone".to_owned(), json!("default"));
                        if has_target_field(schema, "surface") {
                            props.insert("surface".to_owned(), json!("bordered"));
                            props.remove("surface_style");
                        }
                        if has_target_field(schema, "bg_color") && !props.contains_key("bg_color") {
                            props.insert("bg_color".to_owned(), json!("transparent"));
                        }
                    }
                    Some("ghost") => {
                        props.insert("tone".to_owned(), json!("default"));
                        if has_target_field(schema, "surface") {
                            props.insert("surface".to_owned(), json!("none"));
                            props.remove("surface_style");
                        }
                    }
                    _ => {}
                }
            }
            if has_target_field(schema, "surface")
                && let Some(style) = props.remove("surface_style")
                && !props.contains_key("surface")
            {
                let next = match style.as_str() {
                    Some("unstyled") => json!("none"),
                    _ => style,
                };
                props.insert("surface".to_owned(), next);
            }
            if has_target_field(schema, "aspect_ratio")
                && let Some(mr) = props.remove("media_ratio")
                && !props.contains_key("aspect_ratio")
            {
                props.insert("aspect_ratio".to_owned(), mr);
            }
            if has_target_field(schema, "aspect_ratio") {
                normalize_media_aspect_ratio_value(props);
            }
            if has_target_field(schema, "icon")
                && let Some(icon_name) = props
                    .get("icon")
                    .and_then(|v| v.get("name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(str::to_owned)
            {
                props.insert("icon".to_owned(), json!(icon_name));
            }
        }
        "core/heading" | "core/entry-title" | "core/archive-title" => {
            if has_target_field(schema, "size") {
                normalize_typography_base_size(props);
            }
        }
        "core/archive-pagination" => {
            if has_target_field(schema, "pagination_mode")
                && let Some(style) = props.remove("style")
                && !props.contains_key("pagination_mode")
            {
                props.insert("pagination_mode".to_owned(), style);
            }
        }
        _ => {}
    }
}

/// Normalizes Wave 1 legacy props directly on a raw prop map using structural rules.
pub fn normalize_legacy_block_props(block_id: &str, props: &mut BTreeMap<String, Value>) {
    normalize_inner(block_id, None, props);
}

/// Idempotent backward-compatibility prop normalizer guarded against synthetic/mock schemas.
pub fn normalize_legacy_block_props_for_schema(
    block_id: &str,
    schema: &BlockSchema,
    props: &mut BTreeMap<String, Value>,
) {
    normalize_inner(block_id, Some(schema), props);
}

pub fn normalize_nodes_with_catalog(
    nodes: &mut [BlockNode],
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
) {
    for node in nodes {
        let canonical = canonical_legacy_block_id(&node.block_id);
        if let Some(entry) = catalog.get(canonical)
            && matches!(
                (entry.status, entry.declaration_state),
                (ProviderStatus::Active, DeclarationState::Declared)
                    | (ProviderStatus::ProviderInactive, _)
                    | (_, DeclarationState::Withdrawn)
            )
        {
            normalize_legacy_block_props_for_schema(
                canonical,
                &entry.descriptor.schema,
                &mut node.props,
            );
        } else if canonical.starts_with("core/") {
            normalize_legacy_block_props(canonical, &mut node.props);
        }
        normalize_nodes_with_catalog(&mut node.children, catalog);
    }
}

pub fn normalize_document_with_catalog(
    doc: &mut BuilderDocument,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
) {
    normalize_nodes_with_catalog(&mut doc.blocks, catalog);
}
