//! In-memory validation and assembly of a `LiveThemeBundle` from disk bytes.

use std::{collections::BTreeMap, sync::Arc};

use opendash_core::l10n::{canonicalize_locale_code, parse_mo, parse_po};

use super::live_cache::LiveThemeBundle;
use super::*;

#[derive(Debug)]
pub(super) enum LiveBundleBuildError {
    ThemeIdMismatch(String),
    TransientManifestJson(String),
    Validation(String),
}

fn strip_incomplete_blocks(files: &mut BTreeMap<String, Vec<u8>>) {
    let mut has_json = std::collections::BTreeSet::new();
    let mut has_html = std::collections::BTreeSet::new();
    for path in files.keys() {
        if let Some(rest) = path.strip_prefix("blocks/")
            && let Some((slug, leaf)) = rest.split_once('/')
        {
            if leaf == "block.json" {
                has_json.insert(slug.to_owned());
            } else if leaf == "render.html" {
                has_html.insert(slug.to_owned());
            }
        }
    }
    let incomplete: std::collections::BTreeSet<String> =
        has_json.symmetric_difference(&has_html).cloned().collect();
    if !incomplete.is_empty() {
        files.retain(|path, _| {
            let Some(rest) = path.strip_prefix("blocks/") else {
                return true;
            };
            let Some((slug, _)) = rest.split_once('/') else {
                return true;
            };
            !incomplete.contains(slug)
        });
    }
}

pub(super) fn build_live_bundle_from_files(
    mut files: BTreeMap<String, Vec<u8>>,
    slug: &str,
    expected_theme_id: &str,
    fingerprint: String,
) -> Result<LiveThemeBundle, LiveBundleBuildError> {
    if let Some(raw_bytes) = files.get("theme.json") {
        let raw_val = serde_json::from_slice::<serde_json::Value>(raw_bytes).map_err(|e| {
            LiveBundleBuildError::TransientManifestJson(format!(
                "theme.json has a temporary JSON error: {e}"
            ))
        })?;
        if let Some(disk_id) = raw_val.get("theme_id").and_then(|v| v.as_str())
            && disk_id != expected_theme_id
        {
            return Err(LiveBundleBuildError::ThemeIdMismatch(format!(
                "The theme ID in theme.json ('{disk_id}') does not match the installed package ('{expected_theme_id}').",
            )));
        }
    }
    strip_incomplete_blocks(&mut files);
    let pkg = crate::theme::validate_theme_files_detailed(files)
        .map_err(|e| LiveBundleBuildError::Validation(e.summary))?;
    if pkg.manifest.theme_id != expected_theme_id {
        return Err(LiveBundleBuildError::ThemeIdMismatch(format!(
            "The theme ID in theme.json ('{}') does not match the installed package ('{expected_theme_id}').",
            pkg.manifest.theme_id
        )));
    }
    assemble_live_bundle_from_pkg(pkg, slug, fingerprint)
}

pub(super) fn assemble_live_bundle_from_pkg(
    pkg: crate::theme::ThemePackage,
    slug: &str,
    fingerprint: String,
) -> Result<LiveThemeBundle, LiveBundleBuildError> {
    let str_file = |rel: &str| -> Result<String, LiveBundleBuildError> {
        let bytes = pkg.files.get(rel).ok_or_else(|| {
            LiveBundleBuildError::Validation(format!("File '{rel}' is missing from the theme."))
        })?;
        String::from_utf8(bytes.clone()).map_err(|_| {
            LiveBundleBuildError::Validation(format!("File '{rel}' is not valid UTF-8."))
        })
    };
    let mut templates = BTreeMap::new();
    for decl in &pkg.manifest.templates {
        let key = decl
            .canonical_key()
            .map_err(|msg| LiveBundleBuildError::Validation(msg.to_owned()))?;
        templates.insert(key, str_file(&decl.file)?);
    }
    let mut parts = BTreeMap::new();
    for (k, file) in &pkg.manifest.parts {
        parts.insert(k.clone(), str_file(file)?);
    }
    let mut page_layouts = BTreeMap::new();
    for layout in &pkg.manifest.page_layouts {
        page_layouts.insert(layout.key.clone(), str_file(&layout.file)?);
    }
    let mut l10n_catalogs = BTreeMap::new();
    let domain = pkg
        .manifest
        .text_domain
        .as_deref()
        .unwrap_or(&pkg.manifest.theme_id);
    for (rel_path, bytes) in &pkg.files {
        if let Some(rest) = rel_path.strip_prefix("languages/") {
            if let Some(stem) = rest.strip_suffix(".mo")
                && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
                && let Ok(canon) = canonicalize_locale_code(raw_loc)
                && let Ok(cat) = parse_mo(bytes)
            {
                l10n_catalogs.insert(canon, Arc::new(cat));
            } else if let Some(stem) = rest.strip_suffix(".po")
                && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
                && let Ok(canon) = canonicalize_locale_code(raw_loc)
                && !l10n_catalogs.contains_key(&canon)
                && let Ok(text) = std::str::from_utf8(bytes)
                && let Ok(cat) = parse_po(text)
            {
                l10n_catalogs.insert(canon, Arc::new(cat));
            }
        }
    }
    let mut custom_icons = BTreeMap::new();
    for (rel_path, bytes) in &pkg.files {
        if let Some(icon_file) = rel_path.strip_prefix("icons/")
            && let Some(icon_name) = icon_file.strip_suffix(".svg")
            && let Ok(raw_svg) = std::str::from_utf8(bytes)
            && let Ok(sanitized) =
                opendash_core::icons::sanitize_custom_svg_icon(icon_name, raw_svg)
        {
            custom_icons.insert(sanitized.name.clone(), sanitized);
        }
    }
    let declarations = crate::theme::parse_theme_declarations(&pkg.manifest_json)
        .map_err(|msg| LiveBundleBuildError::Validation(msg.to_owned()))?;
    let block_policy = crate::theme::build_theme_block_url_policy(
        &pkg.manifest_json,
        &pkg.manifest.assets,
        &pkg.manifest.theme_id,
        &declarations,
    )
    .map_err(|msg| LiveBundleBuildError::Validation(msg.to_owned()))?;
    let blocks = crate::theme::collect_package_blocks(
        &pkg.files,
        &pkg.manifest.theme_id,
        Some(&block_policy),
    )
    .map_err(|msg| LiveBundleBuildError::Validation(msg.to_owned()))?;
    let functions_js = pkg.files.get("functions.js").cloned();
    let effective_assets = pkg.manifest.assets.clone();
    let resolved_manifest_json = serde_json::to_string(&pkg.manifest)
        .map_err(|e| LiveBundleBuildError::Validation(e.to_string()))?;
    let (content_digest, _) = compute_canonical_file_map_digest(&pkg.files);

    Ok(LiveThemeBundle {
        theme_id: pkg.manifest.theme_id.clone(),
        slug: slug.to_owned(),
        manifest: pkg.manifest,
        raw_manifest_json: pkg.manifest_json,
        resolved_manifest_json,
        templates,
        parts,
        page_layouts,
        loader_templates: pkg.loader_templates,
        l10n_catalogs,
        effective_assets,
        custom_icons,
        blocks,
        functions_js,
        compiled_digest: fingerprint.clone(),
        fingerprint,
        content_digest,
    })
}
