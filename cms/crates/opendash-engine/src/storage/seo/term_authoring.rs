use crate::error::{ApiError, ApiResult};
use opendash_core::{
    content::PatchField,
    seo::{RobotsPolicy, SeoAuthoring, validate_authoring},
};
use sqlx::SqliteConnection;
pub async fn term_robots_in_conn(conn: &mut SqliteConnection, id: i64) -> ApiResult<RobotsPolicy> {
    let raw: String = sqlx::query_scalar("SELECT seo_robots_json FROM taxonomy_terms WHERE id=?")
        .bind(id)
        .fetch_one(conn)
        .await?;
    Ok(serde_json::from_str(&raw)?)
}
pub async fn apply_term_robots_in_conn(
    conn: &mut SqliteConnection,
    id: i64,
    patch: &PatchField<RobotsPolicy>,
) -> ApiResult<()> {
    let robots = match patch {
        PatchField::Omitted => return Ok(()),
        PatchField::Clear => RobotsPolicy::default(),
        PatchField::Set(v) => v.clone(),
    };
    let clean = validate_authoring(&SeoAuthoring {
        robots,
        focus_keywords: vec![],
    })
    .map_err(ApiError::unprocessable)?;
    sqlx::query("UPDATE taxonomy_terms SET seo_robots_json=? WHERE id=?")
        .bind(serde_json::to_string(&clean.robots)?)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
