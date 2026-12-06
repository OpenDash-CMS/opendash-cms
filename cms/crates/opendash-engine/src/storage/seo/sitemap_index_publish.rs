//! Called only inside the worker's admitted, revision-checked write transaction.
use super::{sitemap_index::*, sitemap_index_candidates::PreparedIndexRow};
use crate::error::ApiResult;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;

pub async fn remove_sitemap_row(conn: &mut SqliteConnection, key: &IndexRouteKey) -> ApiResult<()> {
    let old:Option<(Option<i64>,i64)>=sqlx::query_as("SELECT part_id,fragment_bytes FROM sitemap_index_rows WHERE route_kind=? AND entity_key=? AND locale=?").bind(key.kind).bind(&key.entity_key).bind(&key.locale).fetch_optional(&mut *conn).await?;
    sqlx::query("DELETE FROM sitemap_index_rows WHERE route_kind=? AND entity_key=? AND locale=?")
        .bind(key.kind)
        .bind(&key.entity_key)
        .bind(&key.locale)
        .execute(&mut *conn)
        .await?;
    if let Some((Some(part), bytes)) = old {
        sqlx::query("UPDATE sitemap_index_parts SET stored_count=stored_count-1,stored_bytes=stored_bytes-?,revision=revision+1,changed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?").bind(bytes).bind(part).execute(conn).await?;
    }
    Ok(())
}
async fn allocate_part(
    conn: &mut SqliteConnection,
    preferred: Option<i64>,
    bytes: i64,
) -> ApiResult<Option<i64>> {
    let parts: Vec<(i64, i64, i64)> =
        sqlx::query_as("SELECT id,stored_count,stored_bytes FROM sitemap_index_parts ORDER BY id")
            .fetch_all(&mut *conn)
            .await?;
    if parts.iter().map(|p| p.1).sum::<i64>() >= 1_000_000 {
        return Ok(None);
    }
    let fits = |p: &&(i64, i64, i64)| p.1 < 5000 && p.2 + bytes <= XML_LIMIT as i64;
    if let Some(p) = parts
        .iter()
        .filter(fits)
        .find(|p| Some(p.0) == preferred)
        .or_else(|| parts.iter().find(fits))
    {
        return Ok(Some(p.0));
    }
    let Some(id) = (1..=200).find(|id| !parts.iter().any(|p| p.0 == *id)) else {
        return Ok(None);
    };
    sqlx::query("INSERT INTO sitemap_index_parts(id,stored_count,stored_bytes) VALUES(?,0,?)")
        .bind(id)
        .bind(envelope_bytes())
        .execute(conn)
        .await?;
    Ok(Some(id))
}
pub async fn publish_sitemap_row(
    conn: &mut SqliteConnection,
    policy: i64,
    row: &PreparedIndexRow,
) -> ApiResult<()> {
    let old_part: Option<i64> = sqlx::query_scalar(
        "SELECT part_id FROM sitemap_index_rows WHERE route_kind=? AND entity_key=? AND locale=?",
    )
    .bind(row.key.kind)
    .bind(&row.key.entity_key)
    .bind(&row.key.locale)
    .fetch_optional(&mut *conn)
    .await?
    .flatten();
    remove_sitemap_row(conn, &row.key).await?;
    if row.fragment.is_none() && row.error.is_none() {
        return Ok(());
    }
    let mut error = row.error.clone();
    let mut part = None;
    if error.is_none() {
        let bytes = row.fragment.as_ref().map_or(0, |v| v.len());
        if bytes > FRAGMENT_LIMIT {
            error = Some("sitemap_fragment_too_large".into())
        } else {
            part = allocate_part(conn, old_part, bytes as i64).await?;
            if part.is_none() {
                error = Some("sitemap_capacity_exceeded".into())
            }
        }
    }
    let ready = error.is_none();
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(
            INDEX_FORMAT,
            policy,
            &row.key,
            &row.dependencies
        ))?)
    );
    let source = serde_json::to_string(&row.dependencies.first().map(|d| &d.0))?;
    let fragment = if ready { row.fragment.as_deref() } else { None };
    let bytes = fragment.map_or(0, |v| v.len()) as i64;
    sqlx::query("INSERT INTO sitemap_index_rows(route_kind,entity_key,locale,numeric_id,source_key,part_id,policy_revision,source_digest,row_state,error_code,blocked_at,xml_fragment,fragment_bytes,public_label,canonical_path,public_group) VALUES(?,?,?,?,?,?,?,?,?,?,CASE WHEN ? THEN strftime('%Y-%m-%dT%H:%M:%fZ','now') ELSE NULL END,?,?,?,?,?)")
        .bind(row.key.kind).bind(&row.key.entity_key).bind(&row.key.locale).bind(row.key.numeric_id).bind(source).bind(part).bind(policy).bind(digest).bind(if ready{"ready"}else{"blocked"}).bind(error).bind(!ready).bind(fragment).bind(bytes).bind(if ready{row.label.as_deref()}else{None}).bind(if ready{row.path.as_deref()}else{None}).bind(if ready{row.group.as_deref()}else{None}).execute(&mut *conn).await?;
    let scopes: Vec<_> = row.dependencies.iter().map(|d| &d.0).collect();
    sqlx::query("INSERT INTO sitemap_index_dependencies(route_kind,entity_key,locale,scope_kind,scope_key) SELECT ?,?,?,json_extract(value,'$.kind'),json_extract(value,'$.key') FROM json_each(?)")
        .bind(row.key.kind).bind(&row.key.entity_key).bind(&row.key.locale).bind(serde_json::to_string(&scopes)?).execute(&mut *conn).await?;
    if let Some(id) = part {
        sqlx::query("UPDATE sitemap_index_parts SET stored_count=stored_count+1,stored_bytes=stored_bytes+?,revision=revision+1,changed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?").bind(bytes).bind(id).execute(conn).await?;
    }
    Ok(())
}
