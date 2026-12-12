//! Dedicated limits, allowlists, and case-collision checks for OpenDash Theme Format V1.

use std::collections::BTreeSet;

use opendash_core::{icons, theme::valid_theme_asset_path};

use super::block_files::parse_block_leaf_path;
use super::{
    TemplateDiagnostic, ThemeValidationError, V2ZipError, parse_theme_plugin_template_path,
};
use crate::package::{
    V2_MAX_THEME_ASSET_CODE_BYTES, V2_MAX_THEME_BINARY_BYTES, V2_MAX_THEME_TEMPLATE_TEXT_BYTES,
};

pub(crate) const MAX_THEME_BLOCKS: usize = 256;
pub(crate) const MAX_PLUGIN_BLOCKS: usize = 32;
pub(crate) const MAX_THEME_FIELD_GROUPS: usize = 64;
pub(super) const MAX_ACTIVE_ASSET_BYTES: usize = 512 * 1024;
pub const MAX_THEME_LOCALE_FILES: usize = 32;

pub(crate) fn check_case_folding_collisions<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> Result<(), ThemeValidationError> {
    let mut seen = BTreeSet::new();
    for rel in paths {
        let lower = rel.to_ascii_lowercase();
        if !seen.insert(lower) {
            let msg = "Theme v1 contains paths that collide under case-insensitive filesystems.";
            return Err(ThemeValidationError::from_diag(
                msg,
                TemplateDiagnostic::new(rel, "case_collision", msg),
                V2ZipError::BadRequest(msg),
            ));
        }
    }
    Ok(())
}

pub fn theme_entry_cap_and_allowlist(rel_path: &str) -> Result<usize, &'static str> {
    if rel_path == "icons.json" {
        return Ok(icons::metadata::MAX_METADATA_BYTES);
    }
    if rel_path == "theme.json" {
        return Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES);
    }
    if rel_path == "functions.js" {
        return Ok(crate::plugin::package::MAX_WASM_BYTES);
    }

    if rel_path.starts_with("blocks/") {
        if parse_block_leaf_path(rel_path, 64).is_some() {
            return Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES);
        }
        return Err("Đường dẫn blocks/<slug>/ của theme v1 không hợp lệ.");
    }

    let (parent, name) = match rel_path.rsplit_once('/') {
        Some((parent, name)) => (parent, name),
        None => ("", rel_path),
    };

    if rel_path.starts_with("assets/") {
        if !valid_theme_asset_path(rel_path) {
            return Err("Đường dẫn assets theme v1 không đúng schema D01.");
        }
        let ext = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();
        return match ext.as_str() {
            "css" | "js" | "mjs" | "json" | "map" | "gltf" => Ok(V2_MAX_THEME_ASSET_CODE_BYTES),
            "txt" => Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
            "svg" | "webmanifest" => Ok(MAX_ACTIVE_ASSET_BYTES),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "ico" | "woff2" | "woff" | "ttf"
            | "otf" | "mp4" | "webm" | "mp3" | "wav" | "ogg" | "glb" | "pdf" => {
                Ok(V2_MAX_THEME_BINARY_BYTES)
            }
            _ => Err("Định dạng assets theme v1 không được cho phép."),
        };
    }

    if !parent.is_empty()
        && parent.split('/').any(|segment| {
            segment.is_empty()
                || segment.starts_with('.')
                || !segment.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')
                })
        })
    {
        return Err("Tên thư mục theme v1 không hợp lệ.");
    }

    let is_html = name.ends_with(".html");
    let is_json = name.ends_with(".json");
    let is_l10n = name.ends_with(".pot") || name.ends_with(".po") || name.ends_with(".mo");
    let safe_file_name = name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.'));
    if !safe_file_name || name.starts_with('.') || name.contains("..") {
        return Err("Tên file theme v1 không hợp lệ.");
    }

    if parent == "icons" && name.ends_with(".svg") {
        let stem = name.strip_suffix(".svg").unwrap_or("");
        if icons::valid_custom_icon_name(stem) {
            return Ok(icons::MAX_CUSTOM_ICON_SVG_BYTES);
        }
        return Err("Invalid SVG icon filename.");
    }

    let top_dir = parent.split('/').next().unwrap_or("");
    match parent {
        "" | "template-part" | "page-layouts" if is_html => Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        _ if is_json
            && (parent == "templates/commerce"
                || parent
                    .strip_prefix("templates/commerce/")
                    .is_some_and(|lc| !lc.contains('/') && lc.len() <= 32)) =>
        {
            Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES)
        }
        "commerce" | "templates/commerce" if is_html => Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        _ if parse_theme_plugin_template_path(rel_path).is_some() => {
            Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES)
        }
        _ if matches!(top_dir, "partials" | "layouts" | "macros" | "template-part") && is_html => {
            Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES)
        }
        "patterns" if is_json => Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        "languages" if is_l10n => Ok(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        _ => Err("Theme v1 package contains a file outside the root or allowed directories."),
    }
}
