use std::path::Path;

use crate::{
    error::ApiError,
    storage::overrides::build_active_theme_from_dir,
    theme::{ThemeValidationError, validate_theme_files_detailed},
};

use super::{
    ActiveTheme, compute_canonical_file_map_digest, read_folder_theme_files, valid_folder_slug,
};

pub enum PreviewLoadError {
    Api(ApiError),
    Validation(ThemeValidationError),
}

impl From<ApiError> for PreviewLoadError {
    fn from(e: ApiError) -> Self {
        Self::Api(e)
    }
}

pub async fn load_preview_active_theme_with_diagnostics(
    themes_root: &Path,
    slug: &str,
) -> Result<ActiveTheme, PreviewLoadError> {
    opendash_core::id::validate_package_id(slug).map_err(ApiError::bad_request)?;
    if !valid_folder_slug(slug) {
        return Err(ApiError::bad_request("Slug theme không hợp lệ.").into());
    }
    let dir = themes_root.join(slug);
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        if !dir.is_dir() {
            return Err(ApiError::not_found("Không tìm thấy thư mục theme.").into());
        }
        read_folder_theme_files(themes_root, slug)?
    };
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let pkg = validate_theme_files_detailed(files).map_err(PreviewLoadError::Validation)?;
    let _guard = crate::package_fs::gate().read().await;
    let active = build_active_theme_from_dir(
        format!("folder:{slug}"),
        format!("folder-{slug}-{}", &content_digest[..12]),
        pkg.manifest,
        &dir,
        &file_digests,
        pkg.loader_templates,
        None,
    )?
    .ok_or_else(|| ApiError::not_found("Không tải được theme preview."))?;
    Ok(active)
}
