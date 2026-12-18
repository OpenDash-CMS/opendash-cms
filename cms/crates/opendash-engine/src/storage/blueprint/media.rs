use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

use opendash_core::{
    blueprint::{BlueprintFieldError, SiteBlueprintV1},
    hooks::sanitize_plain_text,
};
use sqlx::SqlitePool;

use super::{BlueprintApplyError, BlueprintApplyOptions, preflight::MediaMetadataPatch};

const MAX_BLUEPRINT_DECODED_BYTES: usize = 16 * 1024 * 1024;
const MAX_BLUEPRINT_FILE_DECODED_BYTES: usize = 48 * 1024 * 1024;

#[derive(Debug, Default)]
pub(super) struct IngestedBlueprintMedia {
    pub media_map: BTreeMap<String, String>,
    pub created_ids: Vec<String>,
    pub planned_images: Vec<String>,
    pub metadata_patches: Vec<MediaMetadataPatch>,
}

pub(super) struct PreparedNewMedia {
    pub key: String,
    pub source_file: Option<String>,
    pub title: Option<String>,
    pub alt: Option<String>,
    pub decoded: crate::media::DecodedMedia,
}

pub(super) fn preferred_blueprint_media_filename(
    file: Option<&str>,
    title: Option<&str>,
    key: &str,
    extension: &str,
) -> String {
    let key_stem =
        opendash_core::package_storage::readable_stem(&format!("{key}.{extension}"), "image");
    let file_candidate = file.and_then(|rel| {
        let leaf = rel.rsplit(['/', '\\']).next().unwrap_or("");
        let raw_stem = leaf.rsplit_once('.').map_or(leaf, |(s, _)| s).trim();
        raw_stem
            .chars()
            .any(char::is_alphanumeric)
            .then(|| format!("{raw_stem}.{extension}"))
    });
    let candidate = file_candidate
        .or_else(|| {
            title
                .map(str::trim)
                .filter(|t| t.chars().any(char::is_alphanumeric))
                .map(|t| format!("{t}.{extension}"))
        })
        .unwrap_or_else(|| format!("{key}.{extension}"));
    let mut stem = opendash_core::package_storage::readable_stem(&candidate, &key_stem);
    if !stem.chars().any(|c| c.is_ascii_alphanumeric()) {
        stem = key_stem;
    }
    format!("{stem}.{extension}")
}

pub(super) struct PreparedBlueprintMedia {
    pub base: IngestedBlueprintMedia,
    pub uploads_root: PathBuf,
    pub new_items: Vec<PreparedNewMedia>,
}

fn val_err(path: impl Into<String>, message: impl Into<String>) -> BlueprintApplyError {
    BlueprintApplyError::Validation(vec![BlueprintFieldError {
        path: path.into(),
        message: message.into(),
    }])
}

pub(super) fn mime_for_image_ext(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

pub(super) fn resolve_safe_asset_file(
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

fn resolve_uploads_root(themes_root: &Path, opts: &BlueprintApplyOptions) -> PathBuf {
    opts.uploads_root.clone().unwrap_or_else(|| {
        themes_root
            .parent()
            .map(|p| p.join("uploads"))
            .unwrap_or_else(|| PathBuf::from("uploads"))
    })
}

pub(super) async fn prepare_and_decode_media(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    opts: &BlueprintApplyOptions,
) -> Result<PreparedBlueprintMedia, BlueprintApplyError> {
    if opts.assets_root.is_none()
        && let Some((idx, _)) = blueprint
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

    let uploads_root = resolve_uploads_root(themes_root, opts);
    if blueprint.media.is_empty() {
        return Ok(PreparedBlueprintMedia {
            base: IngestedBlueprintMedia::default(),
            uploads_root,
            new_items: Vec::new(),
        });
    }

    let canon_root = if let Some(root_dir) = opts.assets_root.as_deref() {
        let canon = std::fs::canonicalize(root_dir)
            .map_err(|_| val_err("media", "Assets directory could not be opened."))?;
        let meta_root = std::fs::symlink_metadata(&canon)
            .map_err(|_| val_err("media", "Assets directory is inaccessible."))?;
        if !meta_root.file_type().is_dir() {
            return Err(val_err("media", "Assets root must be a directory."));
        }
        Some(canon)
    } else {
        None
    };

    let mut base = IngestedBlueprintMedia::default();
    let mut new_items = Vec::new();
    decode_media_items(
        db,
        None,
        canon_root.as_deref(),
        blueprint,
        &mut base,
        Some(&mut new_items),
    )
    .await?;

    Ok(PreparedBlueprintMedia {
        base,
        uploads_root,
        new_items,
    })
}

pub(super) async fn commit_prepared_media(
    db: &SqlitePool,
    prepared: PreparedBlueprintMedia,
) -> Result<IngestedBlueprintMedia, BlueprintApplyError> {
    let mut out = prepared.base;
    if prepared.new_items.is_empty() {
        return Ok(out);
    }

    let store = crate::media::MediaStore::new(prepared.uploads_root.clone());
    if let Err(err) = commit_prepared_items(db, &store, prepared.new_items, &mut out).await {
        if !out.created_ids.is_empty() {
            cleanup_unreferenced_media(db, prepared.uploads_root, &out.created_ids).await;
        }
        return Err(err);
    }

    Ok(out)
}

async fn commit_prepared_items(
    db: &SqlitePool,
    store: &crate::media::MediaStore,
    new_items: Vec<PreparedNewMedia>,
    out: &mut IngestedBlueprintMedia,
) -> Result<(), BlueprintApplyError> {
    for item in new_items {
        let decoded = item.decoded;
        let existing_id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM media_assets WHERE (id = ? OR content_sha256 = ?) AND lifecycle_state = 'active' LIMIT 1",
        )
        .bind(&decoded.id)
        .bind(&decoded.id)
        .fetch_optional(db)
        .await?;
        if let Some(id) = existing_id {
            out.media_map.insert(item.key, id);
            continue;
        }

        let fname = preferred_blueprint_media_filename(
            item.source_file.as_deref(),
            item.title.as_deref(),
            &item.key,
            decoded.extension,
        );
        let mut template = decoded.metadata(fname);
        if let Some(title) = item.title.as_deref() {
            template.title = sanitize_plain_text(title, 200);
        }
        if let Some(alt) = item.alt.as_deref() {
            template.alt_text = sanitize_plain_text(alt, 500);
        }

        let stage_dir = store
            .create_upload_staging_dir()
            .await
            .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        if let Err(err) = store.stage_image_bundle(&stage_dir, &decoded).await {
            let _ = tokio::fs::remove_dir_all(&stage_dir).await;
            return Err(BlueprintApplyError::Internal(err.1.to_string()));
        }

        let saved = crate::storage::media::allocate_with_ownership(
            db,
            store,
            &template,
            &stage_dir,
            Some(&decoded),
            &decoded.variants,
        )
        .await;
        let (asset, created) = match saved {
            Ok(a) => a,
            Err(err) => {
                let _ = tokio::fs::remove_dir_all(&stage_dir).await;
                return Err(BlueprintApplyError::Internal(err.1.to_string()));
            }
        };

        if created {
            out.created_ids.push(asset.id.clone());
        }
        out.media_map.insert(item.key, asset.id);
    }
    Ok(())
}

pub(super) async fn preflight_and_ingest_media(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    opts: &BlueprintApplyOptions,
    dry_run: bool,
) -> Result<IngestedBlueprintMedia, BlueprintApplyError> {
    let prepared = prepare_and_decode_media(db, themes_root, blueprint, opts).await?;
    if dry_run {
        return Ok(prepared.base);
    }
    commit_prepared_media(db, prepared).await
}

pub(super) async fn inspect_media(
    db: &SqlitePool,
    conn: &mut sqlx::SqliteConnection,
    _root: &Path,
    bp: &SiteBlueprintV1,
) -> Result<IngestedBlueprintMedia, BlueprintApplyError> {
    let mut media = IngestedBlueprintMedia::default();
    decode_media_items(db, Some(conn), None, bp, &mut media, None).await?;
    Ok(media)
}

async fn decode_media_items(
    db: &SqlitePool,
    mut snapshot: Option<&mut sqlx::SqliteConnection>,
    canon_root: Option<&Path>,
    blueprint: &SiteBlueprintV1,
    out: &mut IngestedBlueprintMedia,
    mut new_items: Option<&mut Vec<PreparedNewMedia>>,
) -> Result<(), BlueprintApplyError> {
    let mut cumulative_decoded_bytes = 0usize;
    let mut cumulative_file_bytes = 0usize;
    for (idx, item) in blueprint.media.iter().enumerate() {
        if let Some(mid) = item.media_id.as_deref() {
            let trimmed_id = mid.trim();
            let existing = match snapshot.as_deref_mut() {
                Some(conn) => crate::storage::media::find_in_conn(conn, trimmed_id).await,
                None => crate::storage::media::find(db, trimmed_id).await,
            }
            .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?
            .ok_or_else(|| {
                val_err(
                    format!("media[{idx}].media_id"),
                    format!("Referenced media_id '{trimmed_id}' was not found or is not active."),
                )
            })?;
            if item.title.is_some() || item.alt.is_some() {
                out.metadata_patches.push(MediaMetadataPatch {
                    idx,
                    media_id: existing.id.clone(),
                    expected_version: existing.metadata_version,
                    title: item.title.clone(),
                    alt: item.alt.clone(),
                });
            }
            out.media_map.insert(item.key.clone(), existing.id);
            continue;
        }

        let decoded = if let Some(rel) = item.file.as_deref() {
            let Some(root_dir) = canon_root else {
                return Err(val_err(
                    format!("media[{idx}].file"),
                    "media[].file is only permitted via offline CLI seed / --assets-dir.",
                ));
            };
            let canon_file = resolve_safe_asset_file(root_dir, idx, rel)?;
            let Some(mime) = mime_for_image_ext(&canon_file) else {
                return Err(val_err(
                    format!("media[{idx}].file"),
                    "Unsupported image extension (allowed: png, jpg, jpeg, webp).",
                ));
            };
            let raw_bytes = tokio::fs::read(&canon_file)
                .await
                .map_err(|_| val_err(format!("media[{idx}].file"), "Failed reading media file."))?;
            cumulative_file_bytes = cumulative_file_bytes
                .checked_add(raw_bytes.len())
                .filter(|total| *total <= MAX_BLUEPRINT_FILE_DECODED_BYTES)
                .ok_or_else(|| {
                    val_err(
                        format!("media[{idx}].file"),
                        "Total decoded blueprint media files exceed 48 MiB per request.",
                    )
                })?;
            let _slot = crate::media::acquire_decode_slot()
                .await
                .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
            tokio::task::spawn_blocking(move || crate::media::decode_image(raw_bytes, mime))
                .await
                .map_err(|_| BlueprintApplyError::Internal("Image decode worker failed.".into()))?
                .map_err(|e| {
                    val_err(
                        format!("media[{idx}].file"),
                        format!("Invalid image payload: {}", e.1),
                    )
                })?
        } else if let Some(b64) = item.data_base64.as_deref() {
            let raw_bytes = crate::media::decode_base64_bounded(b64, crate::media::MAX_MEDIA_BYTES)
                .map_err(|msg| val_err(format!("media[{idx}].data_base64"), msg))?;
            cumulative_decoded_bytes = cumulative_decoded_bytes
                .checked_add(raw_bytes.len())
                .filter(|total| *total <= MAX_BLUEPRINT_DECODED_BYTES)
                .ok_or_else(|| {
                    val_err(
                        format!("media[{idx}].data_base64"),
                        "Total decoded blueprint media exceeds 16 MiB per request.",
                    )
                })?;
            let mime = crate::media::normalize_media_content_type(
                &raw_bytes,
                item.content_type.as_deref().unwrap_or(""),
            );
            if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
                return Err(val_err(
                    format!("media[{idx}].content_type"),
                    "Unsupported image payload (allowed: image/png, image/jpeg, image/webp).",
                ));
            }
            let _slot = crate::media::acquire_decode_slot()
                .await
                .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
            tokio::task::spawn_blocking(move || crate::media::decode_image(raw_bytes, &mime))
                .await
                .map_err(|_| BlueprintApplyError::Internal("Image decode worker failed.".into()))?
                .map_err(|e| {
                    val_err(
                        format!("media[{idx}].data_base64"),
                        format!("Invalid image payload: {}", e.1),
                    )
                })?
        } else {
            return Err(val_err(
                format!("media[{idx}]"),
                "media entry must declare file, media_id, or data_base64.",
            ));
        };

        out.planned_images.push(decoded.id.clone());
        out.media_map.insert(item.key.clone(), decoded.id.clone());
        if let Some(items) = new_items.as_deref_mut() {
            items.push(PreparedNewMedia {
                key: item.key.clone(),
                source_file: item.file.clone(),
                title: item.title.clone(),
                alt: item.alt.clone(),
                decoded,
            });
        }
    }

    Ok(())
}

pub(super) async fn cleanup_unreferenced_media(
    db: &SqlitePool,
    uploads_root: PathBuf,
    created_ids: &[String],
) {
    let store = crate::media::MediaStore::new(uploads_root);
    for id in created_ids {
        let Ok(mut tx) = db.begin_with("BEGIN IMMEDIATE").await else {
            continue;
        };
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT generation, version FROM media_assets WHERE id = ? AND lifecycle_state = 'active'",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .ok()
        .flatten();
        let Some((generation, version)) = row else {
            let _ = tx.rollback().await;
            continue;
        };
        let job = match crate::storage::media_lifecycle::tombstone_media_in_tx(
            &mut tx, id, generation, version,
        )
        .await
        {
            Ok(job) => job,
            Err(_) => {
                let _ = tx.rollback().await;
                continue;
            }
        };
        if tx.commit().await.is_err() {
            continue;
        }
        if let Ok(final_job) =
            crate::media_lifecycle::execute_delete_job_inner(db, &store, job).await
            && final_job.phase == crate::media_lifecycle::MediaDeletePhase::Finalized
        {
            let _ = tokio::fs::remove_dir_all(store.quarantine_job_dir(&final_job.job_id)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::preferred_blueprint_media_filename;

    #[test]
    fn preferred_filename_prefers_file_then_title_then_key() {
        assert_eq!(
            preferred_blueprint_media_filename(
                Some("assets/demo/ceramic-vase.JPG"),
                Some("Ignored Title"),
                "m1",
                "jpg",
            ),
            "ceramic-vase.jpg"
        );
        assert_eq!(
            preferred_blueprint_media_filename(None, Some("Bình Gốm Thủ Công"), "m2", "png"),
            "binh-gom-thu-cong.png"
        );
        assert_eq!(
            preferred_blueprint_media_filename(None, Some("Vase 2.0"), "m3", "webp"),
            "vase-2-0.webp"
        );
        assert_eq!(
            preferred_blueprint_media_filename(None, Some("!!!"), "hero_banner", "jpg"),
            "hero-banner.jpg"
        );
        assert_eq!(
            preferred_blueprint_media_filename(None, None, "p01", "jpg"),
            "p01.jpg"
        );
    }
}
