use super::*;

pub async fn load_active_theme_functions_snapshot(
    db: &SqlitePool,
) -> ApiResult<Option<ActiveThemeFunctionsSnapshot>> {
    let row: Option<(String, String, String, i64, String, String, String)> = sqlx::query_as(
        "SELECT r.theme_id, r.revision_id, r.revision_digest, a.version,
                r.source_format, r.manifest_json, r.file_digests_json
           FROM runtime_theme_selection a
           JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1",
    )
    .fetch_optional(db)
    .await?;
    let Some((
        theme_id,
        revision_id,
        revision_digest,
        selection_version,
        source_format,
        manifest_json,
        file_digests_json,
    )) = row
    else {
        return Ok(None);
    };
    if ThemeSourceFormat::from_db(&source_format)? != ThemeSourceFormat::V1 {
        return Ok(None);
    }
    let file_digests: BTreeMap<String, String> = serde_json::from_str(&file_digests_json)?;
    Ok(Some(ActiveThemeFunctionsSnapshot {
        theme_id,
        revision_id,
        revision_digest,
        selection_version,
        manifest_json,
        file_digests,
    }))
}

pub async fn load_active_theme(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<Option<ActiveTheme>> {
    let mut conn = db.acquire().await?;
    load_active_theme_in_conn(&mut conn, themes_root).await
}

pub(in crate::storage) async fn load_active_theme_in_conn(
    conn: &mut sqlx::SqliteConnection,
    themes_root: &Path,
) -> ApiResult<Option<ActiveTheme>> {
    let files_guard = Some(crate::package_fs::gate().try_read().map_err(|_| {
        ApiError::service_unavailable("Package update in progress; retry this read")
    })?);
    let mut theme = load_active_theme_guarded(conn, themes_root, files_guard).await?;
    if let Some(active) = theme.as_mut().filter(|t| t.is_render_source()) {
        active.attach_icons(conn).await?;
    }
    Ok(theme)
}
pub(in crate::storage) async fn load_active_theme_guarded(
    conn: &mut sqlx::SqliteConnection,
    themes_root: &Path,
    mut files_guard: Option<tokio::sync::RwLockReadGuard<'static, ()>>,
) -> ApiResult<Option<ActiveTheme>> {
    let Some(CapturedTheme {
        manifest,
        revision,
        rev_dir,
        dev_overlay,
        live_bundle,
    }) = capture_active_theme_in_conn(conn, themes_root, &mut files_guard).await?
    else {
        let format: i64 = sqlx::query_scalar("SELECT format FROM site_storage_layout WHERE id=1")
            .fetch_one(&mut *conn)
            .await?;
        let selected: Option<String> =
            sqlx::query_scalar("SELECT theme_id FROM theme_active_selection WHERE id=1")
                .fetch_optional(&mut *conn)
                .await?
                .flatten();
        if format == 2 && selected.is_some() {
            eprintln!(
                "Active theme unavailable; rendering built-in fallback without changing selection"
            );
            return super::super::fallback::fallback_theme().map(Some);
        }
        return Ok(None);
    };
    if let Some(snap) = dev_overlay {
        let dev_slug = rev_dir
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| valid_folder_slug(s))
            .or_else(|| {
                valid_folder_slug(&snap.manifest.theme_id)
                    .then_some(snap.manifest.theme_id.as_str())
            })
            .map(ToOwned::to_owned);
        return Ok(Some(ActiveTheme {
            revision_id: revision.revision_id,
            compiled_digest: snap.revision_digest.clone(),
            revision_digest: snap.revision_digest,
            registered_folder_slug: dev_slug,
            manifest: snap.manifest,
            templates: snap.templates,
            parts: snap.parts,
            page_layouts: snap.page_layouts,
            loader_templates: snap.loader_templates,
            l10n_catalogs: snap.l10n_catalogs,
            effective_assets: snap.effective_assets,
            icon_catalog: None,
            custom_icons: snap.custom_icons,
            preview_blocks: BTreeMap::new(),
            is_preview_theme: false,
        }));
    }
    if let Some(bundle) = live_bundle {
        return Ok(Some(active_theme_from_bundle(revision, &bundle)));
    }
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
    for rel_path in revision.file_digests.keys() {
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
                && let Ok(text) =
                    std::str::from_utf8(&std::fs::read(rev_dir.join(rel_path)).unwrap_or_default())
                && let Ok(cat) = opendash_core::l10n::parse_po(text)
            {
                l10n_catalogs.insert(canon, std::sync::Arc::new(cat));
            }
        }
    }
    let effective_assets: Vec<String> = if manifest.assets.is_empty() {
        revision
            .file_digests
            .keys()
            .filter(|k| k.starts_with("assets/") && opendash_core::theme::valid_theme_asset_path(k))
            .cloned()
            .collect()
    } else {
        manifest.assets.clone()
    };
    let mut custom_icons = BTreeMap::new();
    for rel_path in revision.file_digests.keys() {
        if let Some(icon_file) = rel_path.strip_prefix("icons/")
            && let Some(icon_name) = icon_file.strip_suffix(".svg")
            && let Ok(raw_svg) = std::fs::read_to_string(rev_dir.join(rel_path))
            && let Ok(sanitized) =
                opendash_core::icons::sanitize_custom_svg_icon(icon_name, &raw_svg)
        {
            custom_icons.insert(sanitized.name.clone(), sanitized);
        }
    }
    if revision.file_digests.contains_key("icons.json")
        && let Ok(raw) = std::fs::read(rev_dir.join("icons.json"))
        && let Err(msg) = opendash_core::icons::metadata::apply(&mut custom_icons, &raw)
    {
        eprintln!("{msg}");
    }
    let mut loader_templates = BTreeMap::new();
    for rel_path in revision.file_digests.keys() {
        if crate::theme::is_loader_template_path(rel_path)
            && let Ok(source) = std::fs::read_to_string(rev_dir.join(rel_path))
        {
            loader_templates.insert(rel_path.clone(), source);
        }
    }
    let runtime_digest = revision.revision_digest.clone();
    Ok(Some(ActiveTheme {
        registered_folder_slug: revision.registered_folder_slug(),
        revision_id: revision.revision_id,
        compiled_digest: runtime_digest.clone(),
        revision_digest: runtime_digest,
        manifest,
        templates,
        parts,
        page_layouts,
        loader_templates,
        l10n_catalogs,
        effective_assets,
        icon_catalog: None,
        custom_icons,
        preview_blocks: BTreeMap::new(),
        is_preview_theme: false,
    }))
}

pub(in crate::storage::theme) fn active_theme_from_bundle(
    revision: ThemeRevisionRecord,
    bundle: &super::super::live_cache::LiveThemeBundle,
) -> ActiveTheme {
    let runtime_digest = if revision.revision_id.starts_with("current:") {
        bundle.compiled_digest.clone()
    } else {
        format!("folder-{}-{}", bundle.slug, &bundle.content_digest[..12])
    };
    ActiveTheme {
        registered_folder_slug: revision.registered_folder_slug(),
        revision_id: revision.revision_id,
        revision_digest: runtime_digest,
        compiled_digest: bundle.compiled_digest.clone(),
        manifest: bundle.manifest.clone(),
        templates: bundle.templates.clone(),
        parts: bundle.parts.clone(),
        page_layouts: bundle.page_layouts.clone(),
        loader_templates: bundle.loader_templates.clone(),
        l10n_catalogs: bundle.l10n_catalogs.clone(),
        effective_assets: bundle.effective_assets.clone(),
        icon_catalog: None,
        custom_icons: bundle.custom_icons.clone(),
        preview_blocks: BTreeMap::new(),
        is_preview_theme: false,
    }
}
