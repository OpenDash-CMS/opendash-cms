//! Host metadata for the exact files a plugin may publish.
use std::collections::HashSet;

pub fn public_asset_mime(path: &str) -> Option<&'static str> {
    if !crate::theme::valid_theme_asset_path(path)
        || crate::backup::validate_safe_relative_key(path).is_err()
        || path.split('/').count() > 5
    {
        return None;
    }
    match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "css" => Some("text/css; charset=utf-8"),
        "js" | "mjs" => Some("text/javascript; charset=utf-8"),
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "avif" => Some("image/avif"),
        "ico" => Some("image/x-icon"),
        "woff2" => Some("font/woff2"),
        "woff" => Some("font/woff"),
        "ttf" => Some("font/ttf"),
        "otf" => Some("font/otf"),
        _ => None,
    }
}

pub fn parse_public_asset_path(path: &str) -> Option<(&str, &str)> {
    let (slug, asset) = path.strip_prefix("/plugins/")?.split_once('/')?;
    (crate::package_storage::valid_package_slug(slug) && public_asset_mime(asset).is_some())
        .then_some((slug, asset))
}

pub fn public_asset_href(slug: &str, path: &str) -> Option<String> {
    (crate::package_storage::valid_package_slug(slug) && public_asset_mime(path).is_some())
        .then(|| format!("/plugins/{slug}/{path}"))
}

pub(super) fn take_public_assets(
    fields: &mut serde_json::Map<String, serde_json::Value>,
) -> Result<Vec<String>, &'static str> {
    if fields
        .get("manifest_schema")
        .and_then(serde_json::Value::as_u64)
        != Some(4)
    {
        // Preserve the original unknown-field rule for earlier manifests.
        return Ok(Vec::new());
    }
    let Some(value) = fields.remove("public_assets") else {
        return Ok(Vec::new());
    };
    let paths: Vec<String> = serde_json::from_value(value)
        .map_err(|_| "public_assets phải là danh sách đường dẫn tệp.")?;
    let mut unique = HashSet::new();
    for path in &paths {
        if public_asset_mime(path).is_none() || !unique.insert(path.to_ascii_lowercase()) {
            return Err("public_assets chứa đường dẫn không hợp lệ hoặc trùng lặp.");
        }
    }
    Ok(paths)
}
