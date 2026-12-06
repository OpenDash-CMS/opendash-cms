//! In-memory built-in rendering fallback; never writes selection, declarations or content.
use super::*;

pub(super) fn fallback_theme() -> ApiResult<ActiveTheme> {
    let files = crate::builtin_themes::builtin_starter_theme_files();
    let pkg = crate::theme::validate_theme_files(files.clone())
        .map_err(|_| ApiError::service_unavailable("Built-in fallback unavailable"))?;
    let (digest, _) = compute_canonical_file_map_digest(&files);
    let read = |name: &str| -> ApiResult<String> {
        String::from_utf8(
            files
                .get(name)
                .ok_or_else(|| ApiError::service_unavailable("Fallback template unavailable"))?
                .clone(),
        )
        .map_err(|_| ApiError::service_unavailable("Fallback template unavailable"))
    };
    let mut templates = BTreeMap::new();
    for t in &pkg.manifest.templates {
        templates.insert(
            t.canonical_key().map_err(ApiError::internal)?,
            read(&t.file)?,
        );
    }
    let parts = pkg
        .manifest
        .parts
        .iter()
        .map(|(key, file)| Ok((key.clone(), read(file)?)))
        .collect::<ApiResult<BTreeMap<_, _>>>()?;
    let page_layouts = pkg
        .manifest
        .page_layouts
        .iter()
        .map(|l| Ok((l.key.clone(), read(&l.file)?)))
        .collect::<ApiResult<BTreeMap<_, _>>>()?;
    let assets = pkg.manifest.assets.clone();
    Ok(ActiveTheme {
        revision_id: "fallback:opendash-starter".into(),
        revision_digest: format!("fallback-{digest}"),
        registered_folder_slug: None,
        manifest: pkg.manifest,
        templates,
        parts,
        page_layouts,
        l10n_catalogs: BTreeMap::new(),
        effective_assets: assets,
        custom_icons: BTreeMap::new(),
        loader_templates: pkg.loader_templates,
        preview_blocks: BTreeMap::new(),
        compiled_digest: format!("fallback-{digest}"),
        is_preview_theme: false,
    })
}
