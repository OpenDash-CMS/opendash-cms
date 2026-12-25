//! Bounded worker steps. No source writes, plugins, or long-lived writer leases.
use super::{
    sitemap_index::*,
    sitemap_index_budget::{
        sitemap_budget_connection, sitemap_budget_connection_with_signal, sitemap_write_error,
    },
    sitemap_index_candidates::*,
    sitemap_index_enumeration::*,
    sitemap_index_publish::*,
    sitemap_index_queue::*,
};
use crate::{
    config::RecoveryState,
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    operations::SiteCoordinator,
    storage::settings,
};
use opendash_core::hooks::HookEvent;
use sqlx::{Connection, SqlitePool};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Default)]
pub struct StagedExtSitemapBatch {
    pub policy_revision: i64,
    pub rows: Vec<PreparedIndexRow>,
}

fn alive(c: &SiteCoordinator, r: &RecoveryState, epoch: u64, deadline: Instant) -> bool {
    Instant::now() < deadline
        && !r.is_safe_mode()
        && c.current_maintenance_epoch() == epoch
        && !c.is_maintenance_active()
        && !*c.shutdown_rx().borrow()
}
async fn blocked_candidate(
    conn: &mut sqlx::SqliteConnection,
    key: &IndexRouteKey,
    claim: Option<&SitemapDirtyClaim>,
    reason: &str,
) -> ApiResult<PreparedIndexRow> {
    let own = match key.kind {
        1 => IndexScope::new("global_policy", ""),
        2 => IndexScope::new("entry", key.entity_key.clone()),
        3 => IndexScope::new("archive", group_key(&key.entity_key, &key.locale)),
        _ => IndexScope::new("term", key.entity_key.clone()),
    };
    let mut scopes = BTreeSet::from([own, IndexScope::new("global_policy", "")]);
    if let Some(c) = claim {
        scopes.insert(c.scope());
    }
    let dependencies = dependency_versions(conn, &scopes.into_iter().collect::<Vec<_>>()).await?;
    Ok(PreparedIndexRow {
        key: key.clone(),
        fragment: None,
        error: Some(reason.into()),
        path: None,
        label: None,
        group: None,
        dependencies,
    })
}
/// One chunk owns one lease; callers schedule fairness between base and dirty work.
pub async fn run_sitemap_index_chunk(
    db: &SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    prefer_base: bool,
) -> ApiResult<bool> {
    run_sitemap_index_chunk_with_hooks(db, coordinator, recovery, prefer_base, None, None).await
}

pub async fn run_sitemap_index_chunk_with_hooks(
    db: &SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    prefer_base: bool,
    hooks: Option<&HookDispatcher>,
    mut staged_ext: Option<&mut StagedExtSitemapBatch>,
) -> ApiResult<bool> {
    let mut failed_claim = None;
    let cancelled = Arc::new(AtomicBool::new(false));
    let result = run_chunk_inner(
        db,
        coordinator.clone(),
        recovery.clone(),
        prefer_base,
        &mut failed_claim,
        cancelled.clone(),
        hooks,
        staged_ext.as_deref_mut(),
    )
    .await;
    if result.as_ref().is_err_and(|error| {
        cancelled.load(Ordering::SeqCst)
            || matches!(
                error.1.as_ref(),
                "sitemap_writer_busy" | "sitemap_busy" | "sitemap_cancelled"
            )
    }) {
        return Ok(false);
    }
    // Inner connection, snapshot and lease have all been dropped before a
    // separate bounded receipt admission. Maintenance can refuse it entirely.
    if result.is_err() {
        let _ = record_sitemap_chunk_error(db, coordinator, recovery, failed_claim.as_ref()).await;
    }
    result
}

#[allow(clippy::too_many_arguments)]
async fn run_chunk_inner(
    db: &SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    prefer_base: bool,
    failed_claim: &mut Option<SitemapDirtyClaim>,
    cancelled: Arc<AtomicBool>,
    hooks: Option<&HookDispatcher>,
    staged_ext: Option<&mut StagedExtSitemapBatch>,
) -> ApiResult<bool> {
    if recovery.is_safe_mode() {
        return Ok(false);
    }
    let Ok(lease) = coordinator.admit_mutation() else {
        return Ok(false);
    };
    let epoch = lease.maintenance_epoch();
    let deadline = Instant::now() + Duration::from_secs(2);
    let c = coordinator.clone();
    let r = recovery.clone();
    let mut conn = sitemap_budget_connection_with_signal(
        db,
        deadline,
        move || alive(&c, &r, epoch, deadline),
        cancelled.clone(),
    )
    .await?;
    let mut read = conn.begin().await?;
    let state = sitemap_index_state(&mut read).await?;
    if state.format_version < INDEX_FORMAT {
        read.commit().await?;
        let mut tx = conn
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sitemap_write_error)?;
        reset_sitemap_index_in_conn(&mut tx).await?;
        if !alive(&coordinator, &recovery, epoch, deadline) {
            return Err(ApiError::service_unavailable("sitemap_cancelled"));
        }
        tx.commit().await?;
        return Ok(true);
    }
    if state.format_version != INDEX_FORMAT {
        return Err(ApiError::service_unavailable("sitemap_index_format"));
    }
    if state.phase == "unbuilt" {
        read.commit().await?;
        let mut tx = conn
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sitemap_write_error)?;
        let current = sitemap_index_state(&mut tx).await?;
        if current.phase == "unbuilt" && current.policy_revision == state.policy_revision {
            start_sitemap_enumeration(&mut tx, &current).await?;
        }
        if !alive(&coordinator, &recovery, epoch, deadline) {
            return Ok(false);
        }
        sqlx::query("UPDATE sitemap_index_state SET last_error_code=NULL WHERE id=1")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(true);
    }
    let mut claim = if !prefer_base || state.phase == "ready" {
        next_sitemap_dirty(&mut read).await?
    } else {
        None
    };
    *failed_claim = claim.clone();
    if claim
        .as_ref()
        .is_some_and(|c| c.scope_kind == "global_policy")
    {
        read.commit().await?;
        let mut tx = conn
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sitemap_write_error)?;
        if claim_matches(&mut tx, claim.as_ref().unwrap()).await? {
            sqlx::query("UPDATE sitemap_index_state SET phase='unbuilt',policy_revision=policy_revision+1 WHERE id=1").execute(&mut *tx).await?;
            acknowledge_scope(&mut tx, claim.as_ref().unwrap()).await?;
        }
        if !alive(&coordinator, &recovery, epoch, deadline) {
            return Ok(false);
        }
        sqlx::query("UPDATE sitemap_index_state SET last_error_code=NULL WHERE id=1")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(true);
    }
    let mut keys = if let Some(claim) = &claim {
        expand_sitemap_scope(&mut read, claim).await?
    } else if state.phase == "building" {
        enumerate_sitemap_keys(&mut read, &state).await?
    } else {
        Vec::new()
    };
    if keys.is_empty() {
        if claim.is_none() && state.phase == "ready" {
            return Ok(false);
        }
        if claim.is_none() && state.enum_kind >= 5 {
            let ext_offset = state
                .enum_cursor
                .strip_prefix("\"ext_")
                .and_then(|s| s.strip_suffix('"'))
                .and_then(|s| s.parse::<usize>().ok());
            if state.enum_cursor == "\"ext_fetch\"" {
                let pub_settings = settings::get_public_in_conn(&mut read).await?;
                let default_locale = settings::get_default_locale_code_in_conn(&mut read).await?;
                let enabled_locales: Vec<String> = sqlx::query_scalar(
                    "SELECT code FROM site_locales WHERE enabled = 1 AND deleted_at IS NULL AND (is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)",
                )
                .fetch_all(&mut *read)
                .await?;
                let deps =
                    dependency_versions(&mut read, &[IndexScope::new("global_policy", "")]).await?;
                let global_policy_rev = deps.first().map_or(0, |(_, r)| *r);
                read.commit().await?;
                drop(conn);
                drop(lease);

                let rows = if let (Some(h), Some(origin)) =
                    (hooks, pub_settings.public_origin.as_deref())
                {
                    h.dispatch_seo_sitemap_entries(
                        origin,
                        &default_locale,
                        &enabled_locales,
                        global_policy_rev,
                    )
                    .await
                } else {
                    Vec::new()
                };
                if let Some(batch) = staged_ext {
                    *batch = StagedExtSitemapBatch {
                        policy_revision: state.policy_revision,
                        rows,
                    };
                }
                let Ok(lease2) = coordinator.admit_mutation() else {
                    return Ok(false);
                };
                let epoch2 = lease2.maintenance_epoch();
                let deadline2 = Instant::now() + Duration::from_secs(2);
                let c2 = coordinator.clone();
                let r2 = recovery.clone();
                let mut conn2 = sitemap_budget_connection_with_signal(
                    db,
                    deadline2,
                    move || alive(&c2, &r2, epoch2, deadline2),
                    cancelled,
                )
                .await?;
                let mut tx2 = conn2
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(sitemap_write_error)?;
                let cur = sitemap_index_state(&mut tx2).await?;
                if cur.policy_revision == state.policy_revision
                    && cur.enum_cursor == "\"ext_fetch\""
                {
                    sqlx::query("UPDATE sitemap_index_state SET enum_cursor='\"ext_0\"' WHERE id=1 AND phase='building' AND enum_cursor='\"ext_fetch\"'")
                        .execute(&mut *tx2)
                        .await?;
                }
                if !alive(&coordinator, &recovery, epoch2, deadline2) {
                    return Ok(false);
                }
                tx2.commit().await?;
                return Ok(true);
            } else if let Some(offset) = ext_offset {
                read.commit().await?;
                let needs_refetch = staged_ext
                    .as_ref()
                    .is_none_or(|b| b.policy_revision != state.policy_revision);
                if needs_refetch {
                    let mut tx = conn
                        .begin_with("BEGIN IMMEDIATE")
                        .await
                        .map_err(sitemap_write_error)?;
                    if sitemap_index_state(&mut tx).await?.policy_revision == state.policy_revision
                    {
                        let next_sql = if hooks.is_some() {
                            "UPDATE sitemap_index_state SET enum_cursor='\"ext_fetch\"' WHERE id=1 AND phase='building'"
                        } else {
                            "UPDATE sitemap_index_state SET enum_cursor='null',phase='ready',last_completed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),last_error_code=NULL WHERE id=1 AND NOT EXISTS(SELECT 1 FROM sitemap_dirty WHERE revision<=cutoff_revision)"
                        };
                        sqlx::query(next_sql).execute(&mut *tx).await?;
                    }
                    tx.commit().await?;
                    return Ok(true);
                }
                let batch = staged_ext.unwrap();
                let end = (offset + 128).min(batch.rows.len());
                let slice = &batch.rows[offset..end];
                let mut tx = conn
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(sitemap_write_error)?;
                if sitemap_index_state(&mut tx).await?.policy_revision != state.policy_revision {
                    return Ok(true);
                }
                let expected: Vec<_> = slice
                    .iter()
                    .flat_map(|p| p.dependencies.iter().cloned())
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .collect();
                if !versions_match(&mut tx, &expected).await? {
                    return Ok(true);
                }
                let mut capacity_hit = false;
                for row in slice {
                    if !alive(&coordinator, &recovery, epoch, deadline) {
                        return Ok(false);
                    }
                    if let Some(ref cpath) = row.path {
                        let claimed: i64 = sqlx::query_scalar(
                            "SELECT EXISTS(SELECT 1 FROM permalink_route_claims WHERE path=?) OR EXISTS(SELECT 1 FROM sitemap_index_rows WHERE policy_revision=? AND locale=? AND canonical_path=?)",
                        )
                        .bind(cpath)
                        .bind(state.policy_revision)
                        .bind(&row.key.locale)
                        .bind(cpath)
                        .fetch_one(&mut *tx)
                        .await?;
                        if claimed != 0 {
                            continue;
                        }
                    }
                    publish_sitemap_row(&mut tx, state.policy_revision, row).await?;
                    let blocked_cap: Option<String> = sqlx::query_scalar(
                        "SELECT error_code FROM sitemap_index_rows WHERE route_kind=? AND entity_key=? AND locale=?",
                    )
                    .bind(row.key.kind)
                    .bind(&row.key.entity_key)
                    .bind(&row.key.locale)
                    .fetch_optional(&mut *tx)
                    .await?
                    .flatten();
                    if blocked_cap.as_deref() == Some("sitemap_capacity_exceeded") {
                        eprintln!("sitemap_capacity_exceeded: halting extension sitemap inserts");
                        capacity_hit = true;
                        break;
                    }
                }
                if capacity_hit || end >= batch.rows.len() {
                    batch.rows.clear();
                    sqlx::query("UPDATE sitemap_index_state SET enum_cursor='null',phase='ready',last_completed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),last_error_code=NULL WHERE id=1 AND NOT EXISTS(SELECT 1 FROM sitemap_dirty WHERE revision<=cutoff_revision)")
                        .execute(&mut *tx)
                        .await?;
                } else {
                    sqlx::query("UPDATE sitemap_index_state SET enum_cursor=? WHERE id=1 AND phase='building'")
                        .bind(format!("\"ext_{end}\""))
                        .execute(&mut *tx)
                        .await?;
                }
                if !alive(&coordinator, &recovery, epoch, deadline) {
                    return Ok(false);
                }
                tx.commit().await?;
                return Ok(true);
            }
            let old:Vec<(i64,String,String,i64)>=sqlx::query_as("SELECT route_kind,entity_key,locale,numeric_id FROM sitemap_index_rows WHERE policy_revision!=? LIMIT 128").bind(state.policy_revision).fetch_all(&mut *read).await?;
            keys = old
                .into_iter()
                .map(|(kind, entity_key, locale, numeric_id)| IndexRouteKey {
                    kind,
                    entity_key,
                    locale,
                    numeric_id,
                })
                .collect();
        }
        if keys.is_empty() {
            let enter_ext = if claim.is_none() && state.enum_kind >= 5 && !recovery.is_safe_mode() {
                if let Some(h) = hooks {
                    let pub_s = settings::get_public_in_conn(&mut read).await?;
                    pub_s.indexing_enabled
                        && pub_s
                            .public_origin
                            .as_deref()
                            .is_some_and(|o| !o.trim().is_empty())
                        && h.has_core_filter_subscribers(HookEvent::FilterSeoSitemapEntries)
                            .await
                } else {
                    false
                }
            } else {
                false
            };
            read.commit().await?;
            let mut tx = conn
                .begin_with("BEGIN IMMEDIATE")
                .await
                .map_err(sitemap_write_error)?;
            if sitemap_index_state(&mut tx).await?.policy_revision != state.policy_revision {
                return Ok(true);
            }
            if let Some(c) = &claim {
                acknowledge_scope(&mut tx, c).await?;
            } else if state.enum_kind < 5 {
                sqlx::query("UPDATE sitemap_index_state SET enum_kind=enum_kind+1,enum_cursor='null' WHERE id=1 AND phase='building' AND enum_kind=? AND enum_cursor=?").bind(state.enum_kind).bind(&state.enum_cursor).execute(&mut *tx).await?;
            } else if enter_ext {
                sqlx::query("UPDATE sitemap_index_state SET enum_cursor='\"ext_fetch\"' WHERE id=1 AND phase='building' AND enum_kind>=5 AND enum_cursor='null'").execute(&mut *tx).await?;
            } else {
                sqlx::query("UPDATE sitemap_index_state SET phase='ready',last_completed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),last_error_code=NULL WHERE id=1 AND NOT EXISTS(SELECT 1 FROM sitemap_dirty WHERE revision<=cutoff_revision)").execute(&mut *tx).await?;
            }
            if !alive(&coordinator, &recovery, epoch, deadline) {
                return Ok(false);
            }
            tx.commit().await?;
            return Ok(true);
        }
    }
    let cleaning = claim.is_none() && state.enum_kind >= 5;
    let prepared = if cleaning {
        Vec::new()
    } else {
        loop {
            match evaluate_sitemap_candidates(&mut read, &keys).await {
                Ok(rows) => break rows,
                Err(error)
                    if matches!(
                        error.1.as_ref(),
                        "sitemap_split_batch"
                            | "sitemap_dependency_limit"
                            | "sitemap_plan_budget_exceeded"
                    ) && keys.len() > 1 =>
                {
                    keys.truncate(keys.len().div_ceil(2));
                }
                Err(error)
                    if matches!(
                        error.1.as_ref(),
                        "sitemap_split_batch"
                            | "sitemap_dependency_limit"
                            | "sitemap_plan_budget_exceeded"
                    ) =>
                {
                    break vec![
                        blocked_candidate(
                            &mut read,
                            &keys[0],
                            claim.as_ref(),
                            "sitemap_annotation_limit",
                        )
                        .await?,
                    ];
                }
                Err(error) => {
                    return Err(error);
                }
            }
        }
    };
    let expected: Vec<_> = prepared
        .iter()
        .flat_map(|p| p.dependencies.iter().cloned())
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .collect();
    read.commit().await?;
    if !alive(&coordinator, &recovery, epoch, deadline) {
        return Ok(false);
    }
    let mut tx = conn
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(sitemap_write_error)?;
    if sitemap_index_state(&mut tx).await?.policy_revision != state.policy_revision {
        return Ok(true);
    }
    if let Some(c) = &claim {
        if !claim_matches(&mut tx, c).await? {
            return Ok(true);
        }
    }
    if !versions_match(&mut tx, &expected).await? {
        return Ok(true);
    }
    if cleaning {
        for key in &keys {
            remove_sitemap_row(&mut tx, key).await?;
        }
    } else {
        for row in &prepared {
            if !alive(&coordinator, &recovery, epoch, deadline) {
                return Ok(false);
            }
            publish_sitemap_row(&mut tx, state.policy_revision, row).await?;
        }
        let last = keys.last().expect("nonempty chunk");
        if let Some(c) = claim.take() {
            sqlx::query("UPDATE sitemap_dirty SET expansion_cursor=?,attempts=0,next_attempt_at=0,error_code=NULL WHERE scope_kind=? AND scope_key=? AND revision=?").bind(serde_json::to_string(last)?).bind(c.scope_kind).bind(c.scope_key).bind(c.revision).execute(&mut *tx).await?;
        } else {
            sqlx::query("UPDATE sitemap_index_state SET enum_cursor=? WHERE id=1 AND phase='building' AND enum_kind=? AND enum_cursor=?").bind(enumeration_cursor(last)).bind(state.enum_kind).bind(&state.enum_cursor).execute(&mut *tx).await?;
        }
    }
    if !alive(&coordinator, &recovery, epoch, deadline) {
        return Ok(false);
    }
    sqlx::query("UPDATE sitemap_index_state SET last_error_code=NULL WHERE id=1")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    drop(lease);
    Ok(true)
}

/// A short, cancellable error receipt never waits on an ordinary pooled writer.
pub(super) async fn record_sitemap_chunk_error(
    db: &SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    claim: Option<&SitemapDirtyClaim>,
) -> ApiResult<()> {
    if recovery.is_safe_mode() {
        return Ok(());
    }
    let Ok(lease) = coordinator.admit_mutation() else {
        return Ok(());
    };
    let epoch = lease.maintenance_epoch();
    let deadline = Instant::now() + Duration::from_secs(2);
    let c = coordinator.clone();
    let r = recovery.clone();
    let mut conn =
        sitemap_budget_connection(db, deadline, move || alive(&c, &r, epoch, deadline)).await?;
    let mut tx = conn
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(sitemap_write_error)?;
    if let Some(c) = claim {
        sqlx::query("UPDATE sitemap_dirty SET attempts=attempts+1,next_attempt_at=unixepoch()+CASE attempts WHEN 0 THEN 1 WHEN 1 THEN 5 WHEN 2 THEN 30 ELSE 300 END,error_code='sitemap_refresh_failed' WHERE scope_kind=? AND scope_key=? AND revision=?").bind(&c.scope_kind).bind(&c.scope_key).bind(c.revision).execute(&mut *tx).await?;
    }
    sqlx::query(
        "UPDATE sitemap_index_state SET last_error_code='sitemap_refresh_failed' WHERE id=1",
    )
    .execute(&mut *tx)
    .await?;
    if !alive(&coordinator, &recovery, epoch, deadline) {
        return Ok(());
    }
    tx.commit().await?;
    Ok(())
}
