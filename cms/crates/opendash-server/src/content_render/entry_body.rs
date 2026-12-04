//! Clean entry body RichText extraction & sanitization up to 4 MiB for `core/entry-content`.

use super::*;

pub const MAX_ENTRY_BODY_RICHTEXT_BYTES: usize = opendash_core::richtext::MAX_RICHTEXT_OUTPUT_BYTES;

/// Identify the same core-managed field consumed by Entry Content.
pub fn is_entry_content_field(key: &str, kind: opendash_core::field_schema::FieldType) -> bool {
    key == "body" && kind == opendash_core::field_schema::FieldType::Richtext
}

pub fn sanitize_entry_body_richtext(raw: &str) -> Result<String, &'static str> {
    opendash_core::richtext::sanitize_richtext_with_limits(
        raw,
        MAX_ENTRY_BODY_RICHTEXT_BYTES,
        MAX_ENTRY_BODY_RICHTEXT_BYTES,
    )
}

/// Extracts and renders pure classic `body` RichText (unfiltered when `allow_unfiltered_html` is
/// enabled for the entry author, sanitized otherwise), registering in `richtext_nonces` when given.
pub fn render_entry_body_fragment_with_policy(
    values: &BTreeMap<String, Value>,
    effective_schema: &EffectiveContentSchema,
    is_preview: bool,
    allow_unfiltered_html: bool,
    mut richtext_nonces: Option<&mut crate::template_sec::RichTextNonceTable>,
) -> Option<String> {
    let body_fe = effective_schema.effective_fields.get("body")?;
    if body_fe.effective_status != EffectiveFieldStatus::Active
        || !is_entry_content_field(&body_fe.definition.key, body_fe.definition.field_type)
    {
        return None;
    }
    let (min_view_role, _, exposure) = body_fe.definition.effective_acl();
    if exposure != PublicExposure::Public || min_view_role > FieldRole::Editor {
        return None;
    }
    let raw = values.get("body").and_then(Value::as_str)?;
    if raw.trim().is_empty() || opendash_core::builder_blocks::contains_blocks(raw) {
        return None;
    }
    let clean_res = if allow_unfiltered_html {
        opendash_core::richtext::validate_unfiltered_html(raw, MAX_ENTRY_BODY_RICHTEXT_BYTES, false)
            .map(|()| raw.to_owned())
    } else {
        sanitize_entry_body_richtext(raw)
    };
    let clean = clean_res
        .ok()
        .map(|clean| {
            if is_preview {
                clean.replace("src=\"/media/", "src=\"/api/admin/media/")
            } else {
                clean
            }
        })
        .filter(|clean| !clean.trim().is_empty())?;
    if let Some(table) = richtext_nonces.as_deref_mut() {
        table.register_sanitized(clean).ok()
    } else {
        Some(clean)
    }
}

/// Extracts and sanitizes pure classic `body` RichText (if active, public, editor-readable,
/// and non-Builder). Returns `None` if `body` is absent, private, hidden, or Builder AST.
pub fn render_entry_body_fragment(
    values: &BTreeMap<String, Value>,
    effective_schema: &EffectiveContentSchema,
    is_preview: bool,
) -> Option<String> {
    render_entry_body_fragment_with_policy(values, effective_schema, is_preview, false, None)
}
