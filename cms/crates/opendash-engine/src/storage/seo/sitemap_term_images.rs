//! Public term media fields use the same attached-group and ACL authority as delivery.
use crate::error::{ApiError, ApiResult};
use opendash_core::{
    content::{
        EffectiveFieldStatus, FieldRole, LocationEvalContext, evaluate_location_rules,
        is_restricted_to_admin_only,
    },
    field_schema::collect_public_media_ids,
};
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};
pub async fn term_sitemap_image_grants(
    conn: &mut SqliteConnection,
    ids: &[i64],
) -> ApiResult<(BTreeMap<i64, BTreeSet<String>>, usize)> {
    let ids_json = serde_json::to_string(ids)?;
    let input_bytes:i64=sqlx::query_scalar("SELECT COALESCE(SUM(length(CAST(values_json AS BLOB))),0) FROM taxonomy_terms WHERE id IN (SELECT value FROM json_each(?))").bind(&ids_json).fetch_one(&mut *conn).await?;
    if input_bytes > 1024 * 1024 {
        return Err(ApiError::service_unavailable(
            "sitemap_plan_budget_exceeded",
        ));
    }
    let rows:Vec<(i64,String,String,Option<String>,Option<String>)>=sqlx::query_as("SELECT id,kind,values_json,featured_image_media_id,seo_og_image_id FROM taxonomy_terms WHERE id IN (SELECT value FROM json_each(?))").bind(ids_json).fetch_all(&mut *conn).await?;
    let mut schemas = BTreeMap::new();
    for (_, kind, _, _, _) in &rows {
        if !schemas.contains_key(kind) {
            schemas.insert(
                kind.clone(),
                crate::storage::taxonomy::load_effective_term_schema_in_tx(conn, kind).await?,
            );
        }
    }
    let mut out = BTreeMap::new();
    for (id, kind, raw, image, og) in rows {
        let mut grants: BTreeSet<String> = image.into_iter().chain(og).collect();
        if let Some(Some(schema)) = schemas.get(&kind) {
            let context = LocationEvalContext {
                taxonomy_term: Some(kind),
                user_role: FieldRole::Editor,
                ..Default::default()
            };
            let specs = schema
                .attached_groups
                .iter()
                .filter(|g| {
                    g.is_runtime_active()
                        && !is_restricted_to_admin_only(&g.location)
                        && evaluate_location_rules(&g.location, &context)
                })
                .flat_map(|g| g.fields.iter())
                .filter(|spec| {
                    !spec.is_ui_only()
                        && schema.effective_fields.get(&spec.key).is_some_and(|field| {
                            field.effective_status == EffectiveFieldStatus::Active
                        })
                })
                .cloned()
                .collect::<Vec<_>>();
            let values = serde_json::from_str(&raw)?;
            grants.extend(collect_public_media_ids(&specs, &values, false).all_ids());
        }
        out.insert(id, grants);
    }
    Ok((out, input_bytes.max(0) as usize))
}
