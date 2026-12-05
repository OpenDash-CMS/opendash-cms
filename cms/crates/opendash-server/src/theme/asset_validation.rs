//! Shared asset security validators for OpenDash Theme Format V1 packaging and live writes.

use crate::package::V2_MAX_THEME_BINARY_BYTES;

use super::package_limits::MAX_ACTIVE_ASSET_BYTES;

const HTML_POLYGLOT_PREFIXES: &[&[u8]] = &[b"<!doctype", b"<html", b"<script", b"<iframe", b"<body"];

/// Rejects oversized binary theme assets and HTML/script polyglot leading payloads while
/// preserving compact placeholder fixtures used across unit tests.
pub(crate) fn validate_binary_asset_bytes(
    _rel_path: &str,
    bytes: &[u8],
) -> Result<(), &'static str> {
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
        if bytes[i].is_ascii_whitespace()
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
