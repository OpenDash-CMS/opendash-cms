//! Magic-byte, size, and anti-polyglot security validators for Schema-4 plugin `assets/*`.

use crate::package::{V2_MAX_RASTER_BYTES, V2_MAX_THEME_ASSET_TEXT_BYTES};

pub(crate) const MAX_PLUGIN_TEXT_ASSET_BYTES: usize = V2_MAX_THEME_ASSET_TEXT_BYTES;
pub(crate) const MAX_PLUGIN_BINARY_ASSET_BYTES: usize = V2_MAX_RASTER_BYTES;
pub(crate) const MAX_MCP_PLUGIN_BINARY_BYTES: usize = 2_621_440;

const POLYGLOT_PREFIXES: &[&[u8]] = &[
    b"<svg",
    b"<?xml",
    b"<html",
    b"<!doctype",
    b"<script",
    b"<iframe",
    b"<body",
    b"<?php",
];

pub(crate) fn is_text_plugin_asset(rel_path: &str) -> bool {
    let Some(mime) = opendash_core::plugin::public_asset_mime(rel_path) else {
        return false;
    };
    mime.starts_with("text/")
}

fn contains_polyglot_markup(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"\0asm") {
        return true;
    }
    let trimmed = bytes
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(32)
        .map(|b| b.to_ascii_lowercase())
        .collect::<Vec<u8>>();
    if POLYGLOT_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
        return true;
    }
    let head = bytes
        .iter()
        .take(256)
        .map(|b| b.to_ascii_lowercase())
        .collect::<Vec<u8>>();
    head.windows(4).any(|w| w == b"<svg") || head.windows(7).any(|w| w == b"<script")
}

fn has_valid_magic_bytes(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "avif" => {
            bytes.len() >= 12
                && &bytes[4..8] == b"ftyp"
                && matches!(&bytes[8..12], b"avif" | b"avis" | b"mif1")
        }
        "ico" => {
            bytes.starts_with(&[0x00, 0x00, 0x01, 0x00])
                || bytes.starts_with(&[0x00, 0x00, 0x02, 0x00])
        }
        "woff2" => bytes.starts_with(b"wOF2"),
        "woff" => bytes.starts_with(b"wOFF"),
        "ttf" => {
            bytes.starts_with(&[0x00, 0x01, 0x00, 0x00]) || bytes.starts_with(b"true")
        }
        "otf" => bytes.starts_with(b"OTTO"),
        _ => false,
    }
}

pub(crate) fn validate_binary_plugin_asset(
    rel_path: &str,
    bytes: &[u8],
) -> Result<(), &'static str> {
    if bytes.is_empty() {
        return Err("Binary plugin asset under assets/ cannot be empty.");
    }
    if bytes.len() > MAX_PLUGIN_BINARY_ASSET_BYTES {
        return Err("Binary plugin asset exceeds the 8 MiB limit.");
    }
    if contains_polyglot_markup(bytes) {
        return Err("Binary plugin asset contains disallowed active markup or Wasm prefix.");
    }
    let ext = rel_path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !has_valid_magic_bytes(&ext, bytes) {
        return Err("Binary plugin asset magic bytes do not match its file extension.");
    }
    Ok(())
}

pub(crate) fn validate_plugin_asset_entry(
    rel_path: &str,
    bytes: &[u8],
) -> Result<(), &'static str> {
    if opendash_core::plugin::public_asset_mime(rel_path).is_none() {
        return Err(
            "Plugin assets/ only supports safe public extensions (css, js, mjs, png, jpg, jpeg, webp, gif, avif, ico, woff2, woff, ttf, otf).",
        );
    }
    if is_text_plugin_asset(rel_path) {
        if bytes.len() > MAX_PLUGIN_TEXT_ASSET_BYTES {
            return Err("Text asset under assets/ exceeds the 2 MiB limit.");
        }
        if bytes.contains(&0) {
            return Err("Text asset under assets/ cannot contain NUL bytes.");
        }
        std::str::from_utf8(bytes)
            .map_err(|_| "Text asset under assets/ must be valid UTF-8.")?;
        return Ok(());
    }
    validate_binary_plugin_asset(rel_path, bytes)
}
