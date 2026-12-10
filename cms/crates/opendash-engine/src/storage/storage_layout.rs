//! Storage format state and explicit original/thumbnail locations.
use crate::error::{ApiError, ApiResult};
use opendash_core::package_storage::MediaLocation;
use sqlx::{SqliteConnection, SqlitePool};

pub async fn is_calendar(db: &SqlitePool) -> ApiResult<bool> {
    let has_layout:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='site_storage_layout')").fetch_one(db).await?;
    if !has_layout {
        return Ok(false);
    }
    let format: i64 = sqlx::query_scalar("SELECT format FROM site_storage_layout WHERE id=1")
        .fetch_one(db)
        .await?;
    Ok(format == 2)
}
#[derive(sqlx::FromRow)]
struct StoredMediaLocation {
    #[sqlx(default)]
    original_relative_path: Option<String>,
    #[sqlx(default)]
    thumbnail_relative_path: Option<String>,
}
pub async fn location(conn: &mut SqliteConnection, id: &str) -> ApiResult<Option<MediaLocation>> {
    let row: Option<StoredMediaLocation> = sqlx::query_as("SELECT * FROM media_assets WHERE id=?")
        .bind(id)
        .fetch_optional(conn)
        .await?;
    row.and_then(|r| {
        r.original_relative_path
            .map(|path| (path, r.thumbnail_relative_path))
    })
    .map(|(path, thumb)| MediaLocation::new(path, thumb).map_err(ApiError::internal))
    .transpose()
}
pub async fn set_location(
    conn: &mut SqliteConnection,
    id: &str,
    location: &MediaLocation,
) -> ApiResult<()> {
    MediaLocation::new(
        location.original_relative_path.clone(),
        location.thumbnail_relative_path.clone(),
    )
    .map_err(ApiError::bad_request)?;
    sqlx::query(
        "UPDATE media_assets SET original_relative_path=?,thumbnail_relative_path=? WHERE id=?",
    )
    .bind(&location.original_relative_path)
    .bind(&location.thumbnail_relative_path)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn open_read_only(path: &std::path::Path) -> ApiResult<SqlitePool> {
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    Ok(SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(crate::paths::sqlite_open_path(path))
                .create_if_missing(false)
                .read_only(true),
        )
        .await?)
}

pub async fn allocate_media_location(
    conn: &mut SqliteConnection,
    uploads: &std::path::Path,
    filename: &str,
    kind: &str,
    extension: &str,
) -> ApiResult<Option<MediaLocation>> {
    let format: i64 = sqlx::query_scalar("SELECT format FROM site_storage_layout WHERE id=1")
        .fetch_one(&mut *conn)
        .await?;
    if format != 2 {
        return Ok(None);
    }
    let tz: Option<String> =
        sqlx::query_scalar("SELECT timezone FROM site_general_settings WHERE id=1")
            .fetch_optional(&mut *conn)
            .await?;
    let timezone = jiff::tz::TimeZone::get(tz.as_deref().unwrap_or("UTC"))
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let date = jiff::Timestamp::now().to_zoned_datetime(timezone);
    let month = format!("{:04}/{:02}", date.year(), date.month());
    let stem = opendash_core::package_storage::readable_stem(
        filename,
        if kind == "video" { "video" } else { "image" },
    );
    for _ in 0..32 {
        let token = crate::auth::generate_random_token();
        let base = format!("{month}/{stem}-{}", &token[..8]);
        let original = format!("{base}.{extension}");
        let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM media_assets WHERE lower(original_relative_path) LIKE lower(?))").bind(format!("{base}.%")).fetch_one(&mut *conn).await?;
        if exists {
            continue;
        }
        let parent = uploads.join(&month);
        let basename = base.rsplit('/').next().unwrap_or("");
        crate::secrets::ensure_no_reparse_or_symlink(&parent)?;
        let collision = match std::fs::read_dir(&parent) {
            Ok(files) => files.filter_map(Result::ok).any(|f| {
                let n = f.file_name().to_string_lossy().to_ascii_lowercase();
                n.starts_with(&format!("{basename}.")) || n.starts_with(&format!("{basename}-"))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(ApiError::internal(e.to_string())),
        };
        if collision {
            continue;
        }
        return Ok(Some(
            MediaLocation::new(
                original,
                if kind == "image" {
                    Some(format!("{base}-thumbnail.png"))
                } else {
                    None
                },
            )
            .map_err(ApiError::internal)?,
        ));
    }
    Err(ApiError::conflict(
        "Could not allocate a unique media filename",
    ))
}

pub async fn media_path_inventory(
    db: &SqlitePool,
) -> ApiResult<std::collections::BTreeMap<String, String>> {
    let rows:Vec<(String,String)>=sqlx::query_as("SELECT id,original_relative_path FROM media_assets WHERE original_relative_path IS NOT NULL UNION ALL SELECT id,thumbnail_relative_path FROM media_assets WHERE thumbnail_relative_path IS NOT NULL UNION ALL SELECT media_id,relative_path FROM media_variants LIMIT 100001").fetch_all(db).await?;
    if rows.len() > 100000 {
        return Err(ApiError::conflict(
            "Media path inventory exceeds 100000 files",
        ));
    }
    Ok(rows.into_iter().map(|(id, path)| (path, id)).collect())
}

pub async fn initialize_new_layout(db: &SqlitePool) -> ApiResult<()> {
    initialize_new_layout_with_bootstrap(db, None, None).await
}

pub async fn initialize_new_layout_with_bootstrap(
    db: &SqlitePool,
    bootstrap_lang: Option<&str>,
    bootstrap_title: Option<&str>,
) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("UPDATE site_storage_layout SET format=2 WHERE id=1")
        .execute(&mut *tx)
        .await?;
    let effective_locale = if let Some(raw_lang) = bootstrap_lang {
        match crate::storage::settings::apply_single_locale_content_language_in_conn(
            &mut tx, raw_lang, true,
        )
        .await?
        {
            crate::storage::settings::SingleLocaleSwitchOutcome::Unchanged(code)
            | crate::storage::settings::SingleLocaleSwitchOutcome::Switched(code) => {
                let base_code = code.split('-').next().unwrap_or(&code);
                if let Some(opt) = opendash_core::i18n::CMS_LANGUAGE_CATALOG
                    .iter()
                    .find(|opt| (opt.code == code || opt.code == base_code) && opt.installed)
                {
                    sqlx::query(
                        "UPDATE site_general_settings
                         SET cms_locale = ?, version = version + 1
                         WHERE id = 1",
                    )
                    .bind(opt.code)
                    .execute(&mut *tx)
                    .await?;
                }
                Some(code)
            }
            crate::storage::settings::SingleLocaleSwitchOutcome::ReservedLanguage(msg) => {
                return Err(ApiError::unprocessable(msg));
            }
            crate::storage::settings::SingleLocaleSwitchOutcome::MultiLocaleConflict
            | crate::storage::settings::SingleLocaleSwitchOutcome::OrphanedLocaleConflict => {
                return Err(ApiError::conflict(
                    "Cannot apply bootstrap content_language on non-single-locale database.",
                ));
            }
        }
    } else {
        None
    };
    if let Some(raw_title) = bootstrap_title {
        let clean_title = raw_title.trim();
        let target_locale = match effective_locale {
            Some(code) => code,
            None => sqlx::query_scalar::<_, String>(
                "SELECT code FROM site_locales WHERE is_default = 1 AND deleted_at IS NULL LIMIT 1",
            )
            .fetch_one(&mut *tx)
            .await?,
        };
        sqlx::query(
            "UPDATE site_general_settings
             SET site_title = ?, version = version + 1
             WHERE id = 1",
        )
        .bind(clean_title)
        .execute(&mut *tx)
        .await?;
        let cur_tagline: String = sqlx::query_scalar::<_, String>(
            "SELECT tagline FROM site_general_settings_locales WHERE locale = ?",
        )
        .bind(&target_locale)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or_default();
        sqlx::query(
            "INSERT INTO site_general_settings_locales (locale, site_title, tagline, version)
             VALUES (?, ?, ?, 2)
             ON CONFLICT(locale) DO UPDATE SET
                 site_title = excluded.site_title,
                 version = site_general_settings_locales.version + 1",
        )
        .bind(&target_locale)
        .bind(clean_title)
        .bind(&cur_tagline)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn layout_status(db: &SqlitePool) -> ApiResult<(i64, Option<String>, String)> {
    Ok(
        sqlx::query_as("SELECT format,run_id,phase FROM site_storage_layout WHERE id=1")
            .fetch_one(db)
            .await?,
    )
}

pub async fn verify_integrity(db: &SqlitePool) -> ApiResult<()> {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(db)
        .await?;
    if integrity != "ok"
        || !sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(db)
            .await?
            .is_empty()
    {
        return Err(ApiError::conflict("Database integrity check failed"));
    }
    Ok(())
}

pub async fn detach_restored_run(db: &SqlitePool) -> ApiResult<()> {
    sqlx::query("UPDATE site_storage_layout SET run_id=NULL,phase='idle',manifest_relative_path=NULL,manifest_sha256=NULL WHERE id=1 AND format=2").execute(db).await?;
    Ok(())
}

pub async fn check_format2_startup(paths: &crate::paths::SitePaths) -> ApiResult<bool> {
    let fresh_site = !paths.db_path().exists();
    if !fresh_site {
        let read = open_read_only(paths.db_path()).await?;
        let calendar = is_calendar(&read).await?;
        let status = if calendar {
            Some(layout_status(&read).await?)
        } else {
            None
        };
        read.close().await;
        let Some((format, _, phase)) = status else {
            return Err(ApiError::service_unavailable(
                "Storage layout format 2 is required.",
            ));
        };
        if format != 2 || !matches!(phase.as_str(), "idle" | "complete" | "cleanup_pending") {
            return Err(ApiError::service_unavailable(
                "Storage layout format 2 is incomplete.",
            ));
        }
    }
    Ok(fresh_site)
}

pub async fn prepare_restored_format2_db(db_path: &std::path::Path) -> ApiResult<()> {
    let opts = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(crate::paths::sqlite_open_path(db_path))
        .create_if_missing(false);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?;
    let calendar = is_calendar(&pool).await?;
    if !calendar {
        pool.close().await;
        return Err(ApiError::bad_request(
            "Storage layout format 2 is required.",
        ));
    }
    detach_restored_run(&pool).await?;
    pool.close().await;
    Ok(())
}
