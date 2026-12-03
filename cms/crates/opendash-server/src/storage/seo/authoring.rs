use crate::error::{ApiError, ApiResult};
use opendash_core::{
    content::PatchField,
    seo::{SeoAuthoring, SeoAuthoringPatch, validate_authoring},
};
use sqlx::SqliteConnection;

pub async fn authoring_in_conn(conn: &mut SqliteConnection, id: i64) -> ApiResult<SeoAuthoring> {
    let row:Option<(String,String)>=sqlx::query_as("SELECT COALESCE(a.focus_keywords_json,'[]'),COALESCE(s.robots_json,'{}') FROM content_entries e LEFT JOIN entry_seo_authoring a ON a.entry_id=e.id LEFT JOIN entry_seo s ON s.entry_id=e.id WHERE e.id=?")
        .bind(id).fetch_optional(conn).await?;
    let (keywords, robots) = row.ok_or_else(|| ApiError::not_found("Entry not found."))?;
    Ok(SeoAuthoring {
        focus_keywords: serde_json::from_str(&keywords)
            .map_err(|_| ApiError::internal("Invalid SEO keywords."))?,
        robots: serde_json::from_str(&robots)
            .map_err(|_| ApiError::internal("Invalid SEO robots policy."))?,
    })
}

pub fn merge_authoring(
    mut old: SeoAuthoring,
    patch: &PatchField<SeoAuthoringPatch>,
) -> ApiResult<SeoAuthoring> {
    match patch {
        PatchField::Omitted => {}
        PatchField::Clear => old = SeoAuthoring::default(),
        PatchField::Set(p) => {
            match &p.focus_keywords {
                PatchField::Omitted => {}
                PatchField::Clear => old.focus_keywords.clear(),
                PatchField::Set(v) => old.focus_keywords = v.clone(),
            }
            match &p.robots {
                PatchField::Omitted => {}
                PatchField::Clear => old.robots = Default::default(),
                PatchField::Set(v) => old.robots = v.clone(),
            }
        }
    }
    validate_authoring(&old).map_err(ApiError::unprocessable)
}

pub async fn apply_authoring_patch_in_tx(
    conn: &mut SqliteConnection,
    id: i64,
    patch: &PatchField<SeoAuthoringPatch>,
) -> ApiResult<SeoAuthoring> {
    let old = authoring_in_conn(conn, id).await?;
    let next = merge_authoring(old, patch)?;
    if !patch.is_omitted() {
        save_authoring_in_tx(conn, id, &next).await?;
    }
    Ok(next)
}

pub async fn save_authoring_in_tx(
    conn: &mut SqliteConnection,
    id: i64,
    value: &SeoAuthoring,
) -> ApiResult<()> {
    let clean = validate_authoring(value).map_err(ApiError::unprocessable)?;
    sqlx::query("INSERT INTO entry_seo(entry_id) VALUES(?) ON CONFLICT(entry_id) DO NOTHING")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE entry_seo SET robots_json=? WHERE entry_id=?")
        .bind(
            serde_json::to_string(&clean.robots)
                .map_err(|_| ApiError::bad_request("Invalid robots policy."))?,
        )
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("INSERT INTO entry_seo_authoring(entry_id,focus_keywords_json) VALUES(?,?) ON CONFLICT(entry_id) DO UPDATE SET focus_keywords_json=excluded.focus_keywords_json")
        .bind(id).bind(serde_json::to_string(&clean.focus_keywords).map_err(|_|ApiError::bad_request("Invalid focus keywords."))?).execute(conn).await?;
    Ok(())
}
