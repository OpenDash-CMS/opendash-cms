use std::collections::{HashMap, HashSet};

use opendash_core::content::TaxonomySettings;
use opendash_core::import::{
    ImportConflictMode, ImportExecutionSummary, ImportWarningItem, ImportWarningSeverity,
    WxrTermRecord, fit_slug_with_suffix, normalize_kebab_slug, normalize_term_name,
};
use sqlx::{SqliteConnection, Transaction};

use crate::error::ApiResult;
use crate::storage::taxonomy::MAX_CATEGORY_DEPTH;

use super::push_warn;
use super::source_map::{
    ScopeSourceMap, SourceMapTarget, term_external_id, upsert_source_map_in_tx,
};
use super::wxr_write::verify_import_actor_and_locale_in_conn;

#[derive(Debug, Default)]
pub struct TermResolutionCache {
    pub ext_to_id: HashMap<String, i64>,
    pub slug_to_id: HashMap<(String, String), i64>,
}

pub(crate) struct TaxonomyRuleInfo {
    pub(crate) settings: TaxonomySettings,
}

pub(crate) async fn load_taxonomy_rules_in_tx(
    conn: &mut SqliteConnection,
    keys: &[&str],
) -> ApiResult<HashMap<String, TaxonomyRuleInfo>> {
    let keys_json = serde_json::to_string(keys)?;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT key, settings_json
           FROM taxonomy_definitions
          WHERE key IN (SELECT value FROM json_each(?))
            AND provider_status = 'active'
            AND declaration_state = 'declared'",
    )
    .bind(keys_json)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(k, s)| {
            (
                k,
                TaxonomyRuleInfo {
                    settings: serde_json::from_str(&s).unwrap_or_default(),
                },
            )
        })
        .collect())
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_wxr_terms_chunk_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_scope: &str,
    target_locale: &str,
    actor_user_id: Option<i64>,
    conflict_mode: ImportConflictMode,
    chunk: &[WxrTermRecord],
    secondary_roots: &HashSet<String>,
    source_map: &mut ScopeSourceMap,
    term_cache: &mut TermResolutionCache,
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> ApiResult<()> {
    verify_import_actor_and_locale_in_conn(&mut *tx, actor_user_id, target_locale).await?;
    let tax_defs = load_taxonomy_rules_in_tx(&mut *tx, &["category", "post_tag"]).await?;

    let existing_rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id, kind, slug
           FROM taxonomy_terms
          WHERE locale = ? AND kind IN ('category', 'post_tag')",
    )
    .bind(target_locale)
    .fetch_all(&mut **tx)
    .await?;

    let mut active_by_id: HashMap<i64, String> = HashMap::with_capacity(existing_rows.len());
    let mut slug_to_id: HashMap<(String, String), i64> =
        HashMap::with_capacity(existing_rows.len());
    for (id, kind, slug) in existing_rows {
        active_by_id.insert(id, kind.clone());
        slug_to_id.insert((kind, slug), id);
    }

    for term in chunk {
        if !tax_defs.contains_key(&term.taxonomy) {
            continue;
        }
        let ext_id = term_external_id(&term.taxonomy, &term.external_id, &term.raw_slug);
        let (name, _) = normalize_term_name(&term.name, &term.external_id);
        let desc: String = term
            .description
            .chars()
            .filter(|&c| c == '\n' || !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(500)
            .collect();
        let base_slug = normalize_kebab_slug(&term.raw_slug, &name, "t-", 64);

        let reused_id = if let Some(&mapped_id) = source_map.terms.get(&ext_id)
            && active_by_id
                .get(&mapped_id)
                .is_some_and(|k| k == &term.taxonomy)
        {
            Some(mapped_id)
        } else {
            slug_to_id
                .get(&(term.taxonomy.clone(), base_slug.clone()))
                .copied()
        };

        if let Some(tid) = reused_id {
            if conflict_mode == ImportConflictMode::Upsert {
                sqlx::query(
                    "UPDATE taxonomy_terms
                        SET name = ?, description = ?, version = version + 1
                      WHERE id = ?",
                )
                .bind(&name)
                .bind(&desc)
                .bind(tid)
                .execute(&mut **tx)
                .await?;
            }
            upsert_source_map_in_tx(
                &mut *tx,
                "wordpress_wxr",
                source_scope,
                target_locale,
                &ext_id,
                SourceMapTarget::Term(tid),
                None,
                job_id,
            )
            .await?;
            source_map.terms.insert(ext_id.clone(), tid);
            record_term_cache(term_cache, &term.taxonomy, &term.raw_slug, &ext_id, tid);
            summary.terms_reused += 1;
            continue;
        }

        let unique_slug =
            allocate_unique_term_slug(&base_slug, &term.taxonomy, secondary_roots, &slug_to_id);
        if unique_slug != base_slug {
            push_warn(
                warnings,
                warnings_total,
                "term_slug_suffixed",
                ImportWarningSeverity::Info,
                Some(&ext_id),
                format!("Term slug '{base_slug}' adjusted to '{unique_slug}' to avoid collision."),
            );
        }

        let group_id = crate::storage::settings::generate_translation_group_id("tg");
        let new_id = sqlx::query(
            "INSERT INTO taxonomy_terms (
                kind, locale, translation_group_id, name, slug,
                parent_id, featured_image_media_id, description, sort_order
             ) VALUES (?, ?, ?, ?, ?, NULL, NULL, ?, 0)",
        )
        .bind(&term.taxonomy)
        .bind(target_locale)
        .bind(&group_id)
        .bind(&name)
        .bind(&unique_slug)
        .bind(&desc)
        .execute(&mut **tx)
        .await?
        .last_insert_rowid();

        slug_to_id.insert((term.taxonomy.clone(), unique_slug), new_id);
        active_by_id.insert(new_id, term.taxonomy.clone());
        upsert_source_map_in_tx(
            &mut *tx,
            "wordpress_wxr",
            source_scope,
            target_locale,
            &ext_id,
            SourceMapTarget::Term(new_id),
            Some(job_id),
            job_id,
        )
        .await?;
        source_map.terms.insert(ext_id.clone(), new_id);
        record_term_cache(term_cache, &term.taxonomy, &term.raw_slug, &ext_id, new_id);
        summary.terms_created += 1;
    }

    Ok(())
}

pub async fn resolve_wxr_term_parents_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    target_locale: &str,
    terms: &[WxrTermRecord],
    conflict_mode: ImportConflictMode,
    term_cache: &TermResolutionCache,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> ApiResult<()> {
    let rows: Vec<(i64, Option<i64>, String)> = sqlx::query_as(
        "SELECT id, parent_id, slug
           FROM taxonomy_terms
          WHERE kind = 'category' AND locale = ?",
    )
    .bind(target_locale)
    .fetch_all(&mut **tx)
    .await?;

    let mut parent_map: HashMap<i64, Option<i64>> = HashMap::with_capacity(rows.len());
    let mut slug_map: HashMap<String, i64> = HashMap::with_capacity(rows.len());
    for (id, pid, slug) in rows {
        parent_map.insert(id, pid);
        slug_map.insert(slug, id);
    }

    for term in terms {
        if term.taxonomy != "category" {
            continue;
        }
        let Some(ref raw_parent) = term.parent_slug else {
            continue;
        };
        let ext_id = term_external_id(&term.taxonomy, &term.external_id, &term.raw_slug);
        let Some(&term_id) = term_cache.ext_to_id.get(&ext_id) else {
            continue;
        };
        if conflict_mode == ImportConflictMode::Skip
            && parent_map.get(&term_id).is_some_and(Option::is_some)
        {
            continue;
        }
        let parent_slug = normalize_kebab_slug(raw_parent, raw_parent, "t-", 64);
        let Some(&cand_parent_id) = term_cache
            .slug_to_id
            .get(&("category".to_owned(), parent_slug.clone()))
            .or_else(|| slug_map.get(&parent_slug))
        else {
            continue;
        };

        if let Some(depth_from_root) = ancestor_depth_safe(&parent_map, term_id, cand_parent_id)
            && depth_from_root + subtree_height_in_map(&parent_map, term_id) <= MAX_CATEGORY_DEPTH
        {
            sqlx::query("UPDATE taxonomy_terms SET parent_id = ? WHERE id = ?")
                .bind(cand_parent_id)
                .bind(term_id)
                .execute(&mut **tx)
                .await?;
            parent_map.insert(term_id, Some(cand_parent_id));
            continue;
        }
        push_warn(
            warnings,
            warnings_total,
            "term_depth_clamped",
            ImportWarningSeverity::Warning,
            Some(&ext_id),
            format!(
                "Category '{parent_slug}' exceeded max depth ({MAX_CATEGORY_DEPTH}) or created a cycle; attached at root."
            ),
        );
    }
    Ok(())
}

fn record_term_cache(
    cache: &mut TermResolutionCache,
    tax: &str,
    raw_slug: &str,
    ext_id: &str,
    term_id: i64,
) {
    cache.ext_to_id.insert(ext_id.to_owned(), term_id);
    if !raw_slug.trim().is_empty() {
        cache
            .slug_to_id
            .insert((tax.to_owned(), raw_slug.trim().to_owned()), term_id);
    }
}

fn allocate_unique_term_slug(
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

fn ancestor_depth_safe(
    parent_map: &HashMap<i64, Option<i64>>,
    target_id: i64,
    cand_parent_id: i64,
) -> Option<i64> {
    if cand_parent_id == target_id {
        return None;
    }
    let mut visited = HashSet::new();
    visited.insert(target_id);
    let mut cur = Some(cand_parent_id);
    let mut depth = 0i64;
    while let Some(id) = cur {
        if !visited.insert(id) || depth >= MAX_CATEGORY_DEPTH {
            return None;
        }
        depth += 1;
        cur = parent_map.get(&id).copied().flatten();
    }
    Some(depth)
}

fn subtree_height_in_map(parent_map: &HashMap<i64, Option<i64>>, root_id: i64) -> i64 {
    let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
    for (&id, &pid_opt) in parent_map {
        if let Some(pid) = pid_opt {
            children.entry(pid).or_default().push(id);
        }
    }
    let mut stack = vec![(root_id, 1i64)];
    let mut seen = HashSet::new();
    let mut max_h = 1i64;
    while let Some((node, h)) = stack.pop() {
        if !seen.insert(node) {
            continue;
        }
        max_h = max_h.max(h);
        if let Some(kids) = children.get(&node) {
            for &k in kids {
                stack.push((k, h + 1));
            }
        }
    }
    max_h
}
