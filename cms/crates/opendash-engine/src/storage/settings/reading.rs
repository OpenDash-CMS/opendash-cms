//! SITE-01 typed General Settings. SQL remains in storage.

use opendash_core::content::ContentTypeDefinition;
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

use super::locales::resolve_requested_locale_in_conn;

pub const DEFAULT_POST_ARCHIVE_PER_PAGE: u16 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingPageStatus {
    Unconfigured,
    Published,
    Draft,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadingSettings {
    pub homepage_page_id: Option<i64>,
    pub posts_page_id: Option<i64>,
    pub homepage_status: ReadingPageStatus,
    pub posts_page_status: ReadingPageStatus,
    pub posts_per_page: u16,
    pub version: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadingSettingsInput {
    pub homepage_page_id: Option<i64>,
    pub posts_page_id: Option<i64>,
    #[serde(default)]
    pub posts_per_page: Option<u16>,
}

pub(crate) fn validate_posts_per_page(value: u16) -> ApiResult<()> {
    if !(1..=100).contains(&value) {
        return Err(ApiError::bad_request(
            "archive_per_page must be within 1..=100.",
        ));
    }
    Ok(())
}

pub(crate) async fn read_post_archive_per_page_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<u16> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT definition_json FROM content_types WHERE key = 'post'")
            .fetch_optional(&mut *conn)
            .await?;
    let Some(raw) = raw else {
        return Ok(DEFAULT_POST_ARCHIVE_PER_PAGE);
    };
    let definition: ContentTypeDefinition = serde_json::from_str(&raw)
        .map_err(|_| ApiError::internal("Dữ liệu loại nội dung không hợp lệ."))?;
    Ok(definition.settings.archive_per_page.clamp(1, 100))
}

pub(crate) async fn update_post_archive_per_page_in_conn(
    conn: &mut SqliteConnection,
    posts_per_page: u16,
) -> ApiResult<()> {
    validate_posts_per_page(posts_per_page)?;
    let raw: Option<String> =
        sqlx::query_scalar("SELECT definition_json FROM content_types WHERE key = 'post'")
            .fetch_optional(&mut *conn)
            .await?;
    let Some(raw) = raw else {
        return Ok(());
    };
    let mut definition: ContentTypeDefinition = serde_json::from_str(&raw)
        .map_err(|_| ApiError::internal("Dữ liệu loại nội dung không hợp lệ."))?;
    if definition.settings.archive_per_page == posts_per_page {
        return Ok(());
    }
    definition.settings.archive_per_page = posts_per_page;
    let updated_json = serde_json::to_string(&definition)
        .map_err(|_| ApiError::internal("Dữ liệu loại nội dung không hợp lệ."))?;
    sqlx::query(
        "UPDATE content_types
            SET definition_json = ?, version = version + 1, updated_at = datetime('now')
          WHERE key = 'post'",
    )
    .bind(updated_json)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Resolve public archive heading/label, honoring published `posts_page_id` title for `post`.
pub async fn resolve_archive_display_label_in_conn(
    conn: &mut SqliteConnection,
    type_key: &str,
    raw_label: &str,
    locale: &str,
) -> ApiResult<String> {
    let fallback =
        crate::content_render::localized_core_content_type_label(type_key, raw_label, locale);
    if type_key != "post" {
        return Ok(fallback.to_owned());
    }
    let trimmed_locale = locale.trim();
    let lookup_locale = if trimmed_locale.is_empty() {
        resolve_requested_locale_in_conn(conn, None).await?
    } else {
        match resolve_requested_locale_in_conn(conn, Some(trimmed_locale)).await {
            Ok(resolved) => resolved,
            Err(_) => return Ok(fallback.to_owned()),
        }
    };
    let title: Option<String> = sqlx::query_scalar(
        "SELECT e.title
           FROM site_reading_settings srs
           JOIN content_entries e ON e.id = srs.posts_page_id
           JOIN content_types t ON t.key = e.content_type_key
          WHERE srs.locale = ?
            AND e.locale = srs.locale
            AND e.content_type_key = 'page'
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL
            AND t.provider_status = 'active'
            AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1",
    )
    .bind(&lookup_locale)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| fallback.to_owned()))
}

pub async fn resolve_archive_display_label(
    db: &SqlitePool,
    type_key: &str,
    raw_label: &str,
    locale: &str,
) -> ApiResult<String> {
    let mut conn = db.acquire().await?;
    resolve_archive_display_label_in_conn(&mut conn, type_key, raw_label, locale).await
}

async fn inspect_reading_page_in_conn(
    conn: &mut SqliteConnection,
    id: Option<i64>,
) -> ApiResult<(ReadingPageStatus, Option<String>)> {
    let Some(id) = id else {
        return Ok((ReadingPageStatus::Unconfigured, None));
    };
    let row: Option<(String, String, i64, String)> = sqlx::query_as(
        "SELECT e.content_type_key, e.publication_status,
                COALESCE(json_extract(t.definition_json, '$.settings.public'), 1),
                e.locale
           FROM content_entries e
           JOIN content_types t ON t.key = e.content_type_key
          WHERE e.id = ? AND e.trashed_at IS NULL AND t.provider_status = 'active'",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(match row {
        None => (ReadingPageStatus::Deleted, None),
        Some((key, publication, public, locale))
            if key == "page" && publication == "published" && public == 1 =>
        {
            (ReadingPageStatus::Published, Some(locale))
        }
        Some((key, _, _, locale)) if key == "page" => (ReadingPageStatus::Draft, Some(locale)),
        Some(_) => (ReadingPageStatus::Draft, None),
    })
}

async fn reading_page_status_in_conn(
    conn: &mut SqliteConnection,
    id: Option<i64>,
) -> ApiResult<ReadingPageStatus> {
    Ok(inspect_reading_page_in_conn(conn, id).await?.0)
}

/// A read on an existing SQLite connection can join a public route's snapshot.
pub async fn get_reading_in_conn_for_locale(
    conn: &mut SqliteConnection,
    requested_locale: Option<&str>,
) -> ApiResult<ReadingSettings> {
    let resolved_locale = resolve_requested_locale_in_conn(conn, requested_locale).await?;
    let row: Option<(Option<i64>, Option<i64>, i64)> = sqlx::query_as(
        "SELECT homepage_page_id, posts_page_id, version
           FROM site_reading_settings WHERE locale = ?",
    )
    .bind(&resolved_locale)
    .fetch_optional(&mut *conn)
    .await?;
    let (homepage_page_id, posts_page_id, version) = row.unwrap_or((None, None, 1));
    let homepage_status = reading_page_status_in_conn(conn, homepage_page_id).await?;
    let posts_page_status = reading_page_status_in_conn(conn, posts_page_id).await?;
    let posts_per_page = read_post_archive_per_page_in_conn(conn).await?;
    Ok(ReadingSettings {
        homepage_page_id,
        posts_page_id,
        homepage_status,
        posts_page_status,
        posts_per_page,
        version,
        locale: requested_locale.map(|_| resolved_locale),
    })
}

pub async fn get_reading_for_locale(
    db: &SqlitePool,
    requested_locale: Option<&str>,
) -> ApiResult<ReadingSettings> {
    let mut tx = db.begin().await?;
    // Keep IDs, publication state and version from one SQLite read snapshot.
    let snapshot = get_reading_in_conn_for_locale(&mut tx, requested_locale).await?;
    tx.commit().await?;
    Ok(snapshot)
}

pub async fn get_reading(db: &SqlitePool) -> ApiResult<ReadingSettings> {
    get_reading_for_locale(db, None).await
}

/// Delete never clears an assignment: retain a tombstone and advance the
/// settings ETag in the *same transaction* as removal of the Page.
pub async fn bump_reading_version_on_deleted_entry_in_tx(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<()> {
    sqlx::query(
        "UPDATE site_reading_settings
            SET version = version + 1, updated_at = datetime('now')
          WHERE homepage_page_id = ? OR posts_page_id = ?",
    )
    .bind(entry_id)
    .bind(entry_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// One SQLite write transaction is the CAS boundary for settings and routes.
/// Invalid or unpublished IDs cannot be assigned; existing tombstones are
/// retained until the administrator explicitly chooses new values.
pub async fn save_reading_for_locale(
    db: &SqlitePool,
    requested_locale: Option<&str>,
    input: ReadingSettingsInput,
    expected_version: i64,
) -> ApiResult<ReadingSettings> {
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    let res: ApiResult<ReadingSettings> = async {
        let resolved_locale = resolve_requested_locale_in_conn(&mut conn, requested_locale).await?;
        let existing_ver: Option<i64> =
            sqlx::query_scalar("SELECT version FROM site_reading_settings WHERE locale = ?")
                .bind(&resolved_locale)
                .fetch_optional(&mut *conn)
                .await?;
        let current_version = existing_ver.unwrap_or(1);
        if current_version != expected_version {
            return Err(ApiError::precondition_failed(
                "Reading Settings đã thay đổi. Tải lại trước khi lưu.",
            ));
        }
        if let Some(per_page) = input.posts_per_page {
            validate_posts_per_page(per_page)?;
        }
        if input.homepage_page_id.is_some() && input.homepage_page_id == input.posts_page_id {
            return Err(ApiError::bad_request(
                "Trang chủ và Trang bài viết phải là hai Page khác nhau.",
            ));
        }
        for id in [input.homepage_page_id, input.posts_page_id]
            .into_iter()
            .flatten()
        {
            if id <= 0 {
                return Err(ApiError::bad_request(
                    "Page được chọn phải tồn tại, public và đã xuất bản.",
                ));
            }
            let (status, page_locale) = inspect_reading_page_in_conn(&mut conn, Some(id)).await?;
            if let Some(ref pl) = page_locale
                && pl != &resolved_locale
            {
                return Err(ApiError::unprocessable(
                    "Page được chọn phải thuộc đúng ngôn ngữ đang cấu hình.",
                ));
            }
            if status != ReadingPageStatus::Published {
                return Err(ApiError::bad_request(
                    "Page được chọn phải tồn tại, public và đã xuất bản.",
                ));
            }
        }
        if existing_ver.is_none() {
            sqlx::query(
                "INSERT INTO site_reading_settings
                    (locale, homepage_page_id, posts_page_id, version, updated_at)
                 VALUES (?, ?, ?, 2, datetime('now'))",
            )
            .bind(&resolved_locale)
            .bind(input.homepage_page_id)
            .bind(input.posts_page_id)
            .execute(&mut *conn)
            .await?;
        } else {
            let updated = sqlx::query(
                "UPDATE site_reading_settings
                    SET homepage_page_id = ?, posts_page_id = ?,
                        version = version + 1, updated_at = datetime('now')
                  WHERE locale = ? AND version = ?",
            )
            .bind(input.homepage_page_id)
            .bind(input.posts_page_id)
            .bind(&resolved_locale)
            .bind(expected_version)
            .execute(&mut *conn)
            .await?;
            if updated.rows_affected() != 1 {
                return Err(ApiError::precondition_failed(
                    "Reading Settings đã thay đổi. Tải lại trước khi lưu.",
                ));
            }
        }
        if let Some(per_page) = input.posts_per_page {
            update_post_archive_per_page_in_conn(&mut conn, per_page).await?;
        }
        crate::storage::permalinks::sync_claims_in_tx(&mut conn).await?;
        get_reading_in_conn_for_locale(&mut conn, requested_locale).await
    }
    .await;
    match res {
        Ok(saved) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(saved)
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(err)
        }
    }
}

pub async fn save_reading(
    db: &SqlitePool,
    input: ReadingSettingsInput,
    expected_version: i64,
) -> ApiResult<ReadingSettings> {
    save_reading_for_locale(db, None, input, expected_version).await
}

#[cfg(test)]
mod reading_settings_tests {
    use super::*;
    use axum::http::StatusCode;

    async fn setup_db() -> SqlitePool {
        let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::storage::content::preflight_builtin_key_collisions(&db)
            .await
            .unwrap();
        crate::storage::migrator().run(&db).await.unwrap();
        db
    }

    #[tokio::test]
    async fn posts_per_page_roundtrips_12_updates_version_and_rejects_invalid_range() {
        let db = setup_db().await;
        let initial = get_reading(&db).await.unwrap();
        assert_eq!(initial.posts_per_page, 20);
        let initial_ct_ver: i64 =
            sqlx::query_scalar("SELECT version FROM content_types WHERE key = 'post'")
                .fetch_one(&db)
                .await
                .unwrap();

        let saved = save_reading(
            &db,
            ReadingSettingsInput {
                homepage_page_id: None,
                posts_page_id: None,
                posts_per_page: Some(12),
            },
            initial.version,
        )
        .await
        .unwrap();
        assert_eq!(saved.posts_per_page, 12);
        assert_eq!(saved.version, initial.version + 1);
        assert_eq!(get_reading(&db).await.unwrap().posts_per_page, 12);
        let next_ct_ver: i64 =
            sqlx::query_scalar("SELECT version FROM content_types WHERE key = 'post'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(next_ct_ver, initial_ct_ver + 1);

        for invalid in [0, 101] {
            let err = save_reading(
                &db,
                ReadingSettingsInput {
                    homepage_page_id: None,
                    posts_page_id: None,
                    posts_per_page: Some(invalid),
                },
                saved.version,
            )
            .await
            .unwrap_err();
            assert_eq!(err.0, StatusCode::BAD_REQUEST);
            assert_eq!(get_reading(&db).await.unwrap().posts_per_page, 12);
        }
        db.close().await;
    }

    #[tokio::test]
    async fn resolve_archive_display_label_honors_published_posts_page_title() {
        let db = setup_db().await;
        let default_locale: String =
            sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default = 1")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(
            resolve_archive_display_label(&db, "post", "Posts", &default_locale)
                .await
                .unwrap(),
            if default_locale.starts_with("vi") {
                "Bài viết"
            } else {
                "Posts"
            }
        );
        assert_eq!(
            resolve_archive_display_label(&db, "product", "Products", "vi")
                .await
                .unwrap(),
            "Sản phẩm"
        );

        let page_id: i64 = sqlx::query_scalar(
            "INSERT INTO content_entries(content_type_key,locale,translation_group_id,slug,title,values_json,publication_status)
             VALUES ('page', ?, 'g-journal', 'journal', 'Editorial Journal', '{}', 'draft')
             RETURNING id",
        )
        .bind(&default_locale)
        .fetch_one(&db)
        .await
        .unwrap();
        sqlx::query("UPDATE content_entries SET publication_status = 'published' WHERE id = ?")
            .bind(page_id)
            .execute(&db)
            .await
            .unwrap();

        let current = get_reading(&db).await.unwrap();
        save_reading(
            &db,
            ReadingSettingsInput {
                homepage_page_id: None,
                posts_page_id: Some(page_id),
                posts_per_page: None,
            },
            current.version,
        )
        .await
        .unwrap();

        assert_eq!(
            resolve_archive_display_label(&db, "post", "Posts", &default_locale)
                .await
                .unwrap(),
            "Editorial Journal"
        );
        assert_eq!(
            resolve_archive_display_label(&db, "product", "Products", "vi")
                .await
                .unwrap(),
            "Sản phẩm"
        );
        db.close().await;
    }
}
