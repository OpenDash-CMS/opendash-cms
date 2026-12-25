use std::collections::{BTreeSet, HashMap, HashSet};

use opendash_core::commerce::CurrencyConfig;
use opendash_core::import::{
    CommerceParsedCatalog, CommercePreflightCounts, CommercePreflightReport,
    CommercePreflightSampleItem, ImportConflictMode, ImportExecutionSummary, ImportWarningItem,
    ImportWarningSeverity, ImportedCommerceTerm, MAX_PREFLIGHT_SAMPLE_ITEMS,
    MAX_SOURCE_SCOPE_BYTES, fit_slug_with_suffix, normalize_kebab_slug, normalize_term_name,
    push_commerce_warning,
};
use sqlx::{SqliteConnection, SqlitePool, Transaction};

use crate::error::{ApiError, ApiResult};
use crate::operations::SiteCoordinator;
use crate::storage::settings::{
    get_commerce_settings_in_conn, is_commerce_enabled_in_conn, list_enabled_locales_in_conn,
};
use crate::storage::taxonomy::MAX_CATEGORY_DEPTH;

use super::push_warn;
use super::source_map::{SourceMapTarget, load_scope_source_map_in_conn, upsert_source_map_in_tx};
use super::wxr_write::verify_import_actor_and_locale_in_conn;
use super::{
    ERR_COMMERCE_DISABLED, ERR_LOCALE_UNAVAILABLE, ERR_STAGED_QUOTA_EXCEEDED,
    MAX_STAGED_IMPORT_JOBS, STALE_STAGED_HOURS, ScopeSourceMap, compact_bounded_scope,
};

pub async fn is_commerce_import_ready_in_conn(conn: &mut SqliteConnection) -> ApiResult<bool> {
    if !is_commerce_enabled_in_conn(&mut *conn).await? {
        return Ok(false);
    }
    let active: i64 = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM content_types
             WHERE key = 'product'
               AND provider_status = 'active'
               AND declaration_state = 'declared'
        )",
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(active != 0)
}

pub async fn load_commerce_runtime_state(db: &SqlitePool) -> ApiResult<(bool, CurrencyConfig)> {
    let mut conn = db.acquire().await?;
    let enabled = is_commerce_import_ready_in_conn(&mut conn).await?;
    let (settings, _) = get_commerce_settings_in_conn(&mut conn).await?;
    Ok((enabled, settings.currency))
}

/// Shared eligibility check run BEFORE streaming an import upload.
/// Verifies locale (+ Commerce enabled when `require_commerce`), then prunes stale `staged` rows.
pub async fn check_import_preflight_eligibility(
    db: &SqlitePool,
    coordinator_opt: Option<&SiteCoordinator>,
    target_locale: &str,
    require_commerce: bool,
) -> ApiResult<Vec<String>> {
    {
        let mut conn = db.acquire().await?;
        let enabled_locales = list_enabled_locales_in_conn(&mut conn).await?;
        if !enabled_locales.iter().any(|l| l.code == target_locale) {
            return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
        }
        if require_commerce && !is_commerce_import_ready_in_conn(&mut conn).await? {
            return Err(ApiError::conflict(ERR_COMMERCE_DISABLED));
        }
    }

    let _lease = match coordinator_opt {
        Some(coord) => Some(coord.admit_mutation()?),
        None => None,
    };

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let stale_window = format!("-{STALE_STAGED_HOURS} hours");
    let stale_paths: Vec<String> = sqlx::query_scalar(
        "SELECT staged_rel_path
           FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)
            AND staged_rel_path IS NOT NULL",
    )
    .bind(&stale_window)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)",
    )
    .bind(&stale_window)
    .execute(&mut *tx)
    .await?;
    let staged_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM data_import_jobs WHERE state = 'staged'")
            .fetch_one(&mut *tx)
            .await?;
    if staged_count >= MAX_STAGED_IMPORT_JOBS {
        return Err(ApiError::too_many_requests(ERR_STAGED_QUOTA_EXCEEDED));
    }
    tx.commit().await?;
    Ok(stale_paths)
}

pub fn resolve_commerce_source_scope(explicit_scope: Option<&str>) -> String {
    let resolved = explicit_scope
        .and_then(compact_bounded_scope)
        .unwrap_or_else(|| "default".to_owned());
    if resolved.len() <= MAX_SOURCE_SCOPE_BYTES {
        resolved
    } else {
        "default".to_owned()
    }
}

pub async fn load_global_sku_owner_map_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT sku, entry_id FROM commerce_variants WHERE sku IS NOT NULL")
            .fetch_all(&mut *conn)
            .await?;
    Ok(rows.into_iter().collect())
}

pub async fn analyze_commerce_preflight(
    conn: &mut SqliteConnection,
    source_kind: &str,
    parsed: &CommerceParsedCatalog,
    currency: &CurrencyConfig,
    target_locale: &str,
    explicit_scope: Option<&str>,
) -> ApiResult<CommercePreflightReport> {
    let enabled_locales = list_enabled_locales_in_conn(&mut *conn).await?;
    if !enabled_locales.iter().any(|l| l.code == target_locale) {
        return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
    }
    if !is_commerce_import_ready_in_conn(&mut *conn).await? {
        return Err(ApiError::conflict(ERR_COMMERCE_DISABLED));
    }

    let resolved_source_scope = resolve_commerce_source_scope(explicit_scope);
    let source_map = load_scope_source_map_in_conn(
        &mut *conn,
        source_kind,
        &resolved_source_scope,
        target_locale,
    )
    .await?;

    let existing_products: Vec<(String, i64, bool)> = sqlx::query_as(
        "SELECT slug, id, trashed_at IS NOT NULL
           FROM content_entries
          WHERE locale = ? AND content_type_key = 'product'",
    )
    .bind(target_locale)
    .fetch_all(&mut *conn)
    .await?;
    let mut slug_lookup: HashMap<String, (i64, bool)> =
        HashMap::with_capacity(existing_products.len());
    let mut id_trashed: HashMap<i64, bool> = HashMap::with_capacity(existing_products.len());
    for (slug, id, is_trashed) in existing_products {
        id_trashed.insert(id, is_trashed);
        slug_lookup.insert(slug, (id, is_trashed));
    }

    let db_skus = load_global_sku_owner_map_in_conn(&mut *conn).await?;
    let mut file_skus: HashMap<String, String> = HashMap::new();
    let mut unique_images: BTreeSet<String> = BTreeSet::new();

    let mut counts = CommercePreflightCounts {
        products: parsed.products.len(),
        categories: parsed.categories.len(),
        tags: parsed.tags.len(),
        ..CommercePreflightCounts::default()
    };

    let mut warnings: Vec<ImportWarningItem> = parsed.warnings.clone();
    let mut total_warnings = parsed.total_warnings;
    let mut sample_items = Vec::with_capacity(MAX_PREFLIGHT_SAMPLE_ITEMS);

    for prod in &parsed.products {
        match prod.product_kind {
            opendash_core::commerce::ProductKind::Simple => counts.simple_products += 1,
            opendash_core::commerce::ProductKind::Variable => counts.variable_products += 1,
        }
        counts.variants += prod.variants.len();

        if let Some(ref c) = prod.cover_image_url {
            unique_images.insert(c.clone());
        }
        for g in &prod.gallery_image_urls {
            unique_images.insert(g.clone());
        }
        for img in opendash_core::import::extract_candidate_image_urls(&prod.description_html, None)
        {
            unique_images.insert(img);
        }

        let mapped_entry_id = source_map.entries.get(&prod.external_id).copied();
        let slug = normalize_kebab_slug(&prod.raw_slug, &prod.title, "p-", 64);
        let action = if let Some(eid) = mapped_entry_id {
            if let Some(&is_trashed) = id_trashed.get(&eid) {
                counts.existing_mapped_products += 1;
                if is_trashed {
                    counts.trashed_slug_collisions += 1;
                    "skip_trashed"
                } else {
                    "update_mapped"
                }
            } else {
                "create"
            }
        } else if let Some(&(_, is_trashed)) = slug_lookup.get(&slug) {
            if is_trashed {
                counts.trashed_slug_collisions += 1;
                "suffix_trashed_slug"
            } else {
                counts.slug_collisions += 1;
                "collision_unmapped"
            }
        } else {
            "create"
        };

        for v in &prod.variants {
            if let Some(ref img) = v.image_url {
                unique_images.insert(img.clone());
            }
            if let Some(ref sku) = v.sku {
                let mut collided = false;
                if let Some(prev_prod) = file_skus.get(sku) {
                    if prev_prod != &prod.external_id {
                        collided = true;
                    }
                } else {
                    file_skus.insert(sku.clone(), prod.external_id.clone());
                }
                if !collided
                    && let Some(&db_entry_id) = db_skus.get(sku)
                    && Some(db_entry_id) != mapped_entry_id
                {
                    collided = true;
                }
                if collided {
                    counts.sku_collisions += 1;
                }
            }
        }

        if sample_items.len() < MAX_PREFLIGHT_SAMPLE_ITEMS {
            let price_min_minor = prod
                .variants
                .iter()
                .map(|v| v.price_minor)
                .min()
                .unwrap_or(0);
            sample_items.push(CommercePreflightSampleItem {
                external_id: prod.external_id.clone(),
                title: prod.title.clone(),
                slug,
                product_kind: prod.product_kind,
                variants_count: prod.variants.len(),
                price_min_minor,
                primary_sku: prod.variants.first().and_then(|v| v.sku.clone()),
                status: prod.raw_status.clone(),
                action: action.to_owned(),
            });
        }
    }

    counts.images = unique_images.len();
    if counts.sku_collisions > 0 {
        push_commerce_warning(
            &mut warnings,
            &mut total_warnings,
            "sku_collisions_detected",
            opendash_core::import::ImportWarningSeverity::Warning,
            None,
            format!(
                "Detected {} SKU collision(s); conflicting SKUs will be cleared on secondary variants during import.",
                counts.sku_collisions
            ),
        );
    }

    Ok(CommercePreflightReport {
        resolved_source_scope,
        target_locale: target_locale.to_owned(),
        currency: currency.clone(),
        counts,
        sample_items,
        warnings,
        total_warnings,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_commerce_terms_chunk_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    actor_user_id: Option<i64>,
    conflict_mode: ImportConflictMode,
    terms: &[ImportedCommerceTerm],
    secondary_roots: &HashSet<String>,
    source_map: &mut ScopeSourceMap,
    term_ext_to_id: &mut HashMap<String, i64>,
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> ApiResult<()> {
    verify_import_actor_and_locale_in_conn(&mut *tx, actor_user_id, target_locale).await?;
    if !is_commerce_import_ready_in_conn(&mut *tx).await? {
        return Err(ApiError::conflict(ERR_COMMERCE_DISABLED));
    }

    let existing: Vec<(i64, String, String, Option<i64>, String)> = sqlx::query_as(
        "SELECT id, kind, slug, parent_id, name
           FROM taxonomy_terms
          WHERE locale = ? AND kind IN ('product_cat', 'product_tag')",
    )
    .bind(target_locale)
    .fetch_all(&mut **tx)
    .await?;

    let mut by_id: HashMap<i64, (String, String, Option<i64>, String)> = HashMap::new();
    let mut slug_to_id: HashMap<(String, String), i64> = HashMap::new();
    let mut cat_parents: HashMap<i64, Option<i64>> = HashMap::new();
    for (id, kind, slug, parent_id, name) in existing {
        slug_to_id.insert((kind.clone(), slug.clone()), id);
        if kind == "product_cat" {
            cat_parents.insert(id, parent_id);
        }
        by_id.insert(id, (kind, slug, parent_id, name));
    }

    for term in terms {
        let is_cat = term.taxonomy == "product_cat";
        let (clean_name, _) = normalize_term_name(&term.name, &term.external_id);
        let base_slug = normalize_kebab_slug(&term.slug_hint, &clean_name, "t-", 64);

        let mut expected_parent_id = if is_cat {
            term.parent_external_id.as_deref().and_then(|pe| {
                term_ext_to_id
                    .get(pe)
                    .copied()
                    .or_else(|| source_map.terms.get(pe).copied())
            })
        } else {
            None
        };
        if let Some(pid) = expected_parent_id
            && ancestor_depth(&cat_parents, pid) >= MAX_CATEGORY_DEPTH
        {
            push_warn(
                warnings,
                warnings_total,
                "term_depth_clamped",
                ImportWarningSeverity::Warning,
                Some(&term.external_id),
                format!("Category depth exceeded {MAX_CATEGORY_DEPTH}; placed at root."),
            );
            expected_parent_id = None;
        }

        let mapped_id = source_map
            .terms
            .get(&term.external_id)
            .copied()
            .filter(|id| by_id.get(id).is_some_and(|r| r.0 == term.taxonomy));

        let reused_id = if mapped_id.is_some() {
            mapped_id
        } else {
            by_id.iter().find_map(|(&id, (k, sl, pid, nm))| {
                (k == &term.taxonomy
                    && (!is_cat || *pid == expected_parent_id)
                    && (sl == &base_slug || nm.eq_ignore_ascii_case(&clean_name)))
                .then_some(id)
            })
        };

        if let Some(tid) = reused_id {
            if conflict_mode == ImportConflictMode::Upsert {
                sqlx::query(
                    "UPDATE taxonomy_terms SET name = ?, version = version + 1 WHERE id = ?",
                )
                .bind(&clean_name)
                .bind(tid)
                .execute(&mut **tx)
                .await?;
            }
            upsert_source_map_in_tx(
                &mut **tx,
                source_kind,
                source_scope,
                target_locale,
                &term.external_id,
                SourceMapTarget::Term(tid),
                None,
                job_id,
            )
            .await?;
            source_map.terms.insert(term.external_id.clone(), tid);
            term_ext_to_id.insert(term.external_id.clone(), tid);
            summary.terms_reused += 1;
            continue;
        }

        let unique_slug =
            alloc_unique_term_slug(&base_slug, &term.taxonomy, secondary_roots, &slug_to_id);
        if unique_slug != base_slug {
            push_warn(
                warnings,
                warnings_total,
                "term_slug_suffixed",
                ImportWarningSeverity::Info,
                Some(&term.external_id),
                format!("Term slug '{base_slug}' adjusted to '{unique_slug}' to avoid collision."),
            );
        }
        let group_id = crate::storage::settings::generate_translation_group_id("tg");
        let new_id = sqlx::query(
            "INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug, parent_id, featured_image_media_id, description, sort_order)
             VALUES (?, ?, ?, ?, ?, ?, NULL, '', 0)",
        )
        .bind(&term.taxonomy)
        .bind(target_locale)
        .bind(&group_id)
        .bind(&clean_name)
        .bind(&unique_slug)
        .bind(expected_parent_id)
        .execute(&mut **tx)
        .await?
        .last_insert_rowid();

        slug_to_id.insert((term.taxonomy.clone(), unique_slug.clone()), new_id);
        if is_cat {
            cat_parents.insert(new_id, expected_parent_id);
        }
        by_id.insert(
            new_id,
            (
                term.taxonomy.clone(),
                unique_slug,
                expected_parent_id,
                clean_name,
            ),
        );
        upsert_source_map_in_tx(
            &mut **tx,
            source_kind,
            source_scope,
            target_locale,
            &term.external_id,
            SourceMapTarget::Term(new_id),
            Some(job_id),
            job_id,
        )
        .await?;
        source_map.terms.insert(term.external_id.clone(), new_id);
        term_ext_to_id.insert(term.external_id.clone(), new_id);
        summary.terms_created += 1;
    }
    Ok(())
}

fn ancestor_depth(parent_map: &HashMap<i64, Option<i64>>, cand_parent: i64) -> i64 {
    let (mut visited, mut cur, mut depth) = (HashSet::new(), Some(cand_parent), 0i64);
    while let Some(id) = cur {
        if !visited.insert(id) || depth >= MAX_CATEGORY_DEPTH {
            return MAX_CATEGORY_DEPTH;
        }
        depth += 1;
        cur = parent_map.get(&id).copied().flatten();
    }
    depth
}

fn alloc_unique_term_slug(
    base_slug: &str,
    tax: &str,
    secondary_roots: &HashSet<String>,
    existing: &HashMap<(String, String), i64>,
) -> String {
    for n in 1usize..=500 {
        let cand = if n == 1 {
            base_slug.to_owned()
        } else {
            fit_slug_with_suffix(base_slug, n, 64)
        };
        if !crate::seo::is_reserved_system_root(&cand)
            && cand != "posts"
            && !secondary_roots.contains(&cand)
            && !existing.contains_key(&(tax.to_owned(), cand.clone()))
        {
            return cand;
        }
    }
    fit_slug_with_suffix(base_slug, 9999, 64)
}
