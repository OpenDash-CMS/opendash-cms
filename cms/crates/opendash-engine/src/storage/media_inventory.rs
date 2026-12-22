//! Only original public library paths can produce metadata. Never dereference URLs.
use super::{media, public_content};
use crate::error::{ApiError, ApiResult};
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct File {
    #[serde(skip)]
    pub id: String,
    pub filename: String,
    pub mime: String,
    pub bytes: i64,
    pub width: i64,
    pub height: i64,
    pub thumb: Option<String>,
}
pub async fn public_info(db: &SqlitePool, paths: Vec<String>) -> ApiResult<BTreeMap<String, File>> {
    if paths.len() > 100 {
        return Err(ApiError::bad_request("Too many files."));
    }
    let mut mapped = BTreeMap::new();
    for path in paths {
        if let Some(name) = path.strip_prefix("/uploads/")
            && opendash_core::media::valid_readable_media_path(name)
        {
            mapped.insert(name.to_owned(), path);
        } else if let Some(id) = path
            .strip_prefix("/media/")
            .and_then(|p| p.strip_suffix("/file"))
            && media::valid_media_id(id)
        {
            mapped.insert(id.to_owned(), path);
        } else {
            return Err(ApiError::bad_request("Invalid media path."));
        }
    }
    let mut tx = db.begin().await?;
    let keys = serde_json::to_string(&mapped.keys().collect::<Vec<_>>())?;
    let rows=sqlx::query_as::<_,(String,Option<String>,String,String,i64,i64,i64,Option<i64>,i64)>(
 "SELECT id,original_relative_path,filename,mime_type,byte_size,width,height,thumb_width,version
 FROM media_assets WHERE lifecycle_state='active' AND
 (original_relative_path IN (SELECT value FROM json_each(?)) OR id IN (SELECT value FROM json_each(?))) LIMIT 100")
 .bind(&keys).bind(&keys).fetch_all(&mut *tx).await?;
    let mut info = BTreeMap::new();
    for (id, original, filename, mime, bytes, width, height, thumb, version) in rows {
        if !media::valid_media_id(&id)
            || !public_content::media_is_referenced_in_conn(&mut tx, &id).await?
        {
            continue;
        }
        for key in [Some(&id), original.as_ref()].into_iter().flatten() {
            if let Some(path) = mapped.get(key) {
                info.insert(
                    path.clone(),
                    File {
                        id: id.clone(),
                        filename: filename.clone(),
                        mime: mime.clone(),
                        bytes,
                        width,
                        height,
                        thumb: thumb.map(|_| format!("/media/{id}/thumbnail?v={version}")),
                    },
                );
            }
        }
    }
    tx.commit().await?;
    Ok(info)
}
