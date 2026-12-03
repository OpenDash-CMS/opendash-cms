use crate::error::{ApiError, ApiResult};
use opendash_core::seo::{SeoProfile, validate_template};
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};

#[derive(Debug, Clone, Serialize)]
pub struct SeoProfilesSnapshot {
    pub schema_version: u8,
    pub settings_version: i64,
    pub locale: String,
    pub profiles: Vec<SeoProfile>,
}

pub async fn settings_version_in_conn(conn: &mut SqliteConnection) -> ApiResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT version FROM seo_site_state WHERE id=1")
            .fetch_one(conn)
            .await?,
    )
}

pub async fn profiles_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
) -> ApiResult<Vec<SeoProfile>> {
    let rows: Vec<(String,String,String,Option<String>,Option<String>,Option<i64>,String)> = sqlx::query_as(
        "SELECT scope_kind,scope_key,locale,title_template,description_template,include_in_sitemap,robots_json FROM seo_profiles WHERE locale=? ORDER BY scope_kind,scope_key")
        .bind(locale).fetch_all(conn).await?;
    rows.into_iter()
        .map(
            |(
                scope_kind,
                scope_key,
                locale,
                title_template,
                description_template,
                inclusion,
                raw,
            )| {
                Ok(SeoProfile {
                    scope_kind,
                    scope_key,
                    locale,
                    title_template,
                    description_template,
                    include_in_sitemap: inclusion.map(|v| v != 0),
                    robots: serde_json::from_str(&raw)
                        .map_err(|_| ApiError::internal("Invalid stored SEO profile."))?,
                })
            },
        )
        .collect()
}

pub async fn get_profiles(db: &SqlitePool, locale: Option<&str>) -> ApiResult<SeoProfilesSnapshot> {
    let mut tx = db.begin().await?;
    let locale =
        crate::storage::settings::resolve_requested_locale_in_conn(&mut tx, locale).await?;
    let settings_version = settings_version_in_conn(&mut tx).await?;
    let profiles = profiles_in_conn(&mut tx, &locale).await?;
    tx.commit().await?;
    Ok(SeoProfilesSnapshot {
        schema_version: 1,
        settings_version,
        locale,
        profiles,
    })
}

pub async fn validate_profile_in_conn(
    conn: &mut SqliteConnection,
    p: &SeoProfile,
) -> ApiResult<()> {
    if !matches!(
        p.scope_kind.as_str(),
        "site" | "home" | "cpt_single" | "cpt_archive" | "taxonomy"
    ) {
        return Err(ApiError::unprocessable("Unknown SEO profile scope."));
    }
    let valid_key = match p.scope_kind.as_str() {
        "site" | "home" => p.scope_key.is_empty(),
        "taxonomy" => {
            sqlx::query_scalar::<_, i64>(
                "SELECT EXISTS(SELECT 1 FROM taxonomy_definitions WHERE key=?)",
            )
            .bind(&p.scope_key)
            .fetch_one(&mut *conn)
            .await?
                != 0
        }
        _ => {
            sqlx::query_scalar::<_, i64>("SELECT EXISTS(SELECT 1 FROM content_types WHERE key=?)")
                .bind(&p.scope_key)
                .fetch_one(&mut *conn)
                .await?
                != 0
        }
    };
    if !valid_key {
        return Err(ApiError::unprocessable(
            "SEO profile scope key does not exist.",
        ));
    }
    crate::storage::settings::resolve_requested_locale_in_conn(conn, Some(&p.locale)).await?;
    for v in [&p.title_template, &p.description_template]
        .into_iter()
        .flatten()
    {
        validate_template(v, &p.scope_kind).map_err(ApiError::unprocessable)?;
    }
    if serde_json::to_vec(&p.robots)
        .map_err(|_| ApiError::bad_request("Invalid robots policy."))?
        .len()
        > 512
    {
        return Err(ApiError::unprocessable("Robots policy exceeds its limit."));
    }
    Ok(())
}

pub async fn save_profile(
    db: &SqlitePool,
    p: &SeoProfile,
    expected: i64,
    delete: bool,
) -> ApiResult<SeoProfilesSnapshot> {
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let result=async {
        validate_profile_in_conn(&mut conn,p).await?;
        let bumped=sqlx::query("UPDATE seo_site_state SET version=version+1 WHERE id=1 AND version=?").bind(expected).execute(&mut *conn).await?;
        if bumped.rows_affected()!=1 {return Err(ApiError::precondition_failed("SEO settings changed. Reload before saving."));}
        if delete {
            sqlx::query("DELETE FROM seo_profiles WHERE scope_kind=? AND scope_key=? AND locale=?").bind(&p.scope_kind).bind(&p.scope_key).bind(&p.locale).execute(&mut *conn).await?;
        } else {
            sqlx::query("INSERT INTO seo_profiles(scope_kind,scope_key,locale,title_template,description_template,include_in_sitemap,robots_json) VALUES(?,?,?,?,?,?,?) ON CONFLICT(scope_kind,scope_key,locale) DO UPDATE SET title_template=excluded.title_template,description_template=excluded.description_template,include_in_sitemap=excluded.include_in_sitemap,robots_json=excluded.robots_json")
                .bind(&p.scope_kind).bind(&p.scope_key).bind(&p.locale).bind(&p.title_template).bind(&p.description_template).bind(p.include_in_sitemap.map(i64::from)).bind(serde_json::to_string(&p.robots).map_err(|_|ApiError::bad_request("Invalid robots policy."))?).execute(&mut *conn).await?;
        }
        Ok(SeoProfilesSnapshot {schema_version:1,settings_version:expected+1,locale:p.locale.clone(),profiles:profiles_in_conn(&mut conn,&p.locale).await?})
    }.await;
    match result {
        Ok(out) => {
            conn.commit().await?;
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(out)
        }
        Err(e) => Err(e),
    }
}
