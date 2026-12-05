use super::*;
use opendash_core::field_schema::FieldType;

pub(super) fn plain_text_from_field(
    definition: &opendash_core::field_schema::FieldSpec,
    value: &Value,
) -> Option<String> {
    let raw = match (definition.field_type, value) {
        (FieldType::Text | FieldType::Textarea | FieldType::Richtext, Value::String(s)) => {
            s.as_str()
        }
        _ => return None,
    };
    let clean = match definition.field_type {
        FieldType::Richtext => {
            let text = if opendash_core::builder_blocks::contains_blocks(raw) {
                opendash_core::builder_blocks::extract_visible_text(raw)
            } else {
                strip_richtext_to_plain(raw)
            };
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        FieldType::Text | FieldType::Textarea => {
            raw.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        _ => String::new(),
    };
    (!clean.is_empty()).then_some(clean)
}

pub(super) fn truncate_excerpt(text: &str) -> String {
    if text.chars().count() <= 200 {
        return text.to_owned();
    }
    let mut byte_at_197 = text.len();
    let mut last_ws_char_idx = None;
    let mut last_ws_byte_idx = 0;
    for (char_idx, (byte_idx, ch)) in text.char_indices().enumerate() {
        if char_idx == 197 {
            byte_at_197 = byte_idx;
            break;
        }
        if ch.is_whitespace() {
            last_ws_char_idx = Some(char_idx);
            last_ws_byte_idx = byte_idx;
        }
    }
    let cut_byte = match last_ws_char_idx {
        Some(idx) if idx >= 98 => last_ws_byte_idx,
        _ => byte_at_197,
    };
    let prefix = text[..cut_byte].trim_end();
    format!("{prefix}...")
}

pub(super) fn text_from_hydrated_value(
    field_type: opendash_core::field_schema::FieldType,
    hydrated: &Value,
    l10n: &CoreL10n,
) -> String {
    match field_type {
        FieldType::Media
        | FieldType::Gallery
        | FieldType::Link
        | FieldType::Icon
        | FieldType::Spacing
        | FieldType::Group
        | FieldType::Repeater
        | FieldType::Secret
        | FieldType::Tab
        | FieldType::Accordion
        | FieldType::Message => String::new(),
        FieldType::Boolean if hydrated.is_boolean() => if hydrated == &Value::Bool(true) {
            l10n.yes.as_ref()
        } else {
            l10n.no.as_ref()
        }
        .to_owned(),
        FieldType::EntryRef => {
            let titles: Vec<&str> = match hydrated {
                Value::Object(obj) => obj
                    .get("title")
                    .and_then(Value::as_str)
                    .into_iter()
                    .collect(),
                Value::Array(arr) => arr
                    .iter()
                    .filter_map(|v| {
                        v.as_object()
                            .and_then(|o| o.get("title"))
                            .and_then(Value::as_str)
                    })
                    .collect(),
                _ => Vec::new(),
            };
            titles.join(", ")
        }
        FieldType::TermRef => {
            let names: Vec<&str> = match hydrated {
                Value::Object(obj) => obj
                    .get("name")
                    .and_then(Value::as_str)
                    .into_iter()
                    .collect(),
                Value::Array(arr) => arr
                    .iter()
                    .filter_map(|v| {
                        v.as_object()
                            .and_then(|o| o.get("name"))
                            .and_then(Value::as_str)
                    })
                    .collect(),
                _ => Vec::new(),
            };
            names.join(", ")
        }
        _ => match hydrated {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            Value::Array(arr) => arr
                .iter()
                .filter_map(|v| match v {
                    Value::String(s) => Some(s.clone()),
                    Value::Null => None,
                    other => Some(other.to_string()),
                })
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        },
    }
}

pub(super) fn pure_media_fallback(val: &Value) -> Option<Value> {
    let url = media_url(val)?;
    let id = val.as_str()?;
    Some(serde_json::json!({
        "id": id,
        "kind": "image",
        "url": url,
        "thumbnail_url": format!("/media/{id}/thumbnail"),
        "width": null,
        "height": null,
        "alt": "",
        "version": 1,
        "variants": [],
        "webp_srcset": null,
        "fallback_srcset": null,
        crate::template_sec::MEDIA_PROVENANCE_KEY: crate::template_sec::media_provenance_token(),
    }))
}
