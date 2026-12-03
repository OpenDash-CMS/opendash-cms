//! Bounded worker steps. No source writes, plugins, or long-lived writer leases.
use super::{
    sitemap_index::*,
    sitemap_index_budget::{
        sitemap_budget_connection, sitemap_budget_connection_with_signal, sitemap_write_error,
    },
    sitemap_index_candidates::*,
    sitemap_index_dependencies::prepare_dependencies,
    sitemap_index_enumeration::*,
    sitemap_index_publish::*,
    sitemap_index_queue::*,
};
use crate::{
    config::RecoveryState,
    error::{ApiError, ApiResult},
    operations::SiteCoordinator,
};
use sqlx::{Connection, SqlitePool};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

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
    let mut failed_claim = None;
    let cancelled = Arc::new(AtomicBool::new(false));
    let result = run_chunk_inner(
        db,
        coordinator.clone(),
        recovery.clone(),
        prefer_base,
        &mut failed_claim,
        cancelled.clone(),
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
async fn run_chunk_inner(
    db: &SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    prefer_base: bool,
    failed_claim: &mut Option<SitemapDirtyClaim>,
    cancelled: Arc<AtomicBool>,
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
        cancelled,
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
