use std::collections::{BTreeSet, HashMap};

use opendash_core::commerce::ProductKind;
use opendash_core::import::ImportWarningSeverity;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::ApiResult;

use super::push_warn;
use super::rollback::RollbackCtx;

pub(super) async fn variant_is_protected_in_conn(
    conn: &mut SqliteConnection,
    variant_id: i64,
) -> ApiResult<bool> {
    let protected: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM commerce_order_items WHERE variant_id = ?1)
             OR EXISTS(
                 SELECT 1
                   FROM commerce_flash_sale_items fsi
                   LEFT JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
                  WHERE fsi.variant_id = ?1
                    AND (
                        fs.status IN ('draft', 'active')
                        OR EXISTS(SELECT 1 FROM commerce_flash_sale_allocations a WHERE a.flash_sale_item_id = fsi.id)
                        OR EXISTS(SELECT 1 FROM commerce_flash_sale_reservations r WHERE r.flash_sale_item_id = fsi.id AND r.expires_at > unixepoch())
                    )
             )
             OR EXISTS(SELECT 1 FROM commerce_inventory_reservations WHERE variant_id = ?1 AND expires_at > unixepoch())
             OR EXISTS(SELECT 1 FROM commerce_digital_files WHERE variant_id = ?1)",
    )
    .bind(variant_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(protected != 0)
}

pub(crate) async fn check_commerce_entry_rollback_protection(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<Option<(&'static str, &'static str)>> {
    let has_orders: i64 = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM commerce_order_items
             WHERE entry_id = ?1 OR variant_id IN (SELECT id FROM commerce_variants WHERE entry_id = ?1)
        )",
    )
    .bind(entry_id)
    .fetch_one(&mut *conn)
    .await?;
    if has_orders != 0 {
        return Ok(Some((
            "rollback_product_has_orders",
            "Retained product referenced by existing order line items.",
        )));
    }

    let in_flash_sale: i64 = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1
              FROM commerce_flash_sale_items fsi
              LEFT JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
             WHERE (fsi.entry_id = ?1 OR fsi.variant_id IN (SELECT id FROM commerce_variants WHERE entry_id = ?1))
               AND (
                   fs.status IN ('draft', 'active')
                   OR EXISTS(SELECT 1 FROM commerce_flash_sale_allocations a WHERE a.flash_sale_item_id = fsi.id)
                   OR EXISTS(SELECT 1 FROM commerce_flash_sale_reservations r WHERE r.flash_sale_item_id = fsi.id AND r.expires_at > unixepoch())
               )
        )",
    )
    .bind(entry_id)
    .fetch_one(&mut *conn)
    .await?;
    if in_flash_sale != 0 {
        return Ok(Some((
            "rollback_product_in_flash_sale",
            "Retained product referenced by Flash Sale campaigns or committed allocations.",
        )));
    }

    let active_res: i64 = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1
              FROM commerce_inventory_reservations cir
              JOIN commerce_variants cv ON cv.id = cir.variant_id
             WHERE cv.entry_id = ?1 AND cir.expires_at > unixepoch()
        )",
    )
    .bind(entry_id)
    .fetch_one(&mut *conn)
    .await?;
    if active_res != 0 {
        return Ok(Some((
            "rollback_product_has_active_reservations",
            "Retained product with active checkout stock reservations.",
        )));
    }

    let has_digital: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM commerce_digital_files WHERE entry_id = ?1)",
    )
    .bind(entry_id)
    .fetch_one(&mut *conn)
    .await?;
    if has_digital != 0 {
        return Ok(Some((
            "rollback_product_has_digital_files",
            "Retained product because attached digital download files must be preserved.",
        )));
    }

    Ok(None)
}

async fn detach_variant_map_row(
    conn: &mut SqliteConnection,
    job_id: &str,
    variant_id: i64,
) -> ApiResult<()> {
    sqlx::query(
        "UPDATE data_import_source_map
            SET created_by_job_id = NULL
          WHERE created_by_job_id = ? AND target_variant_id = ?",
    )
    .bind(job_id)
    .bind(variant_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Rolls back standalone `commerce_variant` rows created by `Upsert` re-runs on preserved products.
pub(super) async fn rollback_standalone_variants(
    db: &SqlitePool,
    job_id: &str,
    ctx: &mut RollbackCtx,
) -> ApiResult<()> {
    let rows: Vec<(i64, i64, Option<String>)> = sqlx::query_as(
        "SELECT m.target_variant_id, v.entry_id, m.last_job_id
           FROM data_import_source_map m
           JOIN commerce_variants v ON v.id = m.target_variant_id
          WHERE m.created_by_job_id = ?
            AND m.source_entity_kind = 'commerce_variant'
            AND m.target_variant_id IS NOT NULL
          ORDER BY v.entry_id ASC, m.target_variant_id DESC",
    )
    .bind(job_id)
    .fetch_all(db)
    .await?;

    if rows.is_empty() {
        return Ok(());
    }

    let mut by_entry: HashMap<i64, Vec<(i64, Option<String>)>> = HashMap::new();
    let mut entry_order = Vec::new();
    for (vid, eid, lj) in rows {
        if !by_entry.contains_key(&eid) {
            entry_order.push(eid);
        }
        by_entry.entry(eid).or_default().push((vid, lj));
    }

    for entry_ids_chunk in entry_order.chunks(25) {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        for &eid in entry_ids_chunk {
            let candidates = by_entry.get(&eid).cloned().unwrap_or_default();
            let has_axes: i64 = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM commerce_attribute_axes WHERE entry_id = ?)",
            )
            .bind(eid)
            .fetch_one(&mut *tx)
            .await?;

            let mut total_existing: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM commerce_variants WHERE entry_id = ?")
                    .bind(eid)
                    .fetch_one(&mut *tx)
                    .await?;

            let mut deleted_any = false;
            for (vid, last_job) in candidates {
                let modified_later = last_job.as_deref().is_some_and(|lj| lj != job_id);
                let protected = has_axes != 0
                    || total_existing <= 1
                    || variant_is_protected_in_conn(&mut tx, vid).await?;

                if modified_later || protected {
                    detach_variant_map_row(&mut tx, job_id, vid).await?;
                    ctx.summary.variants_skipped_protected += 1;
                    let ext = format!("commerce_variant:{vid}");
                    push_warn(
                        &mut ctx.warnings,
                        &mut ctx.warnings_total,
                        "rollback_variant_protected",
                        ImportWarningSeverity::Warning,
                        Some(&ext),
                        format!(
                            "Retained standalone variant #{vid} because it is protected or the last variant."
                        ),
                    );
                    continue;
                }

                let res =
                    sqlx::query("DELETE FROM commerce_variants WHERE id = ? AND entry_id = ?")
                        .bind(vid)
                        .bind(eid)
                        .execute(&mut *tx)
                        .await?;
                if res.rows_affected() > 0 {
                    total_existing -= 1;
                    ctx.summary.variants_deleted += 1;
                    deleted_any = true;
                }
            }

            if deleted_any {
                reconcile_surviving_product_after_variant_delete(&mut tx, eid).await?;
            }
        }
        tx.commit().await?;
    }

    Ok(())
}

async fn reconcile_surviving_product_after_variant_delete(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<()> {
    let surviving: Vec<(
        i64,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
        Option<i64>,
        i64,
        i64,
        i64,
    )> = sqlx::query_as(
        "SELECT id, option1, option2, option3, price_minor, compare_at_minor,
                track_inventory, stock_qty, is_default
           FROM commerce_variants
          WHERE entry_id = ?
          ORDER BY position ASC, id ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;

    if surviving.is_empty() {
        return Ok(());
    }

    if !surviving.iter().any(|r| r.8 != 0) {
        let first_id = surviving[0].0;
        sqlx::query("UPDATE commerce_variants SET is_default = 1 WHERE id = ?")
            .bind(first_id)
            .execute(&mut *conn)
            .await?;
    }

    let all_simple = surviving.iter().all(|r| r.1.is_none());
    let next_kind = if all_simple {
        sqlx::query("DELETE FROM commerce_product_options WHERE entry_id = ?")
            .bind(entry_id)
            .execute(&mut *conn)
            .await?;
        let first_id = surviving[0].0;
        sqlx::query("UPDATE commerce_variants SET title = 'Default', is_default = 1 WHERE id = ?")
            .bind(first_id)
            .execute(&mut *conn)
            .await?;
        ProductKind::Simple.as_str()
    } else {
        let mut axis_sets: [BTreeSet<String>; 3] =
            [BTreeSet::new(), BTreeSet::new(), BTreeSet::new()];
        for r in &surviving {
            if let Some(ref o1) = r.1 {
                axis_sets[0].insert(o1.clone());
            }
            if let Some(ref o2) = r.2 {
                axis_sets[1].insert(o2.clone());
            }
            if let Some(ref o3) = r.3 {
                axis_sets[2].insert(o3.clone());
            }
        }
        let opt_rows = sqlx::query(
            "SELECT id, position, values_json FROM commerce_product_options WHERE entry_id = ? ORDER BY position ASC",
        )
        .bind(entry_id)
        .fetch_all(&mut *conn)
        .await?;
        for row in opt_rows {
            let oid: i64 = row.try_get("id")?;
            let pos: i64 = row.try_get("position")?;
            let vals_raw: String = row.try_get("values_json")?;
            let vals: Vec<String> = serde_json::from_str(&vals_raw).unwrap_or_default();
            if let Some(used) = usize::try_from(pos).ok().and_then(|p| axis_sets.get(p)) {
                let pruned: Vec<String> = vals.into_iter().filter(|v| used.contains(v)).collect();
                let next_json = serde_json::to_string(&pruned)?;
                sqlx::query("UPDATE commerce_product_options SET values_json = ? WHERE id = ?")
                    .bind(next_json)
                    .bind(oid)
                    .execute(&mut *conn)
                    .await?;
            }
        }
        ProductKind::Variable.as_str()
    };

    let (pmin, pmax, cmp_min) = summarize_surviving_prices(&surviving);
    let total_stock: i64 = surviving
        .iter()
        .filter(|r| r.6 != 0)
        .fold(0i64, |acc, r| acc.saturating_add(r.7));
    let any_untracked = surviving.iter().any(|r| r.6 == 0);
    let in_stock = any_untracked || total_stock > 0;

    sqlx::query(
        "UPDATE commerce_product_meta
            SET product_kind = ?,
                price_min_minor = ?,
                price_max_minor = ?,
                compare_at_min_minor = ?,
                in_stock = ?,
                total_stock = ?,
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE entry_id = ?",
    )
    .bind(next_kind)
    .bind(pmin)
    .bind(pmax)
    .bind(cmp_min)
    .bind(i64::from(in_stock))
    .bind(total_stock)
    .bind(entry_id)
    .execute(&mut *conn)
    .await?;

    Ok(())
}

#[cfg(test)]
pub(crate) mod test_support {
    use sqlx::SqlitePool;

    pub(crate) async fn seed_admin_session(db: &SqlitePool, user_id: i64, token_hash: &str) {
        sqlx::query(
            "INSERT INTO sessions (token_hash, user_id, csrf_token, expires_at, session_id)
             VALUES (?, ?, 'csrf-test', 4102444800, 'sess-test')",
        )
        .bind(token_hash)
        .bind(user_id)
        .execute(db)
        .await
        .unwrap();
    }

    pub(crate) async fn count_cat_by_name(db: &SqlitePool, name: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM taxonomy_terms WHERE kind = 'product_cat' AND name = ?",
        )
        .bind(name)
        .fetch_one(db)
        .await
        .unwrap()
    }

    pub(crate) async fn mapped_entry_id(db: &SqlitePool, ext_id: &str) -> i64 {
        sqlx::query_scalar("SELECT target_entry_id FROM data_import_source_map WHERE source_external_id = ? AND target_entry_id IS NOT NULL")
            .bind(ext_id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    pub(crate) async fn set_entry_builder_mode(db: &SqlitePool, entry_id: i64, body: &str) {
        let json = serde_json::json!({ "body": body }).to_string();
        sqlx::query(
            "UPDATE content_entries SET content_mode = 'builder', values_json = ? WHERE id = ?",
        )
        .bind(json)
        .bind(entry_id)
        .execute(db)
        .await
        .unwrap();
    }

    pub(crate) async fn entry_values_json(db: &SqlitePool, entry_id: i64) -> String {
        sqlx::query_scalar("SELECT values_json FROM content_entries WHERE id = ?")
            .bind(entry_id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    pub(crate) async fn variant_stock_by_opt1(db: &SqlitePool, entry_id: i64, opt1: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT stock_qty FROM commerce_variants WHERE entry_id = ? AND option1 = ?",
        )
        .bind(entry_id)
        .bind(opt1)
        .fetch_one(db)
        .await
        .unwrap()
    }

    pub(crate) async fn count_variants(db: &SqlitePool, entry_id: i64) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM commerce_variants WHERE entry_id = ?")
            .bind(entry_id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    pub(crate) async fn variant_sku(db: &SqlitePool, entry_id: i64) -> Option<String> {
        sqlx::query_scalar("SELECT sku FROM commerce_variants WHERE entry_id = ? LIMIT 1")
            .bind(entry_id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    pub(crate) async fn product_kind(db: &SqlitePool, entry_id: i64) -> String {
        sqlx::query_scalar("SELECT product_kind FROM commerce_product_meta WHERE entry_id = ?")
            .bind(entry_id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    pub(crate) async fn attach_digital_file(db: &SqlitePool, entry_id: i64) {
        sqlx::query(
            "INSERT INTO commerce_digital_files (entry_id, title, delivery_kind, filename, byte_size, external_url)
             VALUES (?, 'Manual', 'external_url', 'm.pdf', 0, 'https://example.com/m.pdf')",
        )
        .bind(entry_id)
        .execute(db)
        .await
        .unwrap();
    }
}

#[allow(clippy::type_complexity)]
fn summarize_surviving_prices(
    rows: &[(
        i64,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
        Option<i64>,
        i64,
        i64,
        i64,
    )],
) -> (i64, i64, Option<i64>) {
    let mut pmin = i64::MAX;
    let mut pmax = i64::MIN;
    let mut cmp_min: Option<i64> = None;
    for r in rows {
        let (price, cmp) = (r.4, r.5);
        pmin = pmin.min(price);
        pmax = pmax.max(price);
        if let Some(c) = cmp.filter(|&c| c > price && price > 0) {
            cmp_min = Some(cmp_min.map_or(c, |cur| cur.min(c)));
        }
    }
    if pmin == i64::MAX {
        (0, 0, None)
    } else if pmin == pmax {
        (pmin, pmax, cmp_min)
    } else {
        (pmin, pmax, None)
    }
}
