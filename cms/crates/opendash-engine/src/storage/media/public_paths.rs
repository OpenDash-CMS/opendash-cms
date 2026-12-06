use opendash_core::{
    media::{parse_variant_spec_ext, valid_readable_media_path},
    package_storage::MediaLocation,
};
use sqlx::SqlitePool;

use super::{MediaAsset, MediaVariantFormat, MediaVariantSpec, find_variant};
use crate::error::ApiResult;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicMediaTarget {
    Original,
    Thumbnail,
    Variant(MediaVariantSpec, MediaVariantFormat),
}

pub struct PublicMediaMatch {
    pub asset: MediaAsset,
    pub target: PublicMediaTarget,
}

/// The original must agree with the path the existing media store opens.
pub fn current_media_location(
    original: &str,
    thumbnail: Option<String>,
    extension: &str,
) -> Option<MediaLocation> {
    let location = MediaLocation::new(original.to_owned(), thumbnail).ok()?;
    (valid_readable_media_path(original)
        && location
            .with_extension(extension)
            .ok()?
            .original_relative_path
            == original)
        .then_some(location)
}

pub fn readable_media_url(relative_path: &str) -> Option<String> {
    valid_readable_media_path(relative_path).then(|| format!("/uploads/{relative_path}"))
}

/// Match the exact original and, for a recognized derivative suffix, at most four
/// original filenames. Each probe uses the unique original-path index.
pub async fn find_public_media_path(
    db: &SqlitePool,
    path: &str,
) -> ApiResult<Option<PublicMediaMatch>> {
    if !valid_readable_media_path(path) {
        return Ok(None);
    }
    let derivative = path.rsplit_once('-').and_then(|(base, suffix)| {
        parse_variant_spec_ext(suffix).map(|(spec, format)| (base, spec, format))
    });
    let owner_path = |extension| derivative.map(|(base, _, _)| format!("{base}.{extension}"));
    let mut snapshot = db.begin().await?;
    let candidates = sqlx::query_as::<_, MediaAsset>(
        "SELECT id, COALESCE(content_sha256, id) AS content_sha256, kind,
                original_relative_path, thumbnail_relative_path, filename, title, alt_text,
                metadata_version, mime_type, extension, byte_size, width, height,
                thumb_width, thumb_height, duration_ms, video_codec, audio_codec,
                lifecycle_state, generation, version, variants_ready_version, created_at,
                COALESCE(updated_at, created_at) AS updated_at
           FROM media_assets
          WHERE original_relative_path IN (?, ?, ?, ?, ?)
            AND lifecycle_state = 'active'",
    )
    .bind(path)
    .bind(owner_path("jpg"))
    .bind(owner_path("png"))
    .bind(owner_path("webp"))
    .bind(owner_path("mp4"))
    .fetch_all(&mut *snapshot)
    .await?;
    let mut found = None;
    for asset in candidates {
        if !matches!(
            (
                asset.kind.as_str(),
                asset.extension.as_str(),
                asset.mime_type.as_str()
            ),
            ("image", "jpg", "image/jpeg")
                | ("image", "png", "image/png")
                | ("image", "webp", "image/webp")
                | ("video", "mp4", "video/mp4")
        ) {
            continue;
        }
        let Some(location) = asset
            .original_relative_path
            .as_deref()
            .and_then(|original| {
                current_media_location(
                    original,
                    asset.thumbnail_relative_path.clone(),
                    &asset.extension,
                )
            })
        else {
            continue;
        };
        let target = if location.original_relative_path == path {
            Some(PublicMediaTarget::Original)
        } else if asset.kind == "image" {
            let thumbnail = location.thumbnail_relative_path.as_deref() == Some(path);
            let variant = match derivative {
                Some((_, spec, format))
                    if location
                        .variant(spec.as_str(), format.extension())
                        .ok()
                        .as_deref()
                        == Some(path)
                        && find_variant(&mut *snapshot, &asset.id, asset.version, spec, format)
                            .await?
                            .is_some_and(|row| row.relative_path == path) =>
                {
                    Some(PublicMediaTarget::Variant(spec, format))
                }
                _ => None,
            };
            if thumbnail && variant.is_some() {
                return Ok(None);
            }
            variant.or_else(|| thumbnail.then_some(PublicMediaTarget::Thumbnail))
        } else {
            None
        };
        if let Some(target) = target {
            if found.is_some() {
                return Ok(None);
            }
            found = Some(PublicMediaMatch { asset, target });
        }
    }
    snapshot.commit().await?;
    Ok(found)
}
