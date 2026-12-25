use std::collections::{BTreeMap, HashMap, HashSet};

use opendash_core::commerce::{ProductCommerceInput, ProductKind, VariantInput};
use opendash_core::content::EffectiveContentSchema;
use opendash_core::import::{
    CommerceRunOptions, ImportConflictMode, ImportExecutionSummary, ImportWarningItem,
    ImportWarningSeverity, ImportedProductRecord, normalize_entry_title, normalize_kebab_slug,
};
use serde_json::Value;
use sqlx::Transaction;

use crate::config::RuntimeConfigV1;
use crate::error::{ApiError, ApiResult};
use crate::storage::commerce::products::{
    get_product_commerce_in_conn, upsert_product_commerce_in_tx,
};

use super::commerce_preflight::is_commerce_import_ready_in_conn;
use super::rollback_commerce::variant_is_protected_in_conn;
use super::source_map::{ScopeSourceMap, SourceMapTarget, upsert_source_map_in_tx};
use super::wxr_entry_meta::{allocate_unique_entry_slug_in_tx, load_existing_entry_row_in_tx};
use super::wxr_write::verify_import_actor_and_locale_in_conn;
use super::{ERR_COMMERCE_DISABLED, push_warn};

#[derive(Debug, Clone)]
pub struct PreparedCommerceProduct<'a> {
    pub product: &'a ImportedProductRecord,
    pub rewritten_body_html: String,
    pub cover_media_id: Option<String>,
    pub gallery_media_ids: Vec<String>,
    pub variant_media_ids: Vec<Option<String>>,
    pub term_ids: Vec<i64>,
    pub primary_category_term_id: Option<i64>,
}

#[derive(Default)]
struct ProductSavepointDelta {
    entry_id: i64,
    entry_created: bool,
    entry_updated: bool,
    entry_skipped: bool,
    variants_upserted: usize,
    variant_maps: Vec<(String, i64, bool)>,
    sku_updates: Vec<(String, i64)>,
    warns: Vec<(&'static str, ImportWarningSeverity, Option<String>, String)>,
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_commerce_product_chunk_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    actor_user_id: Option<i64>,
    runtime_cfg: &RuntimeConfigV1,
    safe_mode: bool,
    options: &CommerceRunOptions,
    prepared: &[PreparedCommerceProduct<'_>],
    source_map: &mut ScopeSourceMap,
    sku_owner_map: &mut HashMap<String, i64>,
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> ApiResult<()> {
    verify_import_actor_and_locale_in_conn(&mut *tx, actor_user_id, target_locale).await?;
    if !is_commerce_import_ready_in_conn(&mut *tx).await? {
        return Err(ApiError::conflict(ERR_COMMERCE_DISABLED));
    }
    let Some(schema) =
        crate::storage::content::load_effective_content_schema_in_tx(&mut *tx, "product").await?
    else {
        return Err(ApiError::conflict(ERR_COMMERCE_DISABLED));
    };

    let actor_label = if let Some(uid) = actor_user_id {
        sqlx::query_scalar::<_, String>("SELECT username FROM users WHERE id = ?")
            .bind(uid)
            .fetch_optional(&mut **tx)
            .await?
            .unwrap_or_else(|| "data_import".to_owned())
    } else {
        "data_import".to_owned()
    };
    let allow_unfiltered = crate::storage::entries::resolve_caller_unfiltered_html_in_conn(
        &mut **tx,
        &runtime_cfg.portable,
        safe_mode,
        crate::auth::Role::Admin,
    )
    .await;

    let mut any_committed = false;
    for (idx, item) in prepared.iter().enumerate() {
        let sp = format!("sp_prod_{idx}");
        sqlx::query(sqlx::AssertSqlSafe(format!("SAVEPOINT {sp}")))
            .execute(&mut **tx)
            .await?;
        let res = write_single_product_in_savepoint(
            tx,
            job_id,
            source_kind,
            source_scope,
            target_locale,
            actor_user_id,
            &actor_label,
            allow_unfiltered,
            &schema,
            options,
            item,
            source_map,
            sku_owner_map,
        )
        .await;

        match res {
            Ok(delta) => {
                sqlx::query(sqlx::AssertSqlSafe(format!("RELEASE SAVEPOINT {sp}")))
                    .execute(&mut **tx)
                    .await?;
                if delta.entry_created {
                    summary.entries_created += 1;
                    source_map
                        .entries
                        .insert(item.product.external_id.clone(), delta.entry_id);
                } else if delta.entry_updated {
                    summary.entries_updated += 1;
                    source_map
                        .entries
                        .insert(item.product.external_id.clone(), delta.entry_id);
                } else if delta.entry_skipped {
                    summary.entries_skipped += 1;
                }
                summary.variants_upserted += delta.variants_upserted;
                any_committed |= delta.entry_created || delta.entry_updated;
                for (vext, vid, _) in delta.variant_maps {
                    source_map.variants.insert(vext, vid);
                }
                for (sku, owner_eid) in delta.sku_updates {
                    sku_owner_map.insert(sku, owner_eid);
                }
                for (code, sev, ext, msg) in delta.warns {
                    push_warn(warnings, warnings_total, code, sev, ext.as_deref(), msg);
                }
            }
            Err(err) => {
                let _ = sqlx::query(sqlx::AssertSqlSafe(format!("ROLLBACK TO SAVEPOINT {sp}")))
                    .execute(&mut **tx)
                    .await;
                let _ = sqlx::query(sqlx::AssertSqlSafe(format!("RELEASE SAVEPOINT {sp}")))
                    .execute(&mut **tx)
                    .await;
                push_warn(
                    warnings,
                    warnings_total,
                    "product_write_failed",
                    ImportWarningSeverity::Warning,
                    Some(&item.product.external_id),
                    format!("Rolled back product '{}': {}", item.product.title, err.1),
                );
            }
        }
    }

    if any_committed {
        crate::storage::permalinks::sync_claims_in_tx(&mut **tx).await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn write_single_product_in_savepoint(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    actor_user_id: Option<i64>,
    actor_label: &str,
    allow_unfiltered: bool,
    schema: &EffectiveContentSchema,
    options: &CommerceRunOptions,
    item: &PreparedCommerceProduct<'_>,
    source_map: &ScopeSourceMap,
    sku_owner_map: &HashMap<String, i64>,
) -> ApiResult<ProductSavepointDelta> {
    let mut delta = ProductSavepointDelta::default();
    let p = item.product;
    let (title, _) = normalize_entry_title(&p.title, &p.external_id);
    let desired_status = if options.force_draft || p.raw_status != "published" {
        "draft"
    } else {
        "published"
    };

    let active_cover_id = match item.cover_media_id.as_deref() {
        Some(mid)
            if crate::storage::media_refs::ensure_media_active_in_tx(&mut **tx, mid)
                .await
                .is_ok() =>
        {
            Some(mid.to_owned())
        }
        _ => None,
    };

    let existing_mapped = match source_map.entries.get(&p.external_id).copied() {
        Some(eid) => load_existing_entry_row_in_tx(&mut **tx, eid).await?,
        None => None,
    };

    let entry_id = if let Some(existing) = existing_mapped {
        if existing.trashed {
            delta.entry_skipped = true;
            delta.warns.push((
                "mapped_entry_in_trash_skipped",
                ImportWarningSeverity::Warning,
                Some(p.external_id.clone()),
                "Mapped product is currently in Trash and was skipped.".to_owned(),
            ));
            return Ok(delta);
        }
        if options.conflict_mode == ImportConflictMode::Skip {
            delta.entry_skipped = true;
            return Ok(delta);
        }
        crate::storage::revisions::capture_baseline_if_missing_in_tx(&mut **tx, existing.id)
            .await?;
        crate::storage::revisions::clear_all_entry_autosaves_in_tx(&mut **tx, existing.id).await?;

        if existing.content_mode != "builder" {
            let prev_values: BTreeMap<String, Value> =
                serde_json::from_str(&existing.values_json).unwrap_or_default();
            let prev_body = prev_values
                .get("body")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let mut next_values = prev_values.clone();
            apply_product_values(&mut next_values, schema, item, active_cover_id.as_deref());
            crate::storage::entries::sanitize_disallowed_entry_values(
                schema,
                &mut next_values,
                Some(&prev_values),
                allow_unfiltered,
                None,
            );
            let values_json = serde_json::to_string(&next_values)?;
            sqlx::query(
                "UPDATE content_entries
                    SET title = ?, values_json = ?, publication_status = ?,
                        published_at = CASE WHEN ? = 'published' THEN COALESCE(published_at, datetime('now')) ELSE published_at END,
                        primary_category_term_id = ?, version = version + 1, updated_at = datetime('now')
                  WHERE id = ?",
            )
            .bind(&title).bind(&values_json).bind(desired_status).bind(desired_status)
            .bind(item.primary_category_term_id).bind(existing.id)
            .execute(&mut **tx).await?;
            sync_product_refs(tx, existing.id, schema, &next_values, prev_body.as_deref()).await?;
        }
        delta.entry_updated = true;
        existing.id
    } else {
        let base_slug = normalize_kebab_slug(&p.raw_slug, &title, "p-", 64);
        let active_collision: i64 = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM content_entries WHERE content_type_key = 'product' AND locale = ? AND slug = ? AND trashed_at IS NULL)",
        )
        .bind(target_locale).bind(&base_slug).fetch_one(&mut **tx).await?;
        if active_collision != 0 && options.conflict_mode == ImportConflictMode::Skip {
            delta.entry_skipped = true;
            delta.warns.push(("entry_slug_conflict_skipped", ImportWarningSeverity::Warning, Some(p.external_id.clone()), format!("Skipped unmapped product because slug '{base_slug}' already exists in '{target_locale}'.")));
            return Ok(delta);
        }
        let resolved_slug = allocate_unique_entry_slug_in_tx(
            &mut **tx,
            "product",
            target_locale,
            &base_slug,
            &item.term_ids,
            item.primary_category_term_id,
        )
        .await?;
        if resolved_slug != base_slug {
            delta.warns.push((
                "entry_slug_suffixed",
                ImportWarningSeverity::Info,
                Some(p.external_id.clone()),
                format!(
                    "Product slug '{base_slug}' adjusted to '{resolved_slug}' to avoid collision."
                ),
            ));
        }
        let mut next_values = BTreeMap::new();
        apply_product_values(&mut next_values, schema, item, active_cover_id.as_deref());
        crate::storage::entries::sanitize_disallowed_entry_values(
            schema,
            &mut next_values,
            None,
            allow_unfiltered,
            None,
        );
        let values_json = serde_json::to_string(&next_values)?;
        let group_id = crate::storage::settings::generate_translation_group_id("eg");
        let new_id = sqlx::query(
            "INSERT INTO content_entries (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, content_mode, primary_category_term_id, parent_id, menu_order, author_user_id)
             VALUES ('product', ?, ?, ?, ?, ?, 'draft', 'editor', ?, NULL, 0, ?)",
        )
        .bind(target_locale).bind(&group_id).bind(&resolved_slug).bind(&title).bind(&values_json)
        .bind(item.primary_category_term_id).bind(actor_user_id)
        .execute(&mut **tx).await?.last_insert_rowid();

        if desired_status == "published" {
            sqlx::query("UPDATE content_entries SET publication_status = 'published', published_at = COALESCE(published_at, datetime('now')) WHERE id = ? AND publication_status = 'draft'")
                .bind(new_id).execute(&mut **tx).await?;
        }
        sync_product_refs(tx, new_id, schema, &next_values, None).await?;
        delta.entry_created = true;
        new_id
    };

    delta.entry_id = entry_id;
    let mut keep_terms = sqlx::query_scalar::<_, i64>(
        "SELECT et.term_id FROM entry_terms et JOIN taxonomy_terms t ON t.id = et.term_id WHERE et.entry_id = ? AND t.kind NOT IN ('product_cat', 'product_tag')",
    ).bind(entry_id).fetch_all(&mut **tx).await?;
    for &tid in &item.term_ids {
        if !keep_terms.contains(&tid) {
            keep_terms.push(tid);
        }
    }
    crate::storage::entries::replace_term_ids(tx, entry_id, &keep_terms).await?;

    sync_product_commerce_in_savepoint(
        tx,
        job_id,
        source_kind,
        source_scope,
        target_locale,
        actor_label,
        entry_id,
        options,
        item,
        source_map,
        sku_owner_map,
        &mut delta,
    )
    .await?;

    upsert_source_map_in_tx(
        &mut **tx,
        source_kind,
        source_scope,
        target_locale,
        &p.external_id,
        SourceMapTarget::Entry(entry_id),
        delta.entry_created.then_some(job_id),
        job_id,
    )
    .await?;
    crate::storage::revisions::capture_import_revisions_in_conn(&mut **tx, &[entry_id]).await?;
    crate::storage::search::sync_entry_search_index_in_conn(&mut **tx, entry_id).await?;
    Ok(delta)
}

#[allow(clippy::too_many_arguments)]
async fn sync_product_commerce_in_savepoint(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    actor_label: &str,
    entry_id: i64,
    options: &CommerceRunOptions,
    item: &PreparedCommerceProduct<'_>,
    source_map: &ScopeSourceMap,
    sku_owner_map: &HashMap<String, i64>,
    delta: &mut ProductSavepointDelta,
) -> ApiResult<()> {
    let p = item.product;
    let has_axes: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM commerce_attribute_axes WHERE entry_id = ?)",
    )
    .bind(entry_id)
    .fetch_one(&mut **tx)
    .await?;
    if has_axes != 0 {
        let old = get_product_commerce_in_conn(&mut **tx, entry_id).await?;
        let ok = old.is_some_and(|o| {
            o.options.len() == p.options.len()
                && o.options
                    .iter()
                    .zip(&p.options)
                    .all(|(a, b)| a.name == b.name)
                && o.variants.len() == p.variants.len()
        });
        if !ok {
            delta.warns.push(("product_has_attribute_axes", ImportWarningSeverity::Warning, Some(p.external_id.clone()), "Skipped variant/option update because product uses global Commerce attribute axes.".to_owned()));
            return Ok(());
        }
    }

    #[allow(clippy::type_complexity)]
    let existing_vars: Vec<(i64, Option<String>, Option<String>, Option<String>, Option<String>, bool, i64)> = sqlx::query_as(
        "SELECT id, sku, option1, option2, option3, track_inventory != 0, stock_qty FROM commerce_variants WHERE entry_id = ?",
    ).bind(entry_id).fetch_all(&mut **tx).await?;

    let mut used_ids: HashSet<i64> = HashSet::new();
    let mut matched_ids: Vec<Option<i64>> = vec![None; p.variants.len()];
    let mut prev_stock_by_id: HashMap<i64, (bool, i64)> = HashMap::new();
    for ev in &existing_vars {
        prev_stock_by_id.insert(ev.0, (ev.5, ev.6));
    }

    for (i, iv) in p.variants.iter().enumerate() {
        let mut pick = source_map
            .variants
            .get(&iv.external_id)
            .copied()
            .filter(|id| existing_vars.iter().any(|ev| ev.0 == *id));
        if pick.is_none()
            && let Some(ref sku) = iv.sku
        {
            pick = existing_vars
                .iter()
                .find(|ev| ev.1.as_deref() == Some(sku.as_str()))
                .map(|ev| ev.0);
        }
        if pick.is_none()
            && p.product_kind == ProductKind::Simple
            && existing_vars.len() == 1
            && existing_vars[0].2.is_none()
        {
            pick = Some(existing_vars[0].0);
        }
        if pick.is_none() && p.product_kind == ProductKind::Variable {
            pick = existing_vars
                .iter()
                .find(|ev| ev.2 == iv.option1 && ev.3 == iv.option2 && ev.4 == iv.option3)
                .map(|ev| ev.0);
        }
        if let Some(vid) = pick.filter(|id| used_ids.insert(*id)) {
            matched_ids[i] = Some(vid);
        }
    }

    let keep_ids: HashSet<i64> = matched_ids.iter().flatten().copied().collect();
    for ev in &existing_vars {
        if !keep_ids.contains(&ev.0) && variant_is_protected_in_conn(&mut **tx, ev.0).await? {
            delta.warns.push(("product_variant_protected_skipped", ImportWarningSeverity::Warning, Some(p.external_id.clone()), format!("Skipped commerce variant update because omitted variant #{} is referenced by orders, Flash Sales, reservations, or digital files.", ev.0)));
            return Ok(());
        }
    }

    let mut seen_local_skus: HashSet<String> = HashSet::new();
    let mut need_sku_preclear = false;
    let mut var_inputs = Vec::with_capacity(p.variants.len());
    for (i, iv) in p.variants.iter().enumerate() {
        let vid = matched_ids[i];
        let mut final_sku = iv.sku.clone();
        if let Some(ref sku) = final_sku {
            let cross_owner = sku_owner_map
                .get(sku)
                .copied()
                .is_some_and(|oe| oe != entry_id);
            if cross_owner || !seen_local_skus.insert(sku.clone()) {
                delta.warns.push((
                    "sku_collision_cleared",
                    ImportWarningSeverity::Warning,
                    Some(iv.external_id.clone()),
                    format!("Cleared colliding SKU '{sku}' on secondary variant."),
                ));
                final_sku = None;
            }
        }
        if let (Some(id), Some(nsku)) = (vid, &final_sku)
            && existing_vars.iter().any(|ev| {
                ev.0 != id && keep_ids.contains(&ev.0) && ev.1.as_deref() == Some(nsku.as_str())
            })
        {
            need_sku_preclear = true;
        }
        let (track_inventory, stock_qty) = if !options.update_inventory
            && let Some((pt, pq)) = vid.and_then(|id| prev_stock_by_id.get(&id).copied())
        {
            (pt, pq)
        } else {
            (iv.track_inventory, iv.stock_qty)
        };
        if let Some(ref sku) = final_sku {
            delta.sku_updates.push((sku.clone(), entry_id));
        }
        var_inputs.push(VariantInput {
            id: vid,
            sku: final_sku,
            title: iv.title.clone(),
            option1: iv.option1.clone(),
            option2: iv.option2.clone(),
            option3: iv.option3.clone(),
            price_minor: iv.price_minor,
            compare_at_minor: iv.compare_at_minor,
            cost_minor: iv.cost_minor,
            track_inventory,
            stock_qty,
            weight_grams: iv.weight_grams,
            image_media_id: item.variant_media_ids.get(i).cloned().flatten(),
            is_default: iv.is_default,
        });
    }

    if need_sku_preclear {
        sqlx::query("UPDATE commerce_variants SET sku = NULL WHERE entry_id = ?")
            .bind(entry_id)
            .execute(&mut **tx)
            .await?;
    }

    let commerce_input = ProductCommerceInput {
        attributes: None,
        axes: None,
        variant_attributes: None,
        expected_commerce_version: None,
        product_kind: p.product_kind,
        gallery_media_ids: item.gallery_media_ids.clone(),
        taxable: p.taxable,
        requires_shipping: p.requires_shipping,
        weight_grams: p.weight_grams,
        options: p.options.clone(),
        variants: var_inputs,
    };
    let saved = upsert_product_commerce_in_tx(
        &mut **tx,
        entry_id,
        &commerce_input,
        None,
        Some(actor_label),
    )
    .await?;
    delta.variants_upserted = saved.variants.len();

    for (i, iv) in p.variants.iter().enumerate() {
        let matched_saved = if p.product_kind == ProductKind::Simple {
            saved.variants.first()
        } else {
            saved.variants.iter().find(|sv| {
                sv.option1 == iv.option1 && sv.option2 == iv.option2 && sv.option3 == iv.option3
            })
        };
        if let Some(sv) = matched_saved {
            let created_flag = matched_ids[i].is_none();
            upsert_source_map_in_tx(
                &mut **tx,
                source_kind,
                source_scope,
                target_locale,
                &iv.external_id,
                SourceMapTarget::Variant(sv.id),
                created_flag.then_some(job_id),
                job_id,
            )
            .await?;
            delta
                .variant_maps
                .push((iv.external_id.clone(), sv.id, created_flag));
        }
    }
    Ok(())
}

async fn sync_product_refs(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    entry_id: i64,
    schema: &EffectiveContentSchema,
    values: &BTreeMap<String, Value>,
    prev_body: Option<&str>,
) -> ApiResult<()> {
    crate::storage::entries::sync_entry_body_refs_in_conn(
        &mut **tx,
        entry_id,
        schema,
        values,
        prev_body,
        opendash_core::content::FieldRole::Admin,
        true,
    )
    .await?;
    crate::storage::entries::sync_entry_field_media_refs_in_conn(
        &mut **tx, entry_id, schema, values,
    )
    .await
}

fn apply_product_values(
    values: &mut BTreeMap<String, Value>,
    schema: &EffectiveContentSchema,
    item: &PreparedCommerceProduct<'_>,
    cover_media_id: Option<&str>,
) {
    if schema.effective_fields.contains_key("body") {
        values.insert(
            "body".to_owned(),
            Value::String(item.rewritten_body_html.clone()),
        );
    }
    if schema.effective_fields.contains_key("excerpt") {
        if item.product.excerpt.is_empty() {
            values.remove("excerpt");
        } else {
            values.insert(
                "excerpt".to_owned(),
                Value::String(item.product.excerpt.clone()),
            );
        }
    }
    if let Some(mid) = cover_media_id
        && schema.effective_fields.contains_key("featured_image")
    {
        values.insert("featured_image".to_owned(), Value::String(mid.to_owned()));
    }
}
