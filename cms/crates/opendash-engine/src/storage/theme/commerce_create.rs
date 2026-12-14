//! The server and Studio agree on the complete disk snapshot and live selection.
//! Hold a SQLite writer reservation only across the final comparison and file write.
use crate::{
    error::{ApiError, ApiResult},
    storage::settings,
};
use serde_json::{Value, json};
use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};

async fn context(
    conn: &mut SqliteConnection,
    theme: &str,
    folder: &str,
    digest: &str,
) -> ApiResult<Option<Value>> {
    let selected=sqlx::query_as::<_,(String,i64)>("SELECT revision_id, version FROM runtime_theme_selection WHERE id=1 AND theme_id=? AND revision_id IS NOT NULL")
        .bind(theme).fetch_optional(&mut *conn).await?;
    let Some((revision, version)) = selected else {
        return Ok(None);
    };
    if !settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(None);
    }
    let locales: Vec<String> = settings::list_enabled_locales_in_conn(conn)
        .await?
        .into_iter()
        .map(|item| item.code.to_ascii_lowercase())
        .collect();
    let token = crate::package_fs::sha256_hex(
        json!([theme, folder, digest, revision, version, locales])
            .to_string()
            .as_bytes(),
    );
    Ok(Some(json!({"snapshot":token,"locales":locales})))
}

pub async fn commerce_create_context(
    db: &SqlitePool,
    theme: &str,
    folder: &str,
    digest: &str,
) -> ApiResult<Option<Value>> {
    let mut tx = db.begin().await?;
    context(&mut tx, theme, folder, digest).await
}

pub async fn reserve_commerce_create(
    db: &SqlitePool,
    theme: &str,
    folder: &str,
    digest: &str,
    snapshot: &str,
    locale: &str,
    local: bool,
) -> ApiResult<Transaction<'static, Sqlite>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let stale = || ApiError::conflict("Store layout source changed");
    let current = context(&mut tx, theme, folder, digest)
        .await?
        .ok_or_else(stale)?;
    let languages = current["locales"].as_array().ok_or_else(stale)?;
    if current["snapshot"] != snapshot
        || !languages.iter().any(|lang| lang == locale)
        || (local && languages.len() < 2)
    {
        return Err(stale());
    }
    Ok(tx)
}
