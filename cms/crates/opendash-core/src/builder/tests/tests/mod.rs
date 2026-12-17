use super::*;
use crate::{
    block_schema::{BlockCategory, BlockSchema},
    registry::ResourceOwner,
};
use serde_json::json;

fn active_test_catalog() -> RegistryCatalog<RegisteredBlockSchema> {
    let schemas_json = vec![
        json!({
            "schema_version": 1,
            "id": "core/section",
            "title": "Section",
            "category": "layout",
            "render": "native",
            "supports_children": true,
            "allowed_parents": ["root"],
            "allowed_children": ["*", "!core/section"],
            "fields": [{"type": "select", "key": "tag", "label": "Tag", "default": "section", "options": [
                {"value": "section", "label": "Section"}, {"value": "header", "label": "Header"}, {"value": "footer", "label": "Footer"}
            ]}]
        }),
        json!({
            "schema_version": 1,
            "id": "core/row",
            "title": "Row",
            "category": "layout",
            "render": "native",
            "supports_children": true,
            "allowed_children": ["core/column"],
            "fields": []
        }),
        json!({
            "schema_version": 1,
            "id": "core/column",
            "title": "Column",
            "category": "layout",
            "render": "native",
            "supports_children": true,
            "allowed_parents": ["core/row"],
            "allowed_children": ["*", "!core/section"],
            "fields": []
        }),
        json!({
            "schema_version": 1,
            "id": "core/stack",
            "title": "Stack",
            "category": "layout",
            "render": "native",
            "supports_children": true,
            "allowed_children": ["*", "!core/section"],
            "fields": [
                { "type": "select", "key": "direction", "label": "Dir", "default": "column", "options": [{ "value": "row", "label": "Row" }, { "value": "column", "label": "Col" }] }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/heading",
            "title": "Heading",
            "category": "content",
            "render": "native",
            "fields": [
                { "type": "select", "key": "level", "label": "Level", "default": "h2", "options": [{ "value": "h2", "label": "H2" }, { "value": "h3", "label": "H3" }] },
                { "type": "text", "key": "text", "label": "Text", "required": true }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/button",
            "title": "Button",
            "category": "content",
            "render": "native",
            "fields": [
                { "type": "link", "key": "cta", "label": "CTA" }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/list",
            "title": "List",
            "category": "content",
            "render": "native",
            "allowed_contexts": ["*", "!pattern", "!theme_pattern"],
            "fields": [
                { "type": "radio_buttons", "key": "query_mode", "label": "Mode", "options": [{"value":"dynamic","label":"Dynamic"},{"value":"manual","label":"Manual"}], "default": "dynamic" },
                { "type": "entry_ref", "key": "include_ids", "label": "Entries", "target_types": ["*"], "multiple": true, "max_items": 24, "conditions": [[{"field":"query_mode","op":"eq","value":"manual"}]] },
                { "type": "select", "key": "type_key", "label": "Type", "options_source": "content_types", "required": true, "default": "post", "conditions": [[{"field":"query_mode","op":"neq","value":"manual"}]] },
                { "type": "range", "key": "columns", "label": "Cols", "min": 1, "max": 6, "step": 1, "default": 3, "responsive": true },
                { "type": "select", "key": "taxonomy_key", "label": "Tax", "options_source": "taxonomies", "allow_null": true },
                { "type": "term_ref", "key": "term_ids", "label": "Terms", "taxonomy_from_field": "taxonomy_key", "multiple": true, "max_items": 24 },
                { "type": "boolean", "key": "include_descendants", "label": "Sub", "default": false },
                { "type": "number", "key": "limit", "label": "Size", "min": 1, "max": 48, "default": 6 }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/contact-form",
            "title": "Form",
            "category": "interactive",
            "render": "native",
            "allowed_contexts": ["*", "!theme_pattern"],
            "fields": [
                { "type": "select", "key": "form_id", "label": "Form", "options_source": "contact_forms" },
                { "type": "text", "key": "form_slug", "label": "Form Slug", "max_chars": 64 }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/pattern-ref",
            "title": "Pattern",
            "category": "content",
            "render": "native",
            "allowed_contexts": ["entry_body"],
            "fields": [
                { "type": "select", "key": "pattern_id", "label": "Pattern", "options_source": "patterns", "required": true }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/template-part",
            "title": "Part",
            "category": "content",
            "render": "native",
            "allowed_contexts": ["template", "part"],
            "fields": [
                { "type": "text", "key": "part_key", "label": "Key", "required": true }
            ]
        }),
        json!({
            "schema_version": 1,
            "id": "core/entry-content",
            "title": "Entry Content",
            "category": "content",
            "render": "native",
            "allowed_contexts": ["single", "single_custom", "singular", "page", "page_layout", "index"],
            "fields": []
        }),
        json!({
            "schema_version": 1,
            "id": "core/toc",
            "title": "Table of Contents",
            "category": "template",
            "render": "native",
            "allowed_contexts": ["*", "!loop_item", "!theme_pattern", "!pattern"],
            "fields": []
        }),
    ];

    let mut catalog = RegistryCatalog::new();
    for raw in schemas_json {
        let schema: BlockSchema = serde_json::from_value(raw).unwrap();
        schema.validate("core").unwrap();
        catalog
            .register(
                schema.id.clone(),
                ResourceOwner::Core,
                RegisteredBlockSchema { schema },
            )
            .unwrap();
    }
    catalog
}

fn minimal_schema(id: &str, supports_children: bool) -> BlockSchema {
    BlockSchema {
        schema_version: 1,
        id: id.into(),
        title: id.into(),
        category: BlockCategory::Plugin,
        icon: None,
        render: "render.html".into(),
        supports_children,
        allowed_parents: None,
        provides_context: vec![],
        requires_context: vec![],
        allowed_children: None,
        allowed_contexts: None,
        default_children: Vec::new(),
        presets: Vec::new(),
        fields: Vec::new(),
    }
}

fn node(id: &str, block_id: &str, props: serde_json::Value, children: Vec<BlockNode>) -> BlockNode {
    let map = props
        .as_object()
        .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    BlockNode {
        id: id.into(),
        block_id: block_id.into(),
        props: map,
        meta: None,
        children,
    }
}

fn entry_ctx() -> BuilderContextTarget {
    BuilderContextTarget::EntryBody {
        content_type: "page".into(),
    }
}

#[test]
fn contact_form_accepts_form_slug_and_rejects_empty_or_invalid_slug() {
    let catalog = active_test_catalog();
    let ctx = entry_ctx();
    let valid_slug = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "cf-ok",
            "core/contact-form",
            serde_json::json!({ "form_slug": "contact-us" }),
            vec![],
        )],
    };
    valid_slug.validate_for_save(&catalog, &ctx, None).unwrap();

    let bad_slug = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "cf-bad",
            "core/contact-form",
            serde_json::json!({ "form_slug": "Bad Slug" }),
            vec![],
        )],
    };
    assert!(bad_slug.validate_for_save(&catalog, &ctx, None).is_err());

    let empty_form = BuilderDocument {
        schema_version: 1,
        blocks: vec![node(
            "cf-empty",
            "core/contact-form",
            serde_json::json!({}),
            vec![],
        )],
    };
    assert!(empty_form.validate_for_save(&catalog, &ctx, None).is_err());
}

mod suite_01;
mod suite_02;
mod suite_03;
