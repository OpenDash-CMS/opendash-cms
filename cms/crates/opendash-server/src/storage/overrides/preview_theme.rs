use std::collections::BTreeMap;
use std::path::Path;

use opendash_core::theme::ThemeManifest;
use sqlx::SqlitePool;

use crate::error::ApiResult;
use crate::storage::theme::{
    ActiveTheme, RevisionDurabilityStatus, find_revision_by_id, parse_folder_provenance,
    read_folder_theme_files, resolve_revision_source, validate_folder_theme_files,
    verify_revision_durability,
};

/// Loads an arbitrary installed ZIP revision or `folder:<slug>` theme for Admin `?preview_theme=`.
/// Returns `Ok(None)` if the revision/folder does not exist or fails validation.
pub async fn load_preview_theme_by_revision(
    db: &SqlitePool,
    themes_root: &Path,
    revision_id: &str,
) -> ApiResult<Option<ActiveTheme>> {
    let mut files_guard = Some(crate::package_fs::gate().read().await);
    if let Some(slug) = revision_id.strip_prefix("folder:") {
        let Ok(files) = read_folder_theme_files(themes_root, slug) else {
            return Ok(None);
        };
        drop(files_guard.take());
        let Ok((pkg, file_digests, content_digest)) = validate_folder_theme_files(files) else {
            return Ok(None);
        };
        let _dir_guard = crate::package_fs::gate().read().await;
        let dir = themes_root.join(slug);
        return build_active_theme_from_dir(
            revision_id.to_owned(),
            format!("folder-{slug}-{}", &content_digest[..12]),
            pkg.manifest,
            &dir,
            &file_digests,
            pkg.loader_templates,
            None,
        );
    }

    let Some(revision) = find_revision_by_id(db, revision_id).await? else {
        return Ok(None);
    };
    let registered_folder_slug = revision.registered_folder_slug();
    if let Some(slug) = registered_folder_slug.as_deref() {
        let Some(package) =
            crate::storage::package_installations::find_by_folder_slug(db, "theme", slug).await?
        else {
            return Ok(None);
        };
        if package.availability == "removed" {
            return Ok(None);
        }
        let Ok(files) = read_folder_theme_files(themes_root, slug) else {
            return Ok(None);
        };
        drop(files_guard.take());
        let Ok((pkg, file_digests, content_digest)) = validate_folder_theme_files(files) else {
            return Ok(None);
        };
        let _dir_guard = crate::package_fs::gate().read().await;
        let dir = themes_root.join(slug);
        return build_active_theme_from_dir(
            revision.revision_id,
            content_digest,
            pkg.manifest,
            &dir,
            &file_digests,
            pkg.loader_templates,
            Some(slug.to_owned()),
        );
    }
    if let Some(slug) = parse_folder_provenance(&revision.provenance_json) {
        let Ok(files) = read_folder_theme_files(themes_root, &slug) else {
            return Ok(None);
        };
        drop(files_guard.take());
        let Ok((pkg, file_digests, content_digest)) = validate_folder_theme_files(files) else {
            return Ok(None);
        };
        let _dir_guard = crate::package_fs::gate().read().await;
        let dir = themes_root.join(&slug);
        return build_active_theme_from_dir(
            revision.revision_id,
            format!("folder-{slug}-{}", &content_digest[..12]),
            pkg.manifest,
            &dir,
            &file_digests,
            pkg.loader_templates,
            None,
        );
    }
    if verify_revision_durability(themes_root, &revision) != RevisionDurabilityStatus::Valid {
        return Ok(None);
    }
    let Ok(manifest) = serde_json::from_str::<ThemeManifest>(&revision.manifest_json) else {
        return Ok(None);
    };
    if manifest.validate().is_err() {
        return Ok(None);
    }
    let rev_dir = resolve_revision_source(
        themes_root,
        &revision.revision_digest,
        &revision.provenance_json,
    );
    let mut loader_templates = BTreeMap::new();
    for rel_path in revision.file_digests.keys() {
        if crate::theme::is_loader_template_path(rel_path)
            && let Ok(source) = std::fs::read_to_string(rev_dir.join(rel_path))
        {
            loader_templates.insert(rel_path.clone(), source);
        }
    }
    build_active_theme_from_dir(
        revision.revision_id,
        revision.revision_digest.clone(),
        manifest,
        &rev_dir,
        &revision.file_digests,
        loader_templates,
        registered_folder_slug,
    )
}

pub(crate) fn build_active_theme_from_dir(
    revision_id: String,
    revision_digest: String,
    manifest: ThemeManifest,
    rev_dir: &Path,
    file_digests: &BTreeMap<String, String>,
    loader_templates: BTreeMap<String, String>,
    registered_folder_slug: Option<String>,
) -> ApiResult<Option<ActiveTheme>> {
    let mut templates = BTreeMap::new();
    for declaration in &manifest.templates {
        let Ok(key) = declaration.canonical_key() else {
            return Ok(None);
        };
        let Ok(source) = std::fs::read_to_string(rev_dir.join(&declaration.file)) else {
            return Ok(None);
        };
        templates.insert(key, source);
    }
    let mut parts = BTreeMap::new();
    for (key, file) in &manifest.parts {
        let Ok(source) = std::fs::read_to_string(rev_dir.join(file)) else {
            return Ok(None);
        };
        parts.insert(key.clone(), source);
    }
    let mut page_layouts = BTreeMap::new();
    for layout in &manifest.page_layouts {
        let Ok(source) = std::fs::read_to_string(rev_dir.join(&layout.file)) else {
            return Ok(None);
        };
        page_layouts.insert(layout.key.clone(), source);
    }
    let mut l10n_catalogs = BTreeMap::new();
    let domain = manifest
        .text_domain
        .as_deref()
        .unwrap_or(&manifest.theme_id);
    for rel_path in file_digests.keys() {
        if let Some(rest) = rel_path.strip_prefix("languages/") {
            if let Some(stem) = rest.strip_suffix(".mo")
                && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
                && let Ok(canon) = opendash_core::l10n::canonicalize_locale_code(raw_loc)
                && let Ok(bytes) = std::fs::read(rev_dir.join(rel_path))
                && let Ok(cat) = opendash_core::l10n::parse_mo(&bytes)
            {
                l10n_catalogs.insert(canon, std::sync::Arc::new(cat));
            } else if let Some(stem) = rest.strip_suffix(".po")
                && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
                && let Ok(canon) = opendash_core::l10n::canonicalize_locale_code(raw_loc)
                && !l10n_catalogs.contains_key(&canon)
                && let Ok(text) = std::fs::read_to_string(rev_dir.join(rel_path))
                && let Ok(cat) = opendash_core::l10n::parse_po(&text)
            {
                l10n_catalogs.insert(canon, std::sync::Arc::new(cat));
            }
        }
    }
    let effective_assets: Vec<String> = if manifest.assets.is_empty() {
        file_digests
            .keys()
            .filter(|k| k.starts_with("assets/") && opendash_core::theme::valid_theme_asset_path(k))
            .cloned()
            .collect()
    } else {
        manifest.assets.clone()
    };
    let mut custom_icons = BTreeMap::new();
    for rel_path in file_digests.keys() {
        if let Some(icon_file) = rel_path.strip_prefix("icons/")
            && let Some(icon_name) = icon_file.strip_suffix(".svg")
            && let Ok(raw_svg) = std::fs::read_to_string(rev_dir.join(rel_path))
            && let Ok(sanitized) =
                opendash_core::icons::sanitize_custom_svg_icon(icon_name, &raw_svg)
        {
            custom_icons.insert(sanitized.name.clone(), sanitized);
        }
    }
    Ok(Some(ActiveTheme {
        revision_id,
        compiled_digest: revision_digest.clone(),
        revision_digest,
        registered_folder_slug,
        manifest,
        templates,
        parts,
        page_layouts,
        loader_templates,
        l10n_catalogs,
        effective_assets,
        custom_icons,
        is_preview_theme: true,
    }))
}
