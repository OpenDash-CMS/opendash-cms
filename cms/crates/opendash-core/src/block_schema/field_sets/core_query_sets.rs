use std::collections::BTreeMap;

use serde_json::json;

use crate::{
    field_schema::{
        ConditionGroups, ConditionOp, ConditionRule, FieldSpec, FieldType, SelectOption,
        SelectOptionsSource,
    },
    l10n::mark_msgid,
};

use super::{CoreSetDef, insert_core_set};

pub(super) fn opt(value: &'static str, label: &'static str) -> SelectOption {
    SelectOption {
        value: value.to_owned(),
        label: label.to_owned(),
        icon: None,
    }
}

pub(super) fn rule(field: &'static str, op: ConditionOp, val: serde_json::Value) -> ConditionRule {
    ConditionRule {
        field: field.to_owned(),
        op,
        value: Some(val),
    }
}

pub(super) fn cond(
    field: &'static str,
    op: ConditionOp,
    val: serde_json::Value,
) -> ConditionGroups {
    vec![vec![rule(field, op, val)]]
}

fn entry_query_fields() -> Vec<FieldSpec> {
    let not_manual = rule("query_mode", ConditionOp::Neq, json!("manual"));

    let mut query_mode = FieldSpec::new(
        FieldType::RadioButtons,
        "query_mode",
        mark_msgid("Query Mode"),
    );
    query_mode.options = vec![
        opt("dynamic", mark_msgid("Dynamic")),
        opt("manual", mark_msgid("Manual Selection")),
    ];
    query_mode.default = Some(json!("dynamic"));

    let mut include_ids = FieldSpec::new(
        FieldType::EntryRef,
        "include_ids",
        mark_msgid("Selected Entries"),
    );
    include_ids.target_types = vec!["*".to_owned()];
    include_ids.multiple = true;
    include_ids.max_items = Some(24);
    include_ids.conditions = Some(cond("query_mode", ConditionOp::Eq, json!("manual")));

    let mut type_key = FieldSpec::new(FieldType::Select, "type_key", mark_msgid("Content Type"));
    type_key.options_source = Some(SelectOptionsSource::ContentTypes);
    type_key.required = true;
    type_key.default = Some(json!("post"));
    type_key.conditions = Some(vec![vec![not_manual.clone()]]);

    let mut taxonomy_key = FieldSpec::new(
        FieldType::Select,
        "taxonomy_key",
        mark_msgid("Filter Taxonomy"),
    );
    taxonomy_key.options_source = Some(SelectOptionsSource::Taxonomies);
    taxonomy_key.allow_null = true;
    taxonomy_key.conditions = Some(vec![vec![not_manual.clone()]]);

    let mut term_ids = FieldSpec::new(FieldType::TermRef, "term_ids", mark_msgid("Filter Terms"));
    term_ids.taxonomy_from_field = Some("taxonomy_key".to_owned());
    term_ids.multiple = true;
    term_ids.max_items = Some(24);
    term_ids.conditions = Some(vec![vec![
        not_manual.clone(),
        ConditionRule {
            field: "taxonomy_key".to_owned(),
            op: ConditionOp::NotEmpty,
            value: None,
        },
    ]]);

    let mut include_descendants = FieldSpec::new(
        FieldType::Boolean,
        "include_descendants",
        mark_msgid("Include Child Terms"),
    );
    include_descendants.default = Some(json!(false));
    include_descendants.conditions = Some(vec![vec![
        not_manual.clone(),
        ConditionRule {
            field: "term_ids".to_owned(),
            op: ConditionOp::NotEmpty,
            value: None,
        },
    ]]);

    let mut exclude_ids = FieldSpec::new(
        FieldType::EntryRef,
        "exclude_ids",
        mark_msgid("Exclude Entries"),
    );
    exclude_ids.target_types = vec!["*".to_owned()];
    exclude_ids.multiple = true;
    exclude_ids.max_items = Some(24);
    exclude_ids.conditions = Some(vec![vec![not_manual.clone()]]);

    let mut exclude_current = FieldSpec::new(
        FieldType::Boolean,
        "exclude_current",
        mark_msgid("Exclude Current Entry"),
    );
    exclude_current.default = Some(json!(true));
    exclude_current.conditions = Some(vec![vec![not_manual.clone()]]);

    let mut sort = FieldSpec::new(FieldType::Select, "sort", mark_msgid("Sort By"));
    sort.options = vec![
        opt("published_at_desc", mark_msgid("Newest Published")),
        opt("id_desc", mark_msgid("Newest Created")),
        opt("id_asc", mark_msgid("Oldest First")),
        opt("menu_order_asc", mark_msgid("Menu Order")),
        opt("title_asc", mark_msgid("Title A–Z")),
        opt("title_desc", mark_msgid("Title Z–A")),
        opt("random", mark_msgid("Random")),
    ];
    sort.default = Some(json!("published_at_desc"));
    sort.conditions = Some(vec![vec![not_manual.clone()]]);

    let mut limit = FieldSpec::new(FieldType::Number, "limit", mark_msgid("Items Limit"));
    limit.min = Some(1.0);
    limit.max = Some(48.0);
    limit.step = Some(1.0);
    limit.default = Some(json!(6));
    limit.conditions = Some(vec![vec![not_manual.clone()]]);

    let mut offset = FieldSpec::new(FieldType::Number, "offset", mark_msgid("Offset"));
    offset.min = Some(0.0);
    offset.max = Some(200.0);
    offset.step = Some(1.0);
    offset.default = Some(json!(0));
    offset.conditions = Some(vec![vec![not_manual]]);

    vec![
        query_mode,
        include_ids,
        type_key,
        taxonomy_key,
        term_ids,
        include_descendants,
        exclude_ids,
        exclude_current,
        sort,
        limit,
        offset,
    ]
}

fn product_query_fields() -> Vec<FieldSpec> {
    let not_manual = cond("query_mode", ConditionOp::Neq, json!("manual"));
    let is_dynamic = cond("query_mode", ConditionOp::Eq, json!("dynamic"));

    let mut query_mode = FieldSpec::new(
        FieldType::RadioButtons,
        "query_mode",
        mark_msgid("Query Mode"),
    );
    query_mode.options = vec![
        opt("dynamic", mark_msgid("Dynamic")),
        opt("manual", mark_msgid("Manual Selection")),
        opt(
            "main_catalog",
            mark_msgid("Main Shop Catalog (URL Filters)"),
        ),
    ];
    query_mode.default = Some(json!("dynamic"));

    let mut include_ids = FieldSpec::new(
        FieldType::EntryRef,
        "include_ids",
        mark_msgid("Selected Products"),
    );
    include_ids.target_types = vec!["product".to_owned()];
    include_ids.multiple = true;
    include_ids.max_items = Some(24);
    include_ids.conditions = Some(cond("query_mode", ConditionOp::Eq, json!("manual")));

    let mut category_ids = FieldSpec::new(
        FieldType::TermRef,
        "category_ids",
        mark_msgid("Product Categories"),
    );
    category_ids.taxonomy = Some("product_cat".to_owned());
    category_ids.multiple = true;
    category_ids.max_items = Some(24);
    category_ids.conditions = Some(is_dynamic.clone());

    let mut tag_ids = FieldSpec::new(FieldType::TermRef, "tag_ids", mark_msgid("Product Tags"));
    tag_ids.taxonomy = Some("product_tag".to_owned());
    tag_ids.multiple = true;
    tag_ids.max_items = Some(24);
    tag_ids.conditions = Some(is_dynamic.clone());

    let mut exclude_ids = FieldSpec::new(
        FieldType::EntryRef,
        "exclude_ids",
        mark_msgid("Exclude Products"),
    );
    exclude_ids.target_types = vec!["product".to_owned()];
    exclude_ids.multiple = true;
    exclude_ids.max_items = Some(24);
    exclude_ids.conditions = Some(is_dynamic.clone());

    let mut on_sale_only = FieldSpec::new(
        FieldType::Boolean,
        "on_sale_only",
        mark_msgid("On Sale Only"),
    );
    on_sale_only.default = Some(json!(false));
    on_sale_only.conditions = Some(is_dynamic.clone());

    let mut in_stock_only = FieldSpec::new(
        FieldType::Boolean,
        "in_stock_only",
        mark_msgid("In Stock Only"),
    );
    in_stock_only.default = Some(json!(false));
    in_stock_only.conditions = Some(is_dynamic.clone());

    let mut flash_sale_only = FieldSpec::new(
        FieldType::Boolean,
        "flash_sale_only",
        mark_msgid("Flash Sale Only"),
    );
    flash_sale_only.default = Some(json!(false));
    flash_sale_only.conditions = Some(is_dynamic.clone());

    let mut sort = FieldSpec::new(FieldType::Select, "sort", mark_msgid("Sort By"));
    sort.options = vec![
        opt("newest", mark_msgid("Newest")),
        opt("best_selling", mark_msgid("Best Selling")),
        opt("price_asc", mark_msgid("Price: Low to High")),
        opt("price_desc", mark_msgid("Price: High to Low")),
        opt("rating_desc", mark_msgid("Highest Rated")),
        opt("title_asc", mark_msgid("Title A–Z")),
    ];
    sort.default = Some(json!("newest"));
    sort.conditions = Some(not_manual.clone());

    let mut limit = FieldSpec::new(FieldType::Number, "limit", mark_msgid("Items Limit"));
    limit.min = Some(1.0);
    limit.max = Some(48.0);
    limit.step = Some(1.0);
    limit.default = Some(json!(8));
    limit.conditions = Some(not_manual);

    let mut offset = FieldSpec::new(FieldType::Number, "offset", mark_msgid("Offset"));
    offset.min = Some(0.0);
    offset.max = Some(200.0);
    offset.step = Some(1.0);
    offset.default = Some(json!(0));
    offset.conditions = Some(is_dynamic);

    vec![
        query_mode,
        include_ids,
        category_ids,
        tag_ids,
        exclude_ids,
        on_sale_only,
        in_stock_only,
        flash_sale_only,
        sort,
        limit,
        offset,
    ]
}

fn term_query_fields() -> Vec<FieldSpec> {
    let not_manual = cond("query_mode", ConditionOp::Neq, json!("manual"));

    let mut query_mode = FieldSpec::new(
        FieldType::RadioButtons,
        "query_mode",
        mark_msgid("Query Mode"),
    );
    query_mode.options = vec![
        opt("dynamic", mark_msgid("Dynamic")),
        opt("manual", mark_msgid("Manual Selection")),
    ];
    query_mode.default = Some(json!("dynamic"));

    let mut taxonomy_key =
        FieldSpec::new(FieldType::Select, "taxonomy_key", mark_msgid("Taxonomy"));
    taxonomy_key.options_source = Some(SelectOptionsSource::Taxonomies);
    taxonomy_key.required = true;
    taxonomy_key.default = Some(json!("category"));

    let mut include_ids = FieldSpec::new(
        FieldType::TermRef,
        "include_ids",
        mark_msgid("Selected Terms"),
    );
    include_ids.taxonomy_from_field = Some("taxonomy_key".to_owned());
    include_ids.multiple = true;
    include_ids.max_items = Some(24);
    include_ids.conditions = Some(cond("query_mode", ConditionOp::Eq, json!("manual")));

    let mut parent_only = FieldSpec::new(
        FieldType::Boolean,
        "parent_only",
        mark_msgid("Top-Level Terms Only"),
    );
    parent_only.default = Some(json!(false));
    parent_only.conditions = Some(not_manual.clone());

    let mut hide_empty = FieldSpec::new(
        FieldType::Boolean,
        "hide_empty",
        mark_msgid("Hide Empty Terms"),
    );
    hide_empty.default = Some(json!(true));
    hide_empty.conditions = Some(not_manual.clone());

    let mut limit = FieldSpec::new(FieldType::Number, "limit", mark_msgid("Items Limit"));
    limit.min = Some(1.0);
    limit.max = Some(48.0);
    limit.step = Some(1.0);
    limit.default = Some(json!(6));
    limit.conditions = Some(not_manual);

    vec![
        query_mode,
        taxonomy_key,
        include_ids,
        parent_only,
        hide_empty,
        limit,
    ]
}

fn product_target_fields() -> Vec<FieldSpec> {
    let mut source_mode = FieldSpec::new(
        FieldType::RadioButtons,
        "source_mode",
        mark_msgid("Product Source"),
    );
    source_mode.options = vec![
        opt("current", mark_msgid("Current Product Context")),
        opt("specific", mark_msgid("Specific Product")),
    ];
    source_mode.default = Some(json!("current"));

    let mut product_id = FieldSpec::new(FieldType::EntryRef, "product_id", mark_msgid("Product"));
    product_id.target_types = vec!["product".to_owned()];
    product_id.multiple = false;
    product_id.conditions = Some(cond("source_mode", ConditionOp::Eq, json!("specific")));

    vec![source_mode, product_id]
}

pub(super) fn register_query_sets(out: &mut BTreeMap<String, CoreSetDef>) {
    insert_core_set(
        out,
        "core/entry_query",
        mark_msgid("Entry Query"),
        entry_query_fields(),
    );
    insert_core_set(
        out,
        "core/product_query",
        mark_msgid("Product Query"),
        product_query_fields(),
    );
    insert_core_set(
        out,
        "core/term_query",
        mark_msgid("Term Query"),
        term_query_fields(),
    );
    insert_core_set(
        out,
        "core/product_target",
        mark_msgid("Target Product"),
        product_target_fields(),
    );
}
