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
    let mut source = load_preview_source(db, themes_root, revision_id).await?;
    if let Some(theme) = source.as_mut() {
        theme.attach_icons_from_pool(db).await?;
    }
    Ok(source)
}
async fn load_preview_source(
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
    let Ok(raw_manifest) = serde_json::from_str::<ThemeManifest>(&revision.manifest_json) else {
        return Ok(None);
    };
    let rev_dir = resolve_revision_source(
        themes_root,
        &revision.revision_digest,
        &revision.provenance_json,
    );
    let paths: std::collections::BTreeSet<String> =
        revision.file_digests.keys().cloned().collect();
    let Ok(manifest) = crate::storage::theme::resolve_revision_manifest_from_paths(
        &raw_manifest,
        &paths,
        Some(&rev_dir),
    ) else {
        return Ok(None);
    };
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
    if file_digests.contains_key("icons.json")
        && let Ok(raw) = std::fs::read(rev_dir.join("icons.json"))
        && let Err(msg) = opendash_core::icons::metadata::apply(&mut custom_icons, &raw)
    {
        eprintln!("{msg}");
    }
    let preview_blocks = match load_preview_blocks_from_dir(
        rev_dir,
        file_digests,
        &manifest,
        &effective_assets,
        &loader_templates,
    ) {
        Ok(blocks) => blocks,
        Err(()) => return Ok(None),
    };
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
        icon_catalog: None,
        custom_icons,
        preview_blocks,
        is_preview_theme: true,
    }))
}

fn load_preview_blocks_from_dir(
    rev_dir: &Path,
    file_digests: &BTreeMap<String, String>,
    manifest: &ThemeManifest,
    effective_assets: &[String],
    loader_templates: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, crate::storage::page::RegisteredBlockDef>, ()> {
    let mut block_files = BTreeMap::new();
    for rel_path in file_digests.keys() {
        if rel_path.starts_with("blocks/") {
            let bytes = std::fs::read(rev_dir.join(rel_path)).map_err(|_| ())?;
            block_files.insert(rel_path.clone(), bytes);
        }
    }
    if block_files.is_empty() {
        return Ok(BTreeMap::new());
    }
    let raw_manifest_json = std::fs::read_to_string(rev_dir.join("theme.json"))
        .or_else(|_| serde_json::to_string(manifest))
        .map_err(|_| ())?;
    let declarations =
        crate::theme::parse_theme_declarations(&raw_manifest_json).map_err(|_| ())?;
    let block_policy = crate::theme::build_theme_block_url_policy(
        &raw_manifest_json,
        effective_assets,
        &manifest.theme_id,
        &declarations,
    )
    .map_err(|_| ())?
    .with_block_loader_templates(crate::theme::filter_block_loader_templates(
        loader_templates,
    ));
    let Ok(theme_field_sets) = crate::theme::resolve_theme_field_sets_for_manifest(&manifest)
    else {
        return Err(());
    };
    let parsed_blocks = crate::theme::collect_package_blocks_with_sets(
        &block_files,
        &manifest.theme_id,
        Some(&block_policy),
        Some(&theme_field_sets),
    )
    .map_err(|_| ())?;
    let mut preview_blocks = BTreeMap::new();
    for (schema, template) in parsed_blocks {
        let schema_json = serde_json::to_string(&schema).map_err(|_| ())?;
        let digest = crate::storage::page::compute_block_definition_digest(&schema_json, &template);
        let block_id = schema.id.clone();
        preview_blocks.insert(
            block_id.clone(),
            crate::storage::page::RegisteredBlockDef {
                block_id,
                owner: opendash_core::registry::ResourceOwner::Theme(manifest.theme_id.clone()),
                status: opendash_core::registry::ProviderStatus::Active,
                declaration_state: opendash_core::registry::DeclarationState::Declared,
                schema: opendash_core::block_schema::RegisteredBlockSchema { schema },
                template,
                revision_digest: digest,
            },
        );
    }
    Ok(preview_blocks)
}

/// Overlays an in-memory non-active preview theme's custom blocks onto `BuilderRenderContext`
/// without mutating SQLite declarations.
pub(crate) fn overlay_preview_theme_blocks_on_state(
    state: &mut crate::storage::builder::BuilderRenderContext,
    active: Option<&ActiveTheme>,
) {
    let Some(theme) = active.filter(|a| a.is_preview_theme) else {
        return;
    };
    state.declared_blocks.retain(|_, def| {
        !matches!(
            &def.owner,
            opendash_core::registry::ResourceOwner::Theme(tid) if tid == &theme.manifest.theme_id
        )
    });
    for def in state.declared_blocks.values_mut() {
        if matches!(
            &def.owner,
            opendash_core::registry::ResourceOwner::Theme(tid) if tid != &theme.manifest.theme_id
        ) {
            def.status = opendash_core::registry::ProviderStatus::ProviderInactive;
        }
    }
    for (block_id, def) in &theme.preview_blocks {
        state.declared_blocks.insert(block_id.clone(), def.clone());
    }
    if let Ok(preview_policy) = super::active_theme_url_policy(Some(theme)) {
        state.theme_url_policy = preview_policy;
    } else {
        state.theme_url_policy = state.theme_url_policy.clone().with_block_loader_templates(
            crate::theme::filter_block_loader_templates(&theme.loader_templates),
        );
    }
}

/// Overlays an in-memory non-active preview theme's custom blocks onto a transient
/// `RegistryCatalog<RegisteredBlockSchema>` used during surface inspection.
pub(crate) fn overlay_preview_theme_catalog(
    catalog: &mut opendash_core::registry::RegistryCatalog<
        opendash_core::block_schema::RegisteredBlockSchema,
    >,
    active: Option<&ActiveTheme>,
) {
    let Some(theme) = active.filter(|a| a.is_preview_theme) else {
        return;
    };
    let other_theme_owners: Vec<opendash_core::registry::ResourceOwner> = catalog
        .iter()
        .filter_map(|(_, entry)| match &entry.owner {
            opendash_core::registry::ResourceOwner::Theme(tid)
                if tid != &theme.manifest.theme_id =>
            {
                Some(entry.owner.clone())
            }
            _ => None,
        })
        .collect();
    for owner in other_theme_owners {
        catalog.deactivate_owner(&owner);
    }
    let preview_owner =
        opendash_core::registry::ResourceOwner::Theme(theme.manifest.theme_id.clone());
    let active_keys: Vec<&str> = theme.preview_blocks.keys().map(String::as_str).collect();
    catalog.withdraw_owner_except(&preview_owner, &active_keys);
    for (block_id, def) in &theme.preview_blocks {
        catalog.insert_loaded(
            block_id.clone(),
            opendash_core::registry::OwnedDescriptor {
                owner: def.owner.clone(),
                status: opendash_core::registry::ProviderStatus::Active,
                declaration_state: opendash_core::registry::DeclarationState::Declared,
                descriptor: def.schema.clone(),
            },
        );
    }
}
