//! Closed, read-only projection for option-backed semantic component leaves.
use super::*;

pub(crate) fn component_display_options(
    options: &BTreeMap<String, serde_json::Value>,
) -> serde_json::Value {
    let mut display = serde_json::Map::new();
    for key in [
        "hero_eyebrow",
        "hero_title",
        "hero_description",
        "editorial_name",
        "editorial_bio",
    ] {
        display.insert(
            key.into(),
            options
                .get(key)
                .filter(|v| v.is_string())
                .cloned()
                .unwrap_or_else(|| serde_json::json!("")),
        );
    }
    for key in [
        "hero_primary",
        "hero_secondary",
        "contact_cta",
        "intro_page",
        "posts_link",
    ] {
        let mut link = serde_json::json!({"url":"","label":"","title":""});
        if let Some(value) = options.get(key).and_then(serde_json::Value::as_object) {
            for field in ["url", "label", "title"] {
                if let Some(value) = value.get(field).filter(|v| v.is_string()) {
                    link[field] = value.clone();
                }
            }
        }
        display.insert(key.into(), link);
    }
    for key in ["enable_toc", "enable_bookmarks"] {
        display.insert(
            key.into(),
            serde_json::json!(
                options
                    .get(key)
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false)
            ),
        );
    }
    for key in ["editorial_avatar", "topics_page", "featured_post"] {
        display.insert(key.into(), options.get(key).cloned().unwrap_or_default());
    }
    for key in ["topic_cards", "tag_links"] {
        display.insert(
            key.into(),
            options
                .get(key)
                .filter(|v| v.is_array())
                .cloned()
                .unwrap_or_else(|| serde_json::json!([])),
        );
    }
    serde_json::Value::Object(display)
}
