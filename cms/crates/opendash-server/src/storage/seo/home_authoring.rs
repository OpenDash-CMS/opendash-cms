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
