use std::collections::{BTreeMap, BTreeSet};

use sqlx::{Row, SqliteConnection};

use crate::error::ApiResult;

use super::{
    BuilderCommerceHydration, storefront_block_collectors::CollectedCommerceTargets,
};

pub type VariantSwatchMap = BTreeMap<i64, BTreeMap<String, String>>;

fn valid_swatch_hex(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    (s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| s.to_owned())
}

pub(super) fn has_extra_targets(targets: &CollectedCommerceTargets<'_>) -> bool {
    targets.needs_product_attrs
        || targets.needs_variant_swatches
        || targets.needs_product_field_attrs
}

pub(super) async fn load_variant_swatches_for_entries_in_conn(
    conn: &mut SqliteConnection,
    entry_ids: &[i64],
    resolved_locale: &str,
    default_locale: &str,
) -> ApiResult<VariantSwatchMap> {
    let unique_ids: Vec<i64> = entry_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let ids_json = serde_json::to_string(&unique_ids)?;
    let rows = sqlx::query(
        "SELECT DISTINCT cv.entry_id, av.code, av.labels, av.color
           FROM commerce_variant_attributes va
           JOIN commerce_variants cv ON cv.id = va.variant_id
           JOIN commerce_attribute_values av ON av.id = va.value_id
          WHERE cv.entry_id IN (SELECT value FROM json_each(?))
            AND av.color IS NOT NULL
            AND av.color != ''",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut out: VariantSwatchMap = BTreeMap::new();
    for row in rows {
        let eid: i64 = row.try_get("entry_id")?;
        let Some(hex) = valid_swatch_hex(row.try_get::<Option<String>, _>("color")?.as_deref())
        else {
            continue;
        };
        let code: String = row.try_get("code")?;
        let labels_json: String = row.try_get("labels")?;
        let entry_map = out.entry(eid).or_default();
        let code_norm = code.trim().to_lowercase();
        if !code_norm.is_empty() {
            entry_map.entry(code_norm).or_insert_with(|| hex.clone());
        }
        let picked = super::public_batch_hydrate::pick_attribute_label(
            &labels_json,
            resolved_locale,
            default_locale,
            &code,
        );
        let picked_norm = picked.trim().to_lowercase();
        if !picked_norm.is_empty() {
            entry_map.insert(picked_norm, hex.clone());
        }
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&labels_json) {
            for val in map.values() {
                let norm = val.trim().to_lowercase();
                if !norm.is_empty() {
                    entry_map.entry(norm).or_insert_with(|| hex.clone());
                }
            }
        }
    }
    Ok(out)
}

pub(super) async fn hydrate_extras_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    current_entry_id: Option<i64>,
    targets: &CollectedCommerceTargets<'_>,
    out: &mut BuilderCommerceHydration,
) -> ApiResult<()> {
    if !has_extra_targets(targets) {
        return Ok(());
    }
    if targets.needs_product_field_attrs && !out.products_by_id.is_empty() {
        let ids = serde_json::to_string(&out.products_by_id.keys().collect::<Vec<_>>())
            .unwrap_or_default();
        let rows = sqlx::query(
            "WITH links(pid,vid,val) AS (
                SELECT entry_id,0,value_id FROM commerce_product_attributes WHERE entry_id IN (SELECT value FROM json_each(?1))
                UNION ALL
                SELECT v.entry_id,v.id,l.value_id FROM commerce_variant_attributes l JOIN commerce_variants v ON v.id=l.variant_id WHERE v.entry_id IN (SELECT value FROM json_each(?1))
             )
             SELECT pid,vid,a.code,v.labels,v.code FROM links JOIN commerce_attribute_values v ON v.id=val JOIN commerce_attributes a ON a.id=v.attr_id WHERE a.filterable=1 ORDER BY v.position,v.id",
        )
        .bind(ids)
        .fetch_all(&mut *conn)
        .await?;
        for row in rows {
            let labels: serde_json::Value =
                serde_json::from_str(row.get::<&str, _>(3)).unwrap_or_default();
            let label = labels
                .get(locale)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| row.get(4));
            out.public_attributes
                .entry((row.get(0), row.get(1), row.get(2)))
                .or_default()
                .push(label.to_owned());
        }
    }

    let mut pids: BTreeSet<i64> = out.products_by_id.keys().copied().collect();
    if let Some(eid) = current_entry_id.filter(|&id| id > 0) {
        pids.insert(eid);
    }
    if pids.is_empty() {
        return Ok(());
    }
    let pid_list: Vec<i64> = pids.into_iter().collect();
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;

    if targets.needs_product_attrs {
        let rows = super::public_batch_hydrate::load_product_attributes_for_entries_in_conn(
            conn,
            &pid_list,
            locale,
            &default_locale,
        )
        .await?;
        for (eid, list) in rows {
            out.product_attr_rows.insert(eid, list);
        }
    }
    if targets.needs_variant_swatches {
        let swatches = load_variant_swatches_for_entries_in_conn(
            conn,
            &pid_list,
            locale,
            &default_locale,
        )
        .await?;
        for (eid, map) in swatches {
            out.variant_swatches.insert(eid, map);
        }
    }
    Ok(())
}
