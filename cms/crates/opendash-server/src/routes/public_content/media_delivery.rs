use super::*;
use crate::media::{LeasedImageTarget, MediaReadLease};

use media::{MediaAsset, PublicMediaTarget};

fn missing(target: PublicMediaTarget) -> ApiError {
    match target {
        PublicMediaTarget::Variant(..) => {
            ApiError::not_found("The public media variant does not exist.")
        }
        _ => ApiError::not_found("Ảnh công khai không tồn tại."),
    }
}

async fn serve_public_media(
    store: &MediaStore,
    lease: MediaReadLease,
    method: &Method,
    headers: &HeaderMap,
    asset: &MediaAsset,
    target: PublicMediaTarget,
    readable: bool,
) -> ApiResult<Response> {
    if target == PublicMediaTarget::Original && asset.kind == "video" {
        let path = store
            .for_asset(asset)?
            .canonical_path(&asset.id, &asset.extension)
            .map_err(|err| if readable { missing(target) } else { err })?;
        return if readable {
            crate::media::stream_readable_video(store, method, headers, asset, &path, lease).await
        } else {
            crate::media::stream_authorized_video(method, headers, asset, &path, lease, false).await
        };
    }
    let image = match target {
        PublicMediaTarget::Original => LeasedImageTarget::Original(asset),
        PublicMediaTarget::Thumbnail => LeasedImageTarget::Thumbnail(asset),
        PublicMediaTarget::Variant(spec, format) => LeasedImageTarget::Variant {
            asset,
            spec,
            format,
        },
    };
    if readable {
        crate::media::serve_readable_image(store, method, headers, image).await
    } else {
        crate::media::serve_leased_image(store, &lease, method, headers, image, true).await
    }
}

async fn media_response(
    method: &Method,
    headers: &HeaderMap,
    db: &SqlitePool,
    store: &MediaStore,
    id: &str,
    target: PublicMediaTarget,
) -> ApiResult<Response> {
    if !media::valid_media_id(id) || !public_content::media_is_referenced(db, id).await? {
        return Err(missing(target));
    }
    let lease = store.acquire_read_lease(id).await?;
    let asset = media::find(db, id).await?.ok_or_else(|| missing(target))?;
    if target != PublicMediaTarget::Original && asset.kind != "image" {
        return Err(missing(target));
    }
    if let PublicMediaTarget::Variant(spec, format) = target {
        media::find_variant(db, id, asset.version, spec, format)
            .await?
            .ok_or_else(|| missing(target))?;
    }
    serve_public_media(store, lease, method, headers, &asset, target, false).await
}

pub async fn media_file(
    method: Method,
    headers: HeaderMap,
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    media_response(
        &method,
        &headers,
        &db,
        &store,
        &id,
        PublicMediaTarget::Original,
    )
    .await
}

pub async fn media_thumb(
    method: Method,
    headers: HeaderMap,
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    media_response(
        &method,
        &headers,
        &db,
        &store,
        &id,
        PublicMediaTarget::Thumbnail,
    )
    .await
}

pub async fn media_variant(
    method: Method,
    headers: HeaderMap,
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    Path((id, spec_ext)): Path<(String, String)>,
) -> ApiResult<Response> {
    let (spec, format) = opendash_core::media::parse_variant_spec_ext(&spec_ext)
        .ok_or_else(|| ApiError::not_found("The public media variant does not exist."))?;
    media_response(
        &method,
        &headers,
        &db,
        &store,
        &id,
        PublicMediaTarget::Variant(spec, format),
    )
    .await
}

pub async fn media_readable(
    method: Method,
    headers: HeaderMap,
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> ApiResult<Response> {
    let not_found = || missing(PublicMediaTarget::Original);
    let path = uri.path().strip_prefix("/uploads/").ok_or_else(not_found)?;
    let initial = media::find_public_media_path(&db, path)
        .await?
        .ok_or_else(not_found)?;
    if !media::valid_media_id(&initial.asset.id) {
        return Err(not_found());
    }
    let lease = store.acquire_read_lease(&initial.asset.id).await?;
    let current = media::find_public_media_path(&db, path)
        .await?
        .filter(|current| {
            current.asset.id == initial.asset.id
                && current.asset.generation == initial.asset.generation
                && current.asset.version == initial.asset.version
                && current.target == initial.target
        })
        .ok_or_else(not_found)?;
    if !public_content::media_is_referenced(&db, &current.asset.id).await? {
        return Err(not_found());
    }
    serve_public_media(
        &store,
        lease,
        &method,
        &headers,
        &current.asset,
        current.target,
        true,
    )
    .await
}
