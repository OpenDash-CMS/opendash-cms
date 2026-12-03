use crate::error::{ApiError, ApiResult};
use opendash_core::{
    content::PatchField,
    seo::{RobotsPolicy, SeoAuthoring, validate_authoring},
};
use sqlx::SqliteConnection;
pub async fn home_robots_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
) -> ApiResult<RobotsPolicy> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT robots_json FROM site_home_seo WHERE locale=?")
            .bind(locale)
            .fetch_optional(conn)
            .await?;
    Ok(raw
        .map(|r| serde_json::from_str(&r))
        .transpose()?
        .unwrap_or_default())
}
pub async fn apply_home_robots_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    patch: &PatchField<RobotsPolicy>,
) -> ApiResult<RobotsPolicy> {
    let robots = match patch {
        PatchField::Omitted => return home_robots_in_conn(conn, locale).await,
        PatchField::Clear => RobotsPolicy::default(),
        PatchField::Set(value) => value.clone(),
    };
    let clean = validate_authoring(&SeoAuthoring {
        robots,
        focus_keywords: vec![],
    })
    .map_err(ApiError::unprocessable)?;
    sqlx::query("UPDATE site_home_seo SET robots_json=? WHERE locale=?")
        .bind(serde_json::to_string(&clean.robots)?)
        .bind(locale)
        .execute(conn)
        .await?;
    Ok(clean.robots)
}

pub async fn preview_home_seo(
    db: &sqlx::SqlitePool,
    locale: Option<&str>,
    input: &crate::seo::HomeSeoAuthoringInput,
) -> ApiResult<crate::seo::SeoView> {
    let metadata = crate::seo::validate_seo_input(&input.metadata())?;
    let saved = super::get_home_seo_for_locale(db, locale).await?;
    let robots = match &input.robots {
        PatchField::Omitted => saved.robots,
        PatchField::Clear => Default::default(),
        PatchField::Set(value) => {
            validate_authoring(&SeoAuthoring {
                robots: value.clone(),
                focus_keywords: vec![],
            })
            .map_err(ApiError::unprocessable)?
            .robots
        }
    };
    let mut conn = db.acquire().await?;
    let code =
        crate::storage::settings::resolve_requested_locale_in_conn(&mut conn, locale).await?;
    let default: bool = sqlx::query_scalar("SELECT is_default FROM site_locales WHERE code=?")
        .bind(&code)
        .fetch_one(&mut *conn)
        .await?;
    drop(conn);
    let path = if default {
        "/".into()
    } else {
        format!("/{code}")
    };
    let home = crate::seo::HomeSeoSnapshot {
        version: saved.version,
        locale: Some(code),
        title: metadata.title,
        description: metadata.description,
        og_image_id: metadata.og_image_id,
        canonical_url: metadata.canonical_url,
        noindex: metadata.noindex,
        robots,
    };
    super::build_home_seo_view_with_input(db, locale, &path, false, true, Some(home), None).await
}
