use super::*;

pub fn valid_field_value(field: &crate::field_schema::FieldSpec, value: &Value) -> bool {
    let empty = BTreeMap::new();
    valid_field_value_in_context(field, value, std::slice::from_ref(field), &empty, true)
}

pub fn valid_field_value_in_context(
    field: &crate::field_schema::FieldSpec,
    value: &Value,
    root_specs: &[crate::field_schema::FieldSpec],
    root_values: &BTreeMap<String, Value>,
    visible: bool,
) -> bool {
    valid_field_value_in_context_with_html_policy(
        field,
        value,
        root_specs,
        root_values,
        visible,
        None,
        false,
    )
}

pub fn valid_field_value_in_context_with_html_policy(
    field: &crate::field_schema::FieldSpec,
    value: &Value,
    root_specs: &[crate::field_schema::FieldSpec],
    root_values: &BTreeMap<String, Value>,
    visible: bool,
    prev_val: Option<&Value>,
    allow_unfiltered_html: bool,
) -> bool {
    crate::field_schema::validate_field_value_with_html_policy(
        field,
        crate::field_schema::FieldContext::Content,
        value,
        visible,
        true,
        false,
        prev_val,
        root_specs,
        root_values,
        None,
        true,
        allow_unfiltered_html,
    )
    .is_ok()
}

/// The domain checks opaque media identifier syntax; the server storage layer
/// additionally verifies each image/gallery ID exists before saving entries.
pub fn valid_media_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value.bytes().all(|c| {
            c.is_ascii_lowercase()
                || c.is_ascii_uppercase()
                || c.is_ascii_digit()
                || c == b'-'
                || c == b'_'
        })
}
