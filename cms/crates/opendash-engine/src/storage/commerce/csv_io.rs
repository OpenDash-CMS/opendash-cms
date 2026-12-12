use std::collections::{BTreeMap, BTreeSet};

use opendash_core::commerce::{
    CommerceCsvImportMode, CommerceCsvImportReport, CommerceCsvImportRequest, CommerceCsvRowError,
    PRODUCT_CSV_HEADERS, format_csv_row, parse_products_csv,
};
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

use super::upsert_product_commerce_in_tx;

const EXPORT_BATCH_SIZE: i64 = 64;
const MAX_EXPORT_ROWS: i64 = 10_000;

async fn load_product_term_slugs(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<(String, String)> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT tt.kind, tt.slug
           FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id
          WHERE et.entry_id = ? AND tt.kind IN ('product_cat', 'product_tag')
          ORDER BY tt.slug ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;
    let cats: Vec<String> = rows
        .iter()
        .filter(|(k, _)| k == "product_cat")
        .map(|(_, s)| s.clone())
        .collect();
    let tags: Vec<String> = rows
        .iter()
        .filter(|(k, _)| k == "product_tag")
        .map(|(_, s)| s.clone())
        .collect();
    Ok((cats.join("|"), tags.join("|")))
}

pub async fn export_products_csv(db: &SqlitePool) -> ApiResult<String> {
    let mut headers: Vec<String> = PRODUCT_CSV_HEADERS.iter().map(|s| s.to_string()).collect();
    let keys:Vec<String>=sqlx::query_scalar("SELECT 'attr.'||code FROM commerce_attributes WHERE id IN (SELECT attr_id FROM commerce_product_attributes) UNION SELECT 'axis.'||axis FROM commerce_attribute_axes UNION SELECT 'variant.'||code FROM commerce_attributes WHERE id IN (SELECT attr_id FROM commerce_variant_attributes) ORDER BY 1").fetch_all(db).await?;
    if !keys.is_empty() {
        headers.extend(keys.iter().cloned());
        headers.push("expected_commerce_version".into());
    }
    let mut out = format!("\u{FEFF}{}\r\n", headers.join(","));
    let mut last_id = 0_i64;
    let mut exported = 0_i64;
    loop {
        if exported >= MAX_EXPORT_ROWS {
            break;
        }
        let batch_limit = EXPORT_BATCH_SIZE.min(MAX_EXPORT_ROWS - exported);
        let mut conn = db.acquire().await?;
        let entries = sqlx::query(
            "SELECT e.id, e.slug, e.locale, e.title, e.publication_status, e.values_json,
                    COALESCE(pm.product_kind, 'simple') AS product_kind,
                    COALESCE(pm.requires_shipping, 1) AS requires_shipping,
                    COALESCE(pm.taxable, 1) AS taxable,
                    COALESCE(pm.weight_grams, 0) AS weight_grams, COALESCE(pm.version,0) AS record_version
               FROM content_entries e
               LEFT JOIN commerce_product_meta pm ON pm.entry_id = e.id
              WHERE e.content_type_key = 'product' AND e.trashed_at IS NULL AND e.id > ?
              ORDER BY e.id ASC LIMIT ?",
        )
        .bind(last_id)
        .bind(batch_limit)
        .fetch_all(&mut *conn)
        .await?;
        if entries.is_empty() {
            break;
        }
        for er in entries {
            let eid: i64 = er.try_get("id")?;
            last_id = eid;
            exported += 1;
            let vals_raw: String = er.try_get("values_json")?;
            let excerpt = serde_json::from_str::<Value>(&vals_raw)
                .ok()
                .and_then(|v| v.get("excerpt").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            let (cats, tags) = load_product_term_slugs(&mut conn, eid).await?;
            let opt_names: BTreeMap<i64, String> = sqlx::query_as::<_, (i64, String)>(
                "SELECT position, name FROM commerce_product_options WHERE entry_id = ? ORDER BY position ASC",
            )
            .bind(eid)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .collect();
            let variants = sqlx::query(
                "SELECT sku, title, option1, option2, option3, price_minor, compare_at_minor,
                        cost_minor, track_inventory, stock_qty, weight_grams, is_default
                   FROM commerce_variants WHERE entry_id = ? ORDER BY position ASC, id ASC",
            )
            .bind(eid)
            .fetch_all(&mut *conn)
            .await?;
            let slug: String = er.try_get("slug")?;
            let locale: String = er.try_get("locale")?;
            let title: String = er.try_get("title")?;
            let status: String = er.try_get("publication_status")?;
            let kind: String = er.try_get("product_kind")?;
            let req_ship = er.try_get::<i64, _>("requires_shipping")? != 0;
            let taxable = er.try_get::<i64, _>("taxable")? != 0;
            let meta_w: i64 = er.try_get("weight_grams")?;

            let links = if keys.is_empty() {
                Value::Null
            } else {
                super::attributes::assignments(&mut conn, eid).await?
            };
            let row = |cells: &[String]| {
                let mut fields = cells.to_vec();
                for key in &keys {
                    let value = if let Some(code) = key.strip_prefix("attr.") {
                        links["attributes"][code]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("|")
                    } else if let Some(axis) = key.strip_prefix("axis.") {
                        links["axes"][axis].as_str().unwrap_or_default().to_string()
                    } else {
                        links["variant_attributes"][cells[17].as_str()]
                            [key.trim_start_matches("variant.")]
                        .as_str()
                        .unwrap_or_default()
                        .to_string()
                    };
                    fields.push(value);
                }
                if !keys.is_empty() {
                    fields.push(er.get::<i64, _>("record_version").to_string());
                }
                format_csv_row(&fields)
            };
            if variants.is_empty() {
                out.push_str(&row(&[
                    slug,
                    locale,
                    title,
                    status,
                    excerpt,
                    cats,
                    tags,
                    kind,
                    req_ship.to_string(),
                    taxable.to_string(),
                    meta_w.to_string(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    "Default".to_owned(),
                    "0".to_owned(),
                    String::new(),
                    String::new(),
                    "true".to_owned(),
                    "0".to_owned(),
                    "true".to_owned(),
                ]));
                out.push_str("\r\n");
            } else {
                for (vi, vr) in variants.iter().enumerate() {
                    let vw: i64 = vr.try_get("weight_grams")?;
                    out.push_str(&row(&[
                        slug.clone(),
                        locale.clone(),
                        if vi == 0 {
                            title.clone()
                        } else {
                            String::new()
                        },
                        if vi == 0 {
                            status.clone()
                        } else {
                            String::new()
                        },
                        if vi == 0 {
                            excerpt.clone()
                        } else {
                            String::new()
                        },
                        if vi == 0 { cats.clone() } else { String::new() },
                        if vi == 0 { tags.clone() } else { String::new() },
                        if vi == 0 { kind.clone() } else { String::new() },
                        if vi == 0 {
                            req_ship.to_string()
                        } else {
                            String::new()
                        },
                        if vi == 0 {
                            taxable.to_string()
                        } else {
                            String::new()
                        },
                        (if vw > 0 { vw } else { meta_w }).to_string(),
                        opt_names.get(&0).cloned().unwrap_or_default(),
                        vr.try_get::<Option<String>, _>("option1")?
                            .unwrap_or_default(),
                        opt_names.get(&1).cloned().unwrap_or_default(),
                        vr.try_get::<Option<String>, _>("option2")?
                            .unwrap_or_default(),
                        opt_names.get(&2).cloned().unwrap_or_default(),
                        vr.try_get::<Option<String>, _>("option3")?
                            .unwrap_or_default(),
                        vr.try_get::<Option<String>, _>("sku")?.unwrap_or_default(),
                        vr.try_get("title")?,
                        vr.try_get::<i64, _>("price_minor")?.to_string(),
                        vr.try_get::<Option<i64>, _>("compare_at_minor")?
                            .map(|v| v.to_string())
                            .unwrap_or_default(),
                        vr.try_get::<Option<i64>, _>("cost_minor")?
                            .map(|v| v.to_string())
                            .unwrap_or_default(),
                        (vr.try_get::<i64, _>("track_inventory")? != 0).to_string(),
                        vr.try_get::<i64, _>("stock_qty")?.to_string(),
                        (vr.try_get::<i64, _>("is_default")? != 0).to_string(),
                    ]));
                    out.push_str("\r\n");
                }
            }
        }
    }
    Ok(out)
}

pub async fn export_orders_csv(db: &SqlitePool) -> ApiResult<String> {
    let mut out = String::from(
        "\u{FEFF}order_number,locale,created_at,customer_name,customer_phone,customer_email,payment_method,payment_status,fulfillment_status,currency_code,subtotal_minor,discount_minor,shipping_minor,tax_minor,total_minor,tracking_number\r\n",
    );
    let mut last_id = 0_i64;
    let mut exported = 0_i64;
    loop {
        if exported >= MAX_EXPORT_ROWS {
            break;
        }
        let batch_limit = EXPORT_BATCH_SIZE.min(MAX_EXPORT_ROWS - exported);
        let mut conn = db.acquire().await?;
        let rows = sqlx::query(
            "SELECT id, order_number, locale, created_at, customer_name, customer_phone, customer_email,
                    payment_method, payment_status, fulfillment_status, currency_code,
                    subtotal_minor, discount_minor, shipping_minor, tax_minor, total_minor, tracking_number
               FROM commerce_orders WHERE id > ? ORDER BY id ASC LIMIT ?",
        )
        .bind(last_id)
        .bind(batch_limit)
        .fetch_all(&mut *conn)
        .await?;
        if rows.is_empty() {
            break;
        }
        for r in rows {
            last_id = r.try_get("id")?;
            exported += 1;
            out.push_str(&format_csv_row(&[
                r.try_get("order_number")?,
                r.try_get("locale")?,
                r.try_get("created_at")?,
                r.try_get("customer_name")?,
                r.try_get("customer_phone")?,
                r.try_get::<Option<String>, _>("customer_email")?
                    .unwrap_or_default(),
                r.try_get("payment_method")?,
                r.try_get("payment_status")?,
                r.try_get("fulfillment_status")?,
                r.try_get("currency_code")?,
                r.try_get::<i64, _>("subtotal_minor")?.to_string(),
                r.try_get::<i64, _>("discount_minor")?.to_string(),
                r.try_get::<i64, _>("shipping_minor")?.to_string(),
                r.try_get::<i64, _>("tax_minor")?.to_string(),
                r.try_get::<i64, _>("total_minor")?.to_string(),
                r.try_get::<Option<String>, _>("tracking_number")?
                    .unwrap_or_default(),
            ]));
            out.push_str("\r\n");
        }
    }
    Ok(out)
}

async fn ensure_term_id_in_tx(
    conn: &mut SqliteConnection,
    kind: &str,
    locale: &str,
    slug: &str,
) -> ApiResult<i64> {
    if let Some(id) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM taxonomy_terms WHERE kind = ? AND locale = ? AND slug = ? LIMIT 1",
    )
    .bind(kind)
    .bind(locale)
    .bind(slug)
    .fetch_optional(&mut *conn)
    .await?
    {
        return Ok(id);
    }
    let tg = format!("csv-{kind}-{slug}");
    let new_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug, description)
         VALUES (?, ?, ?, ?, ?, '') RETURNING id",
    )
    .bind(kind)
    .bind(locale)
    .bind(&tg)
    .bind(slug)
    .bind(slug)
    .fetch_one(&mut *conn)
    .await?;
    Ok(new_id)
}

pub async fn import_products_csv(
    db: &SqlitePool,
    actor: &SessionContext,
    req: CommerceCsvImportRequest,
) -> ApiResult<CommerceCsvImportReport> {
    let groups = match parse_products_csv(&req.csv_text) {
        Ok(g) => g,
        Err(errors) => {
            return Ok(CommerceCsvImportReport {
                ok: false,
                dry_run: req.dry_run,
                created_products: 0,
                updated_products: 0,
                upserted_variants: 0,
                errors,
            });
        }
    };

    let mut tx = crate::storage::entries::begin_entry_write(db, actor).await?;
    let mut created_products = 0usize;
    let mut updated_products = 0usize;
    let mut upserted_variants = 0usize;
    let mut errors = Vec::new();

    for mut g in groups {
        let existing_id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key = 'product' AND slug = ? AND locale = ? AND trashed_at IS NULL LIMIT 1",
        )
        .bind(&g.slug)
        .bind(&g.locale)
        .fetch_optional(&mut *tx)
        .await?;

        if existing_id.is_some()
            && (g.commerce.axes.is_some() || g.commerce.attributes.is_some())
            && g.commerce.expected_commerce_version.is_none()
        {
            errors.push(CommerceCsvRowError {
                row: g.first_row,
                column: Some("expected_commerce_version".into()),
                message: "Missing expected_commerce_version".into(),
            });
            continue;
        }
        if existing_id.is_some() && req.mode == CommerceCsvImportMode::CreateOnly {
            errors.push(CommerceCsvRowError {
                row: g.first_row,
                column: Some("slug".to_owned()),
                message: format!(
                    "Sản phẩm '{}:{}' đã tồn tại (mode = create_only).",
                    g.slug, g.locale
                ),
            });
            continue;
        }
        upserted_variants += g.commerce.variants.len();
        let fields_json = json!({ "excerpt": g.excerpt }).to_string();

        let entry_id = if let Some(eid) = existing_id {
            updated_products += 1;
            sqlx::query(
                "UPDATE content_entries
                    SET title = ?, values_json = ?, publication_status = ?,
                        published_at = CASE WHEN ? = 'published' AND published_at IS NULL THEN datetime('now') ELSE published_at END,
                        version = version + 1, updated_at = datetime('now')
                  WHERE id = ?",
            )
            .bind(&g.title)
            .bind(&fields_json)
            .bind(&g.status)
            .bind(&g.status)
            .bind(eid)
            .execute(&mut *tx)
            .await?;

            let sku_to_id: BTreeMap<String, i64> = sqlx::query_as::<_, (String, i64)>(
                "SELECT sku, id FROM commerce_variants WHERE entry_id = ? AND sku IS NOT NULL",
            )
            .bind(eid)
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
            for v in &mut g.commerce.variants {
                if v.id.is_none()
                    && let Some(ref sku) = v.sku
                {
                    v.id = sku_to_id.get(sku).copied();
                }
            }
            eid
        } else {
            created_products += 1;
            let tg = format!("csv-product-{}", g.slug);
            let new_id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO content_entries
                    (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, content_mode)
                 VALUES ('product', ?, ?, ?, ?, ?, 'draft', 'editor') RETURNING id",
            )
            .bind(&g.locale)
            .bind(&tg)
            .bind(&g.slug)
            .bind(&g.title)
            .bind(&fields_json)
            .fetch_one(&mut *tx)
            .await?;
            if g.status == "published" {
                sqlx::query(
                    "UPDATE content_entries SET publication_status = 'published', published_at = datetime('now') WHERE id = ?",
                )
                .bind(new_id)
                .execute(&mut *tx)
                .await?;
            }
            new_id
        };

        if !g.categories.is_empty() || !g.tags.is_empty() {
            let mut tids = BTreeSet::new();
            tids.extend(sqlx::query_scalar::<_, i64>("SELECT et.term_id FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=? AND t.kind NOT IN ('product_cat','product_tag')")
                .bind(entry_id).fetch_all(&mut *tx).await?);
            for s in &g.categories {
                tids.insert(ensure_term_id_in_tx(&mut tx, "product_cat", &g.locale, s).await?);
            }
            for s in &g.tags {
                tids.insert(ensure_term_id_in_tx(&mut tx, "product_tag", &g.locale, s).await?);
            }
            let tid_vec: Vec<i64> = tids.into_iter().collect();
            crate::storage::entries::replace_term_ids(&mut tx, entry_id, &tid_vec).await?;
        }
        if let Err(err) = upsert_product_commerce_in_tx(
            &mut *tx,
            entry_id,
            &g.commerce,
            None,
            Some(&actor.user.username),
        )
        .await
        {
            tx.rollback().await?;
            return Ok(CommerceCsvImportReport {
                ok: false,
                dry_run: req.dry_run,
                created_products: 0,
                updated_products: 0,
                upserted_variants: 0,
                errors: vec![CommerceCsvRowError {
                    row: g.first_row,
                    column: None,
                    message: err.1.into_owned(),
                }],
            });
        }
        crate::storage::search::sync_entry_search_index_in_conn(&mut *tx, entry_id).await?;
    }

    if !errors.is_empty() {
        tx.rollback().await?;
        return Ok(CommerceCsvImportReport {
            ok: false,
            dry_run: req.dry_run,
            created_products: 0,
            updated_products: 0,
            upserted_variants: 0,
            errors,
        });
    }
    if req.dry_run {
        tx.rollback().await?;
    } else {
        crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
        tx.commit().await?;
        crate::cache::SiteCacheEpoch::global().bump();
    }
    Ok(CommerceCsvImportReport {
        ok: true,
        dry_run: req.dry_run,
        created_products,
        updated_products,
        upserted_variants,
        errors,
    })
}
