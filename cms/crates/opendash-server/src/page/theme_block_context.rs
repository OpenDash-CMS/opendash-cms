//! Public request projection for package-owned declarative loop components.

use serde_json::Value;

pub(super) fn loop_entry_value(entry: &crate::content_render::EntryView) -> Value {
    let mut value = serde_json::to_value(entry).unwrap_or(Value::Null);
    if let Some(object) = value.as_object_mut() {
        object.retain(|key, _| {
            matches!(
                key.as_str(),
                "id" | "title"
                    | "slug"
                    | "type_key"
                    | "url"
                    | "excerpt"
                    | "published_at"
                    | "reading_time_minutes"
                    | "cover_url"
                    | "cover_media"
                    | "featured_image"
                    | "author"
                    | "primary_category"
                    | "all_terms"
                    | "terms"
                    | "field_list"
            )
        });
        let excluded_keys: std::collections::BTreeSet<&str> = entry
            .field_list
            .iter()
            .filter(|f| f.is_entry_content)
            .map(|f| f.key.as_str())
            .chain(entry.richtext_html.keys().map(String::as_str))
            .collect();
        let fields_map: serde_json::Map<String, Value> = entry
            .fields
            .iter()
            .filter(|(k, _)| !excluded_keys.contains(k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        object.insert("fields".to_owned(), Value::Object(fields_map));
        if let Some(fields) = object.get_mut("field_list").and_then(Value::as_array_mut) {
            fields.retain(|field| field.get("is_entry_content") != Some(&Value::Bool(true)));
        }
    }
    // EntryView already contains only authorized public/preview media. Copy
    // cover_media to legacy `cover` key and stamp server provenance when present;
    // entry.fields media objects already carry provenance from DB hydration.
    if let (Some(object), Some(cover)) = (
        value.as_object_mut(),
        entry.featured_image.as_ref().or(entry.cover_media.as_ref()),
    ) {
        if !object.contains_key("cover") {
            object.insert("cover".to_owned(), cover.clone());
        }
        if !object.contains_key("featured_image") {
            object.insert("featured_image".to_owned(), cover.clone());
        }
    }
    for key in ["cover", "cover_media", "featured_image"] {
        if let Some(media) = value.get_mut(key).and_then(Value::as_object_mut) {
            media.insert(
                crate::template_sec::MEDIA_PROVENANCE_KEY.to_owned(),
                Value::String(crate::template_sec::media_provenance_token().to_owned()),
            );
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_authorized_cover_for_declarative_loop_images() {
        let entry = crate::content_render::EntryView {
            cover_media: Some(serde_json::json!({"id": "fixture", "url": "/media/fixture/file"})),
            ..Default::default()
        };
        let projected = loop_entry_value(&entry);
        assert_eq!(projected["cover"]["url"], "/media/fixture/file");
        assert_eq!(
            projected["cover"][crate::template_sec::MEDIA_PROVENANCE_KEY],
            crate::template_sec::media_provenance_token()
        );
        assert!(loop_entry_value(&Default::default()).get("cover").is_none());
    }
}
