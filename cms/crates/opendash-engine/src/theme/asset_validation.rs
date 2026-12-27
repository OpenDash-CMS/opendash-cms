//! Shared asset security validators for OpenDash Theme Format V1 packaging and live writes.

use crate::package::V2_MAX_THEME_BINARY_BYTES;

use super::package_limits::MAX_ACTIVE_ASSET_BYTES;

const HTML_POLYGLOT_PREFIXES: &[&[u8]] =
    &[b"<!doctype", b"<html", b"<script", b"<iframe", b"<body"];

/// Rejects oversized binary theme assets and HTML/script polyglot leading payloads while
/// preserving compact placeholder fixtures used across unit tests.
pub fn validate_binary_asset_bytes(_rel_path: &str, bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() > V2_MAX_THEME_BINARY_BYTES {
        return Err("Binary theme asset exceeds the 16 MiB limit.");
    }
    let trimmed = bytes
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(32)
        .map(|b| b.to_ascii_lowercase())
        .collect::<Vec<u8>>();
    if HTML_POLYGLOT_PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
    {
        return Err("Binary theme asset cannot start with HTML or script markup.");
    }
    Ok(())
}

/// Validates standalone `assets/*.svg` files: caps at 512 KiB and blocks active XSS vectors
/// (`<script>`, `<foreignObject>`, `javascript:`, `vbscript:`, inline `on*=` attributes)
/// while keeping inline `<style>` and presentation SVG markup intact.
pub(crate) fn validate_svg_asset_source(src: &str) -> Result<(), &'static str> {
    if src.contains('\0') {
        return Err("Theme v1 SVG asset cannot contain NUL bytes.");
    }
    if src.len() > MAX_ACTIVE_ASSET_BYTES || src.trim().is_empty() {
        return Err("Theme v1 SVG asset is empty or exceeds the 512 KiB limit.");
    }
    let lower = src.to_ascii_lowercase();
    for forbidden in [
        "<script",
        "</script",
        "<foreignobject",
        "javascript:",
        "vbscript:",
    ] {
        if lower.contains(forbidden) {
            return Err("Theme v1 SVG asset contains forbidden active script markup.");
        }
    }
    if contains_svg_inline_event_handler(lower.as_bytes()) {
        return Err("Theme v1 SVG asset cannot contain inline event handler attributes.");
    }
    Ok(())
}

fn contains_svg_inline_event_handler(bytes: &[u8]) -> bool {
    let mut i = 0usize;
    while i < bytes.len() {
        if (bytes[i].is_ascii_whitespace() || matches!(bytes[i], b'/' | b'<' | b'"' | b'\''))
            && bytes.get(i + 1) == Some(&b'o')
            && bytes.get(i + 2) == Some(&b'n')
        {
            let mut j = i + 3;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            if j > i + 3 {
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if bytes.get(j) == Some(&b'=') {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

pub fn validate_theme_text_asset_source(
    rel_path: &str,
    bytes: &[u8],
    src: &str,
) -> Result<(), super::ThemeValidationError> {
    use crate::package::V2ZipError;
    if rel_path.ends_with(".css") {
        if let Err(msg) = crate::template_sec::validate_trusted_css_breakout_only(src) {
            return Err(super::ThemeValidationError::from_diag(
                msg,
                super::diag_from_css_error(rel_path, src, msg),
                V2ZipError::BadRequest(msg),
            ));
        }
    } else if rel_path.ends_with(".svg") {
        if let Err(msg) = validate_svg_asset_source(src) {
            return Err(super::ThemeValidationError::from_diag(
                msg,
                opendash_core::theme::TemplateDiagnostic::new(rel_path, "unsafe_svg_asset", msg),
                V2ZipError::BadRequest(msg),
            ));
        }
    } else if rel_path.ends_with(".json")
        || rel_path.ends_with(".webmanifest")
        || rel_path.ends_with(".map")
        || rel_path.ends_with(".gltf")
    {
        serde_json::from_slice::<serde_json::Value>(bytes).map_err(|err| {
            super::ThemeValidationError::from_diag(
                "Invalid JSON file.",
                super::diag_from_json_error(rel_path, bytes, &err),
                V2ZipError::BadRequest("Invalid JSON file."),
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_inline_event_handlers_with_non_whitespace_delimiters_rejected() {
        for bad in [
            r#"<svg/onload=alert(1)></svg>"#,
            r#"<svg	onload=alert(1)></svg>"#,
            r#"<svg><a"onclick=alert(1)>x</a></svg>"#,
            r#"<svg><a'onmouseover=alert(1)>x</a></svg>"#,
        ] {
            assert!(validate_svg_asset_source(bad).is_err(), "{bad}");
        }
        assert!(
            validate_svg_asset_source(r#"<svg viewBox="0 0 10 10" data-action="ok"></svg>"#)
                .is_ok()
        );
    }
}
