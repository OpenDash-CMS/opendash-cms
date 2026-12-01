//! Public request projection for package-owned declarative loop components.

use serde_json::Value;

pub(super) fn loop_entry_value(entry: &crate::content_render::EntryView) -> Value {
    let mut value = serde_json::to_value(entry).unwrap_or(Value::Null);
    // EntryView already contains only authorized public/preview media. Attach
    // the same server provenance used by field hydration for od_image().
    if let Some(media) = value.get_mut("cover").and_then(Value::as_object_mut) {
        media.insert(
            crate::template_sec::MEDIA_PROVENANCE_KEY.to_owned(),
            Value::String(crate::template_sec::media_provenance_token().to_owned()),
        );
    }
    value
}
