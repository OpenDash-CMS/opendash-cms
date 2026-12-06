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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct InventoryMedia {
    pub id: String,
    pub filename: String,
    pub kind: String,
    pub extension: String,
    pub created_at: String,
    pub lifecycle_state: String,
    pub version: i64,
    pub original_relative_path: Option<String>,
    pub thumbnail_relative_path: Option<String>,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct InventoryTheme {
    pub revision_id: String,
    pub theme_id: String,
    pub version: String,
    pub revision_digest: String,
    pub manifest_json: String,
    pub file_digests_json: String,
    pub provenance_json: String,
    pub created_at: String,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct InventoryPlugin {
    pub id: String,
    pub version: String,
    pub manifest_json: String,
    pub enabled: i64,
    pub revision_generation: i64,
    pub revision_digest: Option<String>,
    pub provenance_json: String,
    pub blocks_json: Option<String>,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct InventoryVariant {
    pub media_id: String,
    pub version: i64,
    pub spec: String,
    pub format: String,
    pub relative_path: String,
    pub sha256: String,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LayoutInventory {
    pub schema: i64,
    pub format: i64,
    pub pending_jobs: i64,
    pub selected_revision: Option<String>,
    pub selected_theme: Option<String>,
    pub themes: Vec<InventoryTheme>,
    pub plugins: Vec<InventoryPlugin>,
    pub media: Vec<InventoryMedia>,
    pub variants: Vec<InventoryVariant>,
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
pub async fn inventory(db: &SqlitePool) -> ApiResult<LayoutInventory> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM media_assets")
        .fetch_one(db)
        .await?;
    if count > 10000 {
        return Err(ApiError::conflict(
            "Offline inventory exceeds 10000 media assets",
        ));
    }
    let schema: i64 =
        sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations WHERE success=1")
            .fetch_one(db)
            .await?;
    let format = if schema >= 69 {
        sqlx::query_scalar("SELECT format FROM site_storage_layout WHERE id=1")
            .fetch_one(db)
            .await?
    } else {
        1
    };
    let pending_jobs:i64=sqlx::query_scalar("SELECT (SELECT count(*) FROM media_replace_jobs WHERE phase IN ('staged','moving_old','promoting_new'))+(SELECT count(*) FROM media_delete_jobs WHERE phase IN ('tombstoned','moving'))+(SELECT count(*) FROM import_runs WHERE state IN ('staged','files_verified'))").fetch_one(db).await?;
    let selected_revision: Option<String> =
        sqlx::query_scalar("SELECT revision_id FROM theme_active_selection WHERE id=1")
            .fetch_optional(db)
            .await?
            .flatten();
    let themes=sqlx::query_as("SELECT revision_id,theme_id,version,revision_digest,manifest_json,file_digests_json,provenance_json,created_at FROM theme_revisions ORDER BY theme_id,created_at,revision_id").fetch_all(db).await?;
    let plugins=sqlx::query_as("SELECT p.id,p.version,p.manifest_json,p.enabled,p.revision_generation,r.revision_digest,p.provenance_json,r.blocks_json FROM plugins p LEFT JOIN plugin_revisions r ON r.id=p.active_revision_id ORDER BY p.id").fetch_all(db).await?;
    let media = if schema >= 69 {
        sqlx::query_as("SELECT id,filename,kind,extension,created_at,lifecycle_state,version,original_relative_path,thumbnail_relative_path FROM media_assets ORDER BY id").fetch_all(db).await?
    } else {
        sqlx::query_as("SELECT id,filename,kind,extension,created_at,lifecycle_state,version,NULL AS original_relative_path,NULL AS thumbnail_relative_path FROM media_assets ORDER BY id").fetch_all(db).await?
    };
    let variants=sqlx::query_as("SELECT media_id,version,spec,format,relative_path,sha256 FROM media_variants ORDER BY media_id,version,spec,format").fetch_all(db).await?;
    let selected_theme = if schema >= 69 {
        sqlx::query_scalar("SELECT theme_id FROM theme_active_selection WHERE id=1")
            .fetch_optional(db)
            .await?
            .flatten()
    } else {
        None
    };
    Ok(LayoutInventory {
        schema,
        format,
        pending_jobs,
        selected_revision,
        selected_theme,
        themes,
        plugins,
        media,
        variants,
    })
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

pub async fn open_legacy_recovery(path: &std::path::Path) -> ApiResult<SqlitePool> {
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(crate::paths::sqlite_open_path(path))
                .create_if_missing(false)
                .foreign_keys(true),
        )
        .await?;
    let schema: i64 =
        sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations WHERE success=1")
            .fetch_one(&pool)
            .await?;
    if schema < 69 {
        sqlx::raw_sql("CREATE TEMP VIEW runtime_theme_revisions AS SELECT * FROM theme_revisions; CREATE TEMP VIEW runtime_plugin_revisions AS SELECT * FROM plugin_revisions; CREATE TEMP VIEW runtime_theme_selection AS SELECT *,NULL AS theme_id FROM theme_active_selection;").execute(&pool).await?;
    }
    Ok(pool)
}

pub use super::storage_layout_migration::*;
