use crate::error::ApiResult;
use sqlx::{SqliteConnection, SqlitePool};
use std::collections::BTreeMap;

pub async fn extension_sources_in_conn(
    conn: &mut SqliteConnection,
    id: i64,
) -> ApiResult<BTreeMap<String, String>> {
    let query = super::effective_policy_query(
        "SELECT owner_kind,plugin_id,seo_json FROM active_seo_projections WHERE entry_id=? ORDER BY owner_rank,plugin_id",
    );
    let rows: Vec<(String, String, String)> =
        sqlx::query_as(query).bind(id).fetch_all(conn).await?;
    let mut sources = BTreeMap::new();
    for (kind, id, raw) in rows {
        let value: serde_json::Value = serde_json::from_str(&raw)?;
        for field in ["title", "description", "canonical_url", "og_image_id"] {
            if value.get(field).is_some_and(|v| !v.is_null()) {
                sources.insert(field.into(), format!("{kind}:{id}"));
            }
        }
    }
    Ok(sources)
}
pub async fn public_excerpt(db: &SqlitePool, key: &str, raw: &str) -> ApiResult<String> {
    let Some(schema) = crate::storage::content::load_effective_content_schema(db, key).await?
    else {
        return Ok(String::new());
    };
    let allowed = schema.effective_fields.get("excerpt").is_some_and(|field| {
        let (role, _, public) = field.definition.effective_acl();
        field.effective_status == opendash_core::content::EffectiveFieldStatus::Active
            && role <= opendash_core::content::FieldRole::Editor
            && public == opendash_core::field_schema::PublicExposure::Public
            && !schema.is_group_admin_only(&field.source_id)
    });
    if !allowed {
        return Ok(String::new());
    }
    let value: serde_json::Value = serde_json::from_str(raw)?;
    Ok(value
        .get("excerpt")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned())
}
