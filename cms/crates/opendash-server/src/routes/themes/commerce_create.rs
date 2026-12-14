//! Optional Studio-only condition on a create-only theme file request.
use crate::{
    error::{ApiError, ApiResult},
    storage::theme,
};
use axum::http::{HeaderMap, header};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::path::Path;

pub(super) async fn guard(
    headers: Option<&HeaderMap>,
    db: &SqlitePool,
    theme: &str,
    folder: &str,
    dir: &Path,
    path: &str,
) -> ApiResult<Option<Transaction<'static, Sqlite>>> {
    let Some(headers) = headers else {
        return Ok(None);
    };
    const NAME: &str = "x-opendash-commerce-create";
    let Some(raw) = headers.get(NAME) else {
        return Ok(None);
    };
    let bad = || ApiError::bad_request("Invalid layout precondition");
    if headers.get_all(NAME).iter().count() != 1
        || headers.get(header::IF_NONE_MATCH).is_none_or(|v| v != "*")
        || headers.contains_key(header::IF_MATCH)
    {
        return Err(bad());
    }
    let value = raw.to_str().map_err(|_| bad())?;
    let pieces: Vec<_> = value.split('.').collect();
    let [snapshot, locale, ack] = pieces.as_slice() else {
        return Err(bad());
    };
    let slug = path
        .rsplit('/')
        .next()
        .and_then(|v| v.strip_suffix(".json"))
        .ok_or_else(bad)?;
    let shared = format!("templates/commerce/{slug}.json");
    let localized = format!("templates/commerce/{locale}/{slug}.json");
    if opendash_core::builder::commerce_layout::required(slug).is_none()
        || (path != shared && path != localized)
        || !matches!(*ack, "0" | "1")
    {
        return Err(bad());
    }
    let files = crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?;
    let html = files.contains_key(&format!("templates/commerce/{slug}.html"))
        || files.contains_key(&format!("commerce/{slug}.html"));
    if files.contains_key(path)
        || (path == shared && files.contains_key(&localized))
        || (html && *ack != "1")
    {
        return Err(ApiError::conflict(
            "Review the effective store layout again",
        ));
    }
    let digest = theme::compute_canonical_file_map_digest(&files).0;
    theme::reserve_commerce_create(
        db,
        theme,
        folder,
        &digest,
        snapshot,
        locale,
        path == localized,
    )
    .await
    .map(Some)
}
