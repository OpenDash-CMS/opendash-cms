//! Public request projection for package-owned declarative loop components.

use serde_json::Value;

pub(super) fn loop_entry_value(entry: &crate::content_render::EntryView) -> Value {
    let mut value = serde_json::to_value(entry).unwrap_or(Value::Null);
    if let Some(object) = value.as_object_mut() {
        object.retain(|key, _| {
            matches!(
                key.as_str(),
                "id" | "title"
                    | "url"
                    | "excerpt"
                    | "published_at"
                    | "reading_time_minutes"
                    | "cover_url"
                    | "cover_media"
                    | "author"
                    | "primary_category"
                    | "field_list"
            )
        });
        object.insert(
            "fields".to_owned(),
            serde_json::json!({"summary": entry.fields.get("summary")}),
        );
        if let Some(fields) = object.get_mut("field_list").and_then(Value::as_array_mut) {
            fields.retain(|field| field.get("is_entry_content") != Some(&Value::Bool(true)));
        }
    }
    // EntryView already contains only authorized public/preview media. Attach
    // the same server provenance used by field hydration for od_image().
    if let (Some(object), Some(cover)) = (value.as_object_mut(), entry.cover_media.as_ref()) {
        object.insert("cover".to_owned(), cover.clone());
    }
    if let Some(media) = value.get_mut("cover").and_then(Value::as_object_mut) {
        media.insert(
            crate::template_sec::MEDIA_PROVENANCE_KEY.to_owned(),
            Value::String(crate::template_sec::media_provenance_token().to_owned()),
        );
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
