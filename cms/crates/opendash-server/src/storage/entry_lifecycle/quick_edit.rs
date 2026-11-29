//! Additional Quick Edit metadata validated inside the existing writer transaction.
use super::*;
use opendash_core::content::PatchField;

pub(in crate::storage) async fn resolve_quick_edit_terms(
    conn: &mut sqlx::SqliteConnection,
    type_key: &str,
    entry_id: i64,
    locale: &str,
    patch: &MetadataPatch,
) -> crate::error::ApiResult<Vec<i64>> {
    let mut deltas: Vec<&MetadataTaxonomyPatch> = patch.taxonomy.iter().collect();
    deltas.extend(patch.taxonomies.iter());
    if deltas.len() > 32 {
        return Err(crate::error::ApiError::unprocessable(
            "Too many taxonomy changes.",
        ));
    }
    let existing: Vec<(i64, String)> = sqlx::query_as("SELECT t.id, t.kind FROM entry_terms e JOIN taxonomy_terms t ON t.id = e.term_id WHERE e.entry_id = ?").bind(entry_id).fetch_all(&mut *conn).await?;
    let mut result: std::collections::BTreeSet<i64> = existing.iter().map(|(id, _)| *id).collect();
    let mut keys = std::collections::BTreeSet::new();
    for delta in deltas {
        if !keys.insert(&delta.key) {
            return Err(crate::error::ApiError::unprocessable(
                "Duplicate taxonomy key.",
            ));
        }
        let (_, next) =
            resolve_taxonomy_delta_in_conn(conn, type_key, entry_id, locale, delta).await?;
        for (id, kind) in &existing {
            if kind == &delta.key {
                result.remove(id);
            }
        }
        result.extend(next);
    }
    if result.len() > 96 {
        return Err(crate::error::ApiError::unprocessable(
            "Too many taxonomy terms.",
        ));
    }
    Ok(result.into_iter().collect())
}

pub(in crate::storage) async fn resolve_quick_edit_hierarchy(
    conn: &mut sqlx::SqliteConnection,
    type_key: &str,
    entry_id: i64,
    locale: &str,
    effective: &opendash_core::content::EffectiveContentSchema,
    patch: &MetadataPatch,
) -> crate::error::ApiResult<(Option<i64>, i32, bool)> {
    let (parent, order): (Option<i64>, i32) = sqlx::query_as(
        "SELECT parent_id, menu_order FROM content_entries WHERE id = ? AND content_type_key = ?",
    )
    .bind(entry_id)
    .bind(type_key)
    .fetch_one(&mut *conn)
    .await?;
    let next_parent = match patch.parent_id {
        PatchField::Omitted => parent,
        PatchField::Clear => None,
        PatchField::Set(id) => Some(id),
    };
    let next_order = patch.menu_order.unwrap_or(order);
    crate::storage::entries::validate_entry_parent_in_conn(
        conn,
        type_key,
        &effective.base.descriptor.settings,
        locale,
        Some(entry_id),
        next_parent,
    )
    .await?;
    Ok((
        next_parent,
        next_order,
        next_parent != parent || next_order != order,
    ))
}
