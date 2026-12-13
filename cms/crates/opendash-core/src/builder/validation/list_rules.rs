use super::*;
use crate::block_schema::{BlockSchema, normalize_legacy_block_props_for_schema};

fn valid_legacy_term_slug(val: &Value) -> bool {
    val.is_null()
        || val.as_str().is_some_and(|s| {
            s.len() <= 64
                && s.is_ascii()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        })
}

fn validate_positive_id_list(
    arr: &[Value],
    err_item: &'static str,
    err_dup: &'static str,
) -> Result<(), BuilderError> {
    let mut seen = BTreeSet::new();
    for item in arr {
        let Some(id) = item.as_i64().filter(|id| *id > 0) else {
            return Err(BuilderError::Invalid(err_item));
        };
        if !seen.insert(id) {
            return Err(BuilderError::Invalid(err_dup));
        }
    }
    Ok(())
}

pub(super) fn validate_source(props: &BTreeMap<String, Value>) -> Result<bool, BuilderError> {
    let source = props
        .get("term_source")
        .and_then(Value::as_str)
        .unwrap_or("explicit");
    if source == "explicit" {
        return Ok(false);
    }
    if !matches!(source, "current_term" | "entry_terms")
        || props.get("query_mode").and_then(Value::as_str) == Some("manual")
        || props
            .get("taxonomy_key")
            .and_then(Value::as_str)
            .is_none_or(|s| s.trim().is_empty())
        || props.get("term_id").is_some_and(|v| !v.is_null())
        || props
            .get("term_ids")
            .is_some_and(|v| !v.is_null() && !v.as_array().is_some_and(Vec::is_empty))
        || props.get("show_taxonomy_filter") == Some(&Value::Bool(true))
        || props
            .get("taxonomy_filter")
            .is_some_and(|v| v["show_taxonomy_filter"] == true)
    {
        return Err(BuilderError::Invalid(
            "Contextual lists require dynamic mode, one taxonomy and no explicit term filter",
        ));
    }
    Ok(true)
}

pub(super) fn validate_list_cross_fields(
    props: &BTreeMap<String, Value>,
) -> Result<(), BuilderError> {
    let contextual = validate_source(props)?;
    let query_mode = props
        .get("query_mode")
        .and_then(Value::as_str)
        .unwrap_or("dynamic");
    if query_mode == "manual" {
        let Some(arr) = props
            .get("include_ids")
            .or_else(|| props.get("entry_ids"))
            .and_then(Value::as_array)
        else {
            return Err(BuilderError::Invalid(
                "Manual core/list requires include_ids array",
            ));
        };
        if arr.is_empty() || arr.len() > 24 {
            return Err(BuilderError::Invalid(
                "Manual core/list include_ids must contain 1..=24 entries",
            ));
        }
        return validate_positive_id_list(
            arr,
            "Manual core/list include_ids must contain positive integer IDs",
            "Manual core/list include_ids must not contain duplicates",
        );
    }
    if query_mode != "dynamic" {
        return Err(BuilderError::Invalid("Invalid Builder list query_mode"));
    }
    let type_ok = match props.get("type_key") {
        None => true,
        Some(v) => v.as_str().is_some_and(valid_content_type_key),
    };
    if !type_ok {
        return Err(BuilderError::Invalid("Invalid Builder list type_key"));
    }
    if let Some(tax) = props.get("taxonomy_key").filter(|v| !v.is_null()) {
        let Some(tax_key) = tax.as_str() else {
            return Err(BuilderError::Invalid("Invalid Builder list taxonomy_key"));
        };
        if !tax_key.is_empty() && !valid_content_type_key(tax_key) {
            return Err(BuilderError::Invalid("Invalid Builder list taxonomy_key"));
        }
    }
    let has_tax = props
        .get("taxonomy_key")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());

    let mut has_selected_terms = false;
    if let Some(term_ids_val) = props.get("term_ids").filter(|v| !v.is_null()) {
        let Some(arr) = term_ids_val.as_array() else {
            return Err(BuilderError::Invalid(
                "Invalid Builder list term_ids filter",
            ));
        };
        if arr.len() > 24 {
            return Err(BuilderError::Invalid(
                "Builder list term_ids exceeds 24 items",
            ));
        }
        validate_positive_id_list(
            arr,
            "Invalid Builder list term_ids filter",
            "Duplicate Builder list term_ids filter",
        )?;
        has_selected_terms = !arr.is_empty();
    } else if let Some(term_val) = props.get("term_id").filter(|v| !v.is_null()) {
        if parse_positive_i64_prop(Some(term_val)).is_none() {
            return Err(BuilderError::Invalid("Invalid Builder list term_id filter"));
        }
        has_selected_terms = true;
    }

    if has_selected_terms && !has_tax {
        return Err(BuilderError::Invalid(
            "Builder list term_ids requires non-empty taxonomy_key",
        ));
    }
    if props.get("include_descendants").and_then(Value::as_bool) == Some(true)
        && (!has_tax || (!has_selected_terms && !contextual))
    {
        return Err(BuilderError::Invalid(
            "include_descendants requires taxonomy_key and term_ids",
        ));
    }
    Ok(())
}

pub(super) fn validate_values_with_legacy_fallbacks(
    canonical_id: &str,
    schema: &BlockSchema,
    raw_props: &BTreeMap<String, Value>,
    raw_prev: Option<&BTreeMap<String, Value>>,
    allow_unfiltered_html: bool,
) -> Result<BTreeMap<String, Value>, BuilderError> {
    let mut eff_props = raw_props.clone();
    normalize_legacy_block_props_for_schema(canonical_id, schema, &mut eff_props);
    let mut eff_prev = raw_prev.cloned();
    if let Some(ref mut prev_map) = eff_prev {
        normalize_legacy_block_props_for_schema(canonical_id, schema, prev_map);
    }

    let mut clean_cur = eff_props.clone();
    let mut clean_prev = eff_prev.clone();

    if matches!(
        canonical_id,
        "core/product-list" | "core/product-categories" | "core/related-products"
    ) && let Some(title_val) = clean_cur.remove("title")
    {
        if !title_val
            .as_str()
            .is_some_and(|s| !s.chars().any(char::is_control) && s.chars().count() <= 120)
        {
            return Err(BuilderError::Invalid(
                "Invalid legacy commerce block title prop",
            ));
        }
        if let Some(ref mut prev_map) = clean_prev {
            prev_map.remove("title");
        }
    }

    if canonical_id == "core/product-list" {
        for slug_key in ["category", "tag"] {
            if let Some(val) = clean_cur.remove(slug_key)
                && !valid_legacy_term_slug(&val)
            {
                return Err(BuilderError::Invalid(
                    "Invalid legacy product-list category/tag slug prop",
                ));
            }
            if let Some(ref mut prev_map) = clean_prev {
                prev_map.remove(slug_key);
            }
        }
    }

    schema
        .validate_values_with_html_policy(&clean_cur, clean_prev.as_ref(), allow_unfiltered_html)
        .map_err(BuilderError::Invalid)?;
    Ok(eff_props)
}
