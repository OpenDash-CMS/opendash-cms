use super::*;
use crate::storage::plugin_db::{MAX_PLUGIN_DB_CALLS_PER_INVOCATION, PluginDbManager};

pub(super) fn check_and_bump_db_quota(ctx: &mut HostContext) -> Result<(), HostOperationResponse> {
    if ctx.db_calls_count >= MAX_PLUGIN_DB_CALLS_PER_INVOCATION {
        return Err(HostOperationResponse::err(format!(
            "quota_exceeded: Exceeded maximum of {MAX_PLUGIN_DB_CALLS_PER_INVOCATION} od.db calls per invocation."
        )));
    }
    ctx.db_calls_count += 1;
    Ok(())
}

pub(super) fn handle_db_op(ctx: &mut HostContext, req: HostReadRequest) -> HostOperationResponse {
    if let Err(msg) = check_read_policy(
        &ctx.manifest,
        ctx.execution_mode,
        ctx.principal,
        ctx.action_capabilities.as_deref(),
        &req,
    ) {
        return HostOperationResponse::err(msg);
    }
    if let Err(resp) = check_and_bump_db_quota(ctx) {
        return resp;
    }

    if let Some(ref ipc) = ctx.read_ipc {
        return match ipc(req) {
            Ok(resp) => resp,
            Err(e) => HostOperationResponse::err(format!("IPC db_op error: {e}")),
        };
    }

    let Some(ref plugin_db) = ctx.plugin_db else {
        return HostOperationResponse::err("Plugin isolated SQLite manager is not available.");
    };

    let remaining = ctx.deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return HostOperationResponse::err("Database execution timed out (deadline exceeded).");
    }
    let db_timeout = std::cmp::min(Duration::from_secs(5), remaining);
    let plugin_db = Arc::clone(plugin_db);
    let plugin_id = ctx.plugin_id.clone();
    let manifest = ctx.manifest.clone();

    let res = tokio::runtime::Handle::current().block_on(async move {
        tokio::time::timeout(
            db_timeout,
            execute_plugin_db_request(&plugin_db, &plugin_id, &manifest, req),
        )
        .await
    });

    match res {
        Ok(resp) => resp,
        Err(_) => HostOperationResponse::err("Plugin DB operation timed out."),
    }
}

pub(super) fn check_db_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if action_caps.is_some_and(|caps| {
        caps.iter()
            .any(|c| c == "content_restore" || c == "content_purge")
    }) {
        return Err("permission_denied: db_forbidden_with_lifecycle_write");
    }
    match req {
        HostReadRequest::DbQuery { sql, .. } => {
            check_db_perm_and_cap(manifest, action_caps, "db_read")?;
            crate::storage::plugin_db::validate_plugin_sql(
                sql,
                crate::storage::plugin_db::DbSqlAccess::QueryOnly,
            )?;
        }
        HostReadRequest::DbExec { sql, .. } => {
            if !db_write_mode_allowed(execution_mode) {
                return Err(
                    "od.db write/migrate is forbidden in the current read-only hook or GET route.",
                );
            }
            let cat = crate::storage::plugin_db::validate_plugin_sql(
                sql,
                crate::storage::plugin_db::DbSqlAccess::MigrateDdl,
            )?;
            let perm = if cat == crate::storage::plugin_db::DbSqlCategory::MigrateDdl {
                "db_migrate"
            } else {
                "db_write"
            };
            check_db_perm_and_cap(manifest, action_caps, perm)?;
        }
        HostReadRequest::DbBatch { statements } => {
            if !db_write_mode_allowed(execution_mode) {
                return Err("od.db.batch is forbidden in the current read-only hook or GET route.");
            }
            let (mut needs_read, mut needs_write, mut needs_migrate) = (false, false, false);
            for stmt in statements {
                match crate::storage::plugin_db::validate_plugin_sql(
                    &stmt.sql,
                    crate::storage::plugin_db::DbSqlAccess::MigrateDdl,
                )? {
                    crate::storage::plugin_db::DbSqlCategory::ReadQuery => needs_read = true,
                    crate::storage::plugin_db::DbSqlCategory::WriteDml => needs_write = true,
                    crate::storage::plugin_db::DbSqlCategory::MigrateDdl => needs_migrate = true,
                }
            }
            if needs_read {
                check_db_perm_and_cap(manifest, action_caps, "db_read")?;
            }
            if needs_write {
                check_db_perm_and_cap(manifest, action_caps, "db_write")?;
            }
            if needs_migrate {
                check_db_perm_and_cap(manifest, action_caps, "db_migrate")?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn db_write_mode_allowed(mode: HookExecutionMode) -> bool {
    matches!(
        mode,
        HookExecutionMode::Standard
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    )
}

fn check_db_perm_and_cap(
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    perm: &str,
) -> Result<(), &'static str> {
    if !manifest.has_sqlite_perm(perm) {
        return Err(match perm {
            "db_read" => "permission_denied: sqlite:db_read",
            "db_write" => "permission_denied: sqlite:db_write",
            _ => "permission_denied: sqlite:db_migrate",
        });
    }
    if let Some(caps) = action_caps
        && !caps.iter().any(|c| c == perm)
    {
        return Err(match perm {
            "db_read" => "permission_denied: action:db_read",
            "db_write" => "permission_denied: action:db_write",
            _ => "permission_denied: action:db_migrate",
        });
    }
    Ok(())
}

pub async fn execute_plugin_db_request(
    plugin_db: &PluginDbManager,
    plugin_id: &str,
    manifest: &PluginManifest,
    req: HostReadRequest,
) -> HostOperationResponse {
    let allow_migrate = manifest.has_sqlite_perm("db_migrate");
    match req {
        HostReadRequest::DbQuery { sql, params } => {
            match plugin_db.query_ro(plugin_id, &sql, &params).await {
                Ok(result) => match serde_json::to_value(result) {
                    Ok(v) => HostOperationResponse::ok_data(v),
                    Err(_) => HostOperationResponse::err("Could not serialize query result."),
                },
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        HostReadRequest::DbExec { sql, params } => {
            match plugin_db
                .exec_rw(plugin_id, &sql, &params, allow_migrate)
                .await
            {
                Ok(result) => match serde_json::to_value(result) {
                    Ok(v) => HostOperationResponse::ok_data(v),
                    Err(_) => HostOperationResponse::err("Could not serialize exec result."),
                },
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        HostReadRequest::DbBatch { statements } => {
            match plugin_db
                .exec_batch(plugin_id, &statements, allow_migrate)
                .await
            {
                Ok(results) => HostOperationResponse::ok_data(json!({ "results": results })),
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        _ => HostOperationResponse::err("Unsupported DB request variant."),
    }
}
