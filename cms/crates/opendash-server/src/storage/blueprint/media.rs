use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

use opendash_core::blueprint::{BlueprintFieldError, SiteBlueprintV1};
use sqlx::SqlitePool;

use super::{BlueprintApplyError, BlueprintApplyOptions};

#[derive(Debug, Default)]
pub(super) struct IngestedBlueprintMedia {
    pub media_map: BTreeMap<String, String>,
    pub created_ids: Vec<String>,
}

fn val_err(path: impl Into<String>, message: impl Into<String>) -> BlueprintApplyError {
    BlueprintApplyError::Validation(vec![BlueprintFieldError {
        path: path.into(),
        message: message.into(),
    }])
}

fn mime_for_image_ext(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

fn resolve_safe_asset_file(
    canon_root: &Path,
    idx: usize,
    rel: &str,
) -> Result<PathBuf, BlueprintApplyError> {
    let path_field = format!("media[{idx}].file");
    if rel.is_empty()
        || rel.contains('\0')
        || rel.starts_with('/')
        || rel.starts_with('\\')
        || rel.contains('\\')
        || rel.contains(':')
    {
        return Err(val_err(&path_field, "Invalid relative asset path."));
    }

    let mut cur = canon_root.to_path_buf();
    let mut seg_count = 0usize;
    for raw_seg in rel.split('/') {
        if raw_seg.is_empty() || raw_seg == "." || raw_seg == ".." {
            return Err(val_err(&path_field, "Asset path traversal is forbidden."));
        }
        cur.push(raw_seg);
        if crate::secrets::ensure_no_reparse_or_symlink(&cur).is_err() {
            return Err(val_err(
                &path_field,
                "Asset path symlink/reparse is forbidden.",
            ));
        }
        seg_count += 1;
    }
    if seg_count == 0 {
        return Err(val_err(&path_field, "Asset path must name a file."));
    }
    for comp in Path::new(rel).components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(val_err(
                &path_field,
                "Asset path contains disallowed components.",
            ));
        }
    }

    let meta = std::fs::symlink_metadata(&cur)
        .map_err(|_| val_err(&path_field, "Blueprint media file does not exist."))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(val_err(
            &path_field,
            "Blueprint media target must be a regular file.",
        ));
    }
    let canon_file = std::fs::canonicalize(&cur)
        .map_err(|_| val_err(&path_field, "Blueprint media file cannot be resolved."))?;
    if !canon_file.starts_with(canon_root) {
        return Err(val_err(&path_field, "Asset path escapes assets directory."));
    }
    let byte_len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    if byte_len == 0 || byte_len > crate::media::MAX_MEDIA_BYTES {
        return Err(val_err(
            &path_field,
            "Blueprint media file is empty or exceeds MAX_MEDIA_BYTES.",
        ));
    }
    Ok(canon_file)
}

pub(super) async fn preflight_and_ingest_media(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    opts: &BlueprintApplyOptions,
    dry_run: bool,
) -> Result<IngestedBlueprintMedia, BlueprintApplyError> {
    if opts.assets_root.is_none() {
        if let Some((idx, _)) = blueprint
            .media
            .iter()
            .enumerate()
            .find(|(_, m)| m.file.is_some())
        {
            return Err(val_err(
                format!("media[{idx}].file"),
                "media[].file is only permitted via offline CLI seed / --assets-dir.",
            ));
        }
        if let Some((idx, _)) = blueprint.media.iter().enumerate().next() {
            return Err(val_err(
                format!("media[{idx}].file"),
                "media[] ingestion requires --assets-dir in offline mode.",
            ));
        }
        return Ok(IngestedBlueprintMedia::default());
    }

    if blueprint.media.is_empty() {
        return Ok(IngestedBlueprintMedia::default());
    }

    let root_dir = opts.assets_root.as_deref().unwrap();
    let canon_root = std::fs::canonicalize(root_dir)
        .map_err(|_| val_err("media", "Assets directory could not be opened."))?;
    let meta_root = std::fs::symlink_metadata(&canon_root)
        .map_err(|_| val_err("media", "Assets directory is inaccessible."))?;
    if !meta_root.file_type().is_dir() {
        return Err(val_err("media", "Assets root must be a directory."));
    }

    let uploads_root = opts.uploads_root.clone().unwrap_or_else(|| {
        themes_root
            .parent()
            .map(|p| p.join("uploads"))
            .unwrap_or_else(|| PathBuf::from("uploads"))
    });
    let store = crate::media::MediaStore::new(uploads_root);

    let mut out = IngestedBlueprintMedia::default();
    for (idx, item) in blueprint.media.iter().enumerate() {
        let Some(rel) = item.file.as_deref() else {
            return Err(val_err(
                format!("media[{idx}].file"),
                "media[].file is required.",
            ));
        };
        let canon_file = resolve_safe_asset_file(&canon_root, idx, rel)?;
        let Some(mime) = mime_for_image_ext(&canon_file) else {
            return Err(val_err(
                format!("media[{idx}].file"),
                "Unsupported image extension (allowed: png, jpg, jpeg, webp, gif).",
            ));
        };
        let raw_bytes = std::fs::read(&canon_file)
            .map_err(|_| val_err(format!("media[{idx}].file"), "Failed reading media file."))?;
        let decoded = crate::media::decode_image(raw_bytes, mime).map_err(|e| {
            val_err(
                format!("media[{idx}].file"),
                format!("Invalid image payload: {}", e.1),
            )
        })?;

        if dry_run {
            out.media_map.insert(item.key.clone(), decoded.id);
            continue;
        }

        let already_active = crate::storage::media::find(db, &decoded.id)
            .await
            .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?
            .is_some();

        let fname = format!("{}.{}", item.key, decoded.extension);
        let mut template = decoded.metadata(fname);
        if let Some(title) = item.title.as_deref() {
            template.title = title.trim().to_owned();
        }
        if let Some(alt) = item.alt.as_deref() {
            template.alt_text = alt.trim().to_owned();
        }

        let stage_dir = store
            .create_upload_staging_dir()
            .await
            .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        if let Err(err) = store.stage_image_bundle(&stage_dir, &decoded).await {
            let _ = tokio::fs::remove_dir_all(&stage_dir).await;
            return Err(BlueprintApplyError::Internal(err.1.to_string()));
        }

        let saved = crate::storage::media::allocate_or_save_with_variants(
            db,
            &store,
            &template,
            &stage_dir,
            Some(&decoded),
            &decoded.variants,
        )
        .await;
        let mut asset = match saved {
            Ok(a) => a,
            Err(err) => {
                let _ = tokio::fs::remove_dir_all(&stage_dir).await;
                return Err(BlueprintApplyError::Internal(err.1.to_string()));
            }
        };

        if item.title.is_some() || item.alt.is_some() {
            asset = crate::storage::media::update_metadata(
                db,
                &asset.id,
                asset.metadata_version,
                item.title.as_deref().map(str::trim),
                item.alt.as_deref().map(str::trim),
            )
            .await
            .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        }

        if !already_active {
            out.created_ids.push(asset.id.clone());
        }
        out.media_map.insert(item.key.clone(), asset.id);
    }

    Ok(out)
}

pub(super) async fn cleanup_unreferenced_media(db: &SqlitePool, created_ids: &[String]) {
    for id in created_ids {
        let _ = sqlx::query("DELETE FROM media_assets WHERE id = ? AND lifecycle_state = 'active'")
            .bind(id)
            .execute(db)
            .await;
    }
}
