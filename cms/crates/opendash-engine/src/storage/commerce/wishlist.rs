use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{MAX_WISHLIST_ITEMS, WishlistWriteInput};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

use super::{
    ProductSummaryView,
    product_media::{
        collect_summary_row_media_candidates, load_active_media_map_in_conn,
        load_commerce_public_policy_in_conn,
    },
    storefront_enrich::{
        enrich_product_summaries_in_conn, map_product_summary_row, resolve_product_urls_in_conn,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WishlistItemView {
    pub entry_id: i64,
    pub variant_id: Option<i64>,
    pub variant_title: Option<String>,
    pub sku: Option<String>,
    pub product: ProductSummaryView,
    pub added_at: String,
}

async fn list_customer_wishlist_in_conn(
    conn: &mut SqliteConnection,
    customer_id: i64,
    _resolved_locale: &str,
) -> ApiResult<Vec<WishlistItemView>> {
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let rows = sqlx::query(
        "SELECT w.entry_id, w.variant_id, w.created_at AS added_at,
                cv.title AS wishlist_variant_title, cv.sku AS wishlist_variant_sku,
                e.id, e.locale, e.title, e.slug, e.values_json,
                pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json,
                (SELECT v.id FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_variant_id,
                (SELECT v.image_media_id FROM commerce_variants v WHERE v.entry_id = e.id AND v.image_media_id IS NOT NULL ORDER BY v.is_default DESC, v.position ASC LIMIT 1) AS variant_thumb,
                (SELECT COUNT(*) FROM commerce_variants v WHERE v.entry_id = e.id) AS variant_count
           FROM commerce_wishlists w
           JOIN content_entries e ON e.id = w.entry_id
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
           LEFT JOIN commerce_variants cv ON cv.id = w.variant_id AND cv.entry_id = e.id
          WHERE w.customer_id = ?
            AND e.content_type_key = 'product'
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL
          ORDER BY w.created_at DESC, w.id DESC",
    )
    .bind(customer_id)
    .fetch_all(&mut *conn)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let entry_ids: Vec<i64> = rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("entry_id").ok())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let url_map = resolve_product_urls_in_conn(conn, &entry_ids).await;
    let candidates = collect_summary_row_media_candidates(&rows);
    let media_map = load_active_media_map_in_conn(conn, &candidates).await?;
    let policy = load_commerce_public_policy_in_conn(conn).await?;

    let mut summaries = Vec::with_capacity(rows.len());
    let mut meta_rows = Vec::with_capacity(rows.len());
    for r in &rows {
        summaries.push(map_product_summary_row(
            r,
            &url_map,
            &media_map,
            &policy,
            false,
            &settings.currency,
        )?);
        meta_rows.push((
            r.try_get::<i64, _>("entry_id")?,
            r.try_get::<Option<i64>, _>("variant_id")?,
            r.try_get::<Option<String>, _>("wishlist_variant_title")?,
            r.try_get::<Option<String>, _>("wishlist_variant_sku")?,
            r.try_get::<String, _>("added_at")?,
        ));
    }

    let mut indices_by_locale: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, s) in summaries.iter().enumerate() {
        indices_by_locale
            .entry(s.locale.clone())
            .or_default()
            .push(idx);
    }
    for (loc, idxs) in indices_by_locale {
        let mut sub: Vec<ProductSummaryView> = idxs.iter().map(|&i| summaries[i].clone()).collect();
        enrich_product_summaries_in_conn(conn, &loc, &mut sub).await?;
        for (slot, enriched) in idxs.into_iter().zip(sub.into_iter()) {
            summaries[slot] = enriched;
        }
    }

    let mut out = Vec::with_capacity(summaries.len());
    for ((entry_id, variant_id, variant_title, sku, added_at), product) in
        meta_rows.into_iter().zip(summaries.into_iter())
    {
        out.push(WishlistItemView {
            entry_id,
            variant_id,
            variant_title,
            sku,
            product,
            added_at,
        });
    }
    Ok(out)
}

async fn resolve_wishlist_locale_in_conn(
    conn: &mut SqliteConnection,
    locale_opt: Option<&str>,
) -> ApiResult<String> {
    match locale_opt.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => crate::storage::settings::resolve_requested_locale_in_conn(conn, Some(l)).await,
        None => crate::storage::settings::get_default_locale_code_in_conn(conn).await,
    }
}

async fn prune_hidden_wishlist_items_in_tx(
    conn: &mut SqliteConnection,
    customer_id: i64,
) -> ApiResult<()> {
    sqlx::query(
        "DELETE FROM commerce_wishlists
          WHERE customer_id = ?
            AND NOT EXISTS (
                SELECT 1
                  FROM content_entries e
                  JOIN commerce_product_meta pm ON pm.entry_id = e.id
                 WHERE e.id = commerce_wishlists.entry_id
                   AND e.content_type_key = 'product'
                   AND e.publication_status = 'published'
                   AND e.trashed_at IS NULL
            )",
    )
    .bind(customer_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn is_valid_published_wishlist_target(
    conn: &mut SqliteConnection,
    entry_id: i64,
    variant_id: Option<i64>,
) -> ApiResult<bool> {
    let prod_ok = sqlx::query_scalar::<_, i64>(
        "SELECT 1
           FROM content_entries e
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
          WHERE e.id = ?
            AND e.content_type_key = 'product'
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL
          LIMIT 1",
    )
    .bind(entry_id)
    .fetch_optional(&mut *conn)
    .await?
    .is_some();
    if !prod_ok {
        return Ok(false);
    }
    if let Some(vid) = variant_id {
        let var_ok = sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM commerce_variants WHERE id = ? AND entry_id = ? LIMIT 1",
        )
        .bind(vid)
        .bind(entry_id)
        .fetch_optional(&mut *conn)
        .await?
        .is_some();
        return Ok(var_ok);
    }
    Ok(true)
}

pub async fn list_customer_wishlist(
    db: &SqlitePool,
    customer_id: i64,
    locale_opt: Option<&str>,
) -> ApiResult<Vec<WishlistItemView>> {
    let mut conn = db.acquire().await?;
    let resolved_locale = resolve_wishlist_locale_in_conn(&mut conn, locale_opt).await?;
    list_customer_wishlist_in_conn(&mut conn, customer_id, &resolved_locale).await
}

pub async fn add_customer_wishlist_item(
    db: &SqlitePool,
    customer_id: i64,
    entry_id: i64,
    variant_id: Option<i64>,
    locale_opt: Option<&str>,
) -> ApiResult<(bool, Vec<WishlistItemView>)> {
    if entry_id <= 0 || variant_id.is_some_and(|v| v <= 0) {
        return Err(ApiError::unprocessable(
            "invalid_wishlist_item: ID sản phẩm hoặc biến thể không hợp lệ.",
        ));
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let resolved_locale = resolve_wishlist_locale_in_conn(&mut tx, locale_opt).await?;
    if !is_valid_published_wishlist_target(&mut tx, entry_id, variant_id).await? {
        return Err(ApiError::not_found(
            "product_not_found: Không tìm thấy sản phẩm đang xuất bản.",
        ));
    }
    prune_hidden_wishlist_items_in_tx(&mut tx, customer_id).await?;

    let exists = sqlx::query_scalar::<_, i64>(
        "SELECT 1
           FROM commerce_wishlists
          WHERE customer_id = ? AND entry_id = ? AND COALESCE(variant_id, 0) = COALESCE(?, 0)
          LIMIT 1",
    )
    .bind(customer_id)
    .bind(entry_id)
    .bind(variant_id)
    .fetch_optional(&mut *tx)
    .await?
    .is_some();

    let added = if exists {
        false
    } else {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM commerce_wishlists WHERE customer_id = ?")
                .bind(customer_id)
                .fetch_one(&mut *tx)
                .await?;
        if count >= MAX_WISHLIST_ITEMS as i64 {
            return Err(ApiError::unprocessable(
                "wishlist_limit_exceeded: Danh sách yêu thích tối đa 100 sản phẩm.",
            ));
        }
        sqlx::query(
            "INSERT INTO commerce_wishlists (customer_id, entry_id, variant_id) VALUES (?, ?, ?)",
        )
        .bind(customer_id)
        .bind(entry_id)
        .bind(variant_id)
        .execute(&mut *tx)
        .await?;
        true
    };

    let items = list_customer_wishlist_in_conn(&mut tx, customer_id, &resolved_locale).await?;
    tx.commit().await?;
    Ok((added, items))
}

pub async fn remove_customer_wishlist_item(
    db: &SqlitePool,
    customer_id: i64,
    entry_id: i64,
    variant_id: Option<i64>,
    locale_opt: Option<&str>,
) -> ApiResult<(bool, Vec<WishlistItemView>)> {
    if entry_id <= 0 || variant_id.is_some_and(|v| v <= 0) {
        return Err(ApiError::unprocessable(
            "invalid_wishlist_item: ID sản phẩm hoặc biến thể không hợp lệ.",
        ));
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let resolved_locale = resolve_wishlist_locale_in_conn(&mut tx, locale_opt).await?;
    let res = if let Some(vid) = variant_id {
        sqlx::query(
            "DELETE FROM commerce_wishlists WHERE customer_id = ? AND entry_id = ? AND variant_id = ?",
        )
        .bind(customer_id)
        .bind(entry_id)
        .bind(vid)
        .execute(&mut *tx)
        .await?
    } else {
        sqlx::query("DELETE FROM commerce_wishlists WHERE customer_id = ? AND entry_id = ?")
            .bind(customer_id)
            .bind(entry_id)
            .execute(&mut *tx)
            .await?
    };
    let removed = res.rows_affected() > 0;
    let items = list_customer_wishlist_in_conn(&mut tx, customer_id, &resolved_locale).await?;
    tx.commit().await?;
    Ok((removed, items))
}

pub async fn merge_customer_wishlist(
    db: &SqlitePool,
    customer_id: i64,
    items: &[WishlistWriteInput],
    locale_opt: Option<&str>,
) -> ApiResult<(usize, usize, Vec<WishlistItemView>)> {
    if items.len() > MAX_WISHLIST_ITEMS {
        return Err(ApiError::unprocessable(
            "wishlist_merge_too_many: Tối đa 100 sản phẩm mỗi lần đồng bộ danh sách yêu thích.",
        ));
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let resolved_locale = resolve_wishlist_locale_in_conn(&mut tx, locale_opt).await?;
    prune_hidden_wishlist_items_in_tx(&mut tx, customer_id).await?;

    let mut active_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM commerce_wishlists WHERE customer_id = ?")
            .bind(customer_id)
            .fetch_one(&mut *tx)
            .await?;

    let mut merged_count: usize = 0;
    let mut skipped_count: usize = 0;

    for item in items {
        if item.entry_id <= 0 || item.variant_id.is_some_and(|v| v <= 0) {
            skipped_count += 1;
            continue;
        }
        if !is_valid_published_wishlist_target(&mut tx, item.entry_id, item.variant_id).await? {
            skipped_count += 1;
            continue;
        }
        let dup = sqlx::query_scalar::<_, i64>(
            "SELECT 1
               FROM commerce_wishlists
              WHERE customer_id = ? AND entry_id = ? AND COALESCE(variant_id, 0) = COALESCE(?, 0)
              LIMIT 1",
        )
        .bind(customer_id)
        .bind(item.entry_id)
        .bind(item.variant_id)
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if dup || active_count >= MAX_WISHLIST_ITEMS as i64 {
            skipped_count += 1;
            continue;
        }
        sqlx::query(
            "INSERT INTO commerce_wishlists (customer_id, entry_id, variant_id) VALUES (?, ?, ?)",
        )
        .bind(customer_id)
        .bind(item.entry_id)
        .bind(item.variant_id)
        .execute(&mut *tx)
        .await?;
        active_count += 1;
        merged_count += 1;
    }

    let list = list_customer_wishlist_in_conn(&mut tx, customer_id, &resolved_locale).await?;
    tx.commit().await?;
    Ok((merged_count, skipped_count, list))
}
