use super::*;
#[cfg(test)]
pub(in crate::storage) fn canonical_blocks_json(
    owner_id: &str,
    blocks: &[(BlockSchema, String)],
) -> Result<Option<String>, PluginStorageError> {
    let with_empty_origins: Vec<(BlockSchema, String, BTreeMap<String, String>)> = blocks
        .iter()
        .map(|(schema, template)| (schema.clone(), template.clone(), BTreeMap::new()))
        .collect();
    canonical_blocks_json_with_origins(owner_id, &with_empty_origins)
}

#[cfg(test)]
pub(in crate::storage) fn canonical_blocks_json_with_origins(
    owner_id: &str,
    blocks: &[(BlockSchema, String, BTreeMap<String, String>)],
) -> Result<Option<String>, PluginStorageError> {
    if blocks.is_empty() {
        return Ok(None);
    }
    if blocks.len() > 32 {
        return Err(PluginStorageError::BadRequest(
            "Plugin exceeds 32 blocks.".into(),
        ));
    }
    let mut map = BTreeMap::new();
    for (schema, template, field_set_origins) in blocks {
        schema
            .validate(owner_id)
            .map_err(|e| PluginStorageError::BadRequest(e.into()))?;
        crate::template_sec::validate_block_template_trusted_with_policy(
            &schema.id,
            template,
            schema,
            schema.supports_children,
            None,
        )
        .map_err(|e| PluginStorageError::BadRequest(e.into()))?;
        let (_, slug) = schema
            .id
            .split_once('/')
            .ok_or_else(|| PluginStorageError::BadRequest("Invalid block ID.".into()))?;
        if map
            .insert(
                slug.to_owned(),
                StoredBlock {
                    schema: schema.clone(),
                    template: template.clone(),
                    field_set_origins: field_set_origins.clone(),
                },
            )
            .is_some()
        {
            return Err(PluginStorageError::BadRequest(
                "Duplicate block slug.".into(),
            ));
        }
    }
    serde_json::to_string(&map)
        .map(Some)
        .map_err(|e| PluginStorageError::Internal(format!("Could not serialize blocks.json: {e}")))
}
impl std::fmt::Display for PluginStorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadRequest(m)
            | Self::NotFound(m)
            | Self::Conflict(m)
            | Self::PreconditionRequired(m)
            | Self::PreconditionFailed(m)
            | Self::Internal(m) => write!(f, "{m}"),
        }
    }
}
pub fn compute_plugin_revision_digest(manifest_json: &str, wasm_bytes: &[u8]) -> String {
    compute_plugin_revision_digest_with_extensions(manifest_json, wasm_bytes, None)
}
/// A v2 admin declaration is part of the immutable installed revision, even
/// though the Wasm ABI's parsed PluginManifest intentionally does not expose
/// this UI-only data. Changing only declarations must conflict with an already
/// installed plugin ID/version rather than silently replacing its registry.
pub fn compute_plugin_revision_digest_with_extensions(
    manifest_json: &str,
    wasm_bytes: &[u8],
    extensions: Option<&opendash_core::admin_extensions::AdminExtensions>,
) -> String {
    compute_plugin_revision_digest_with_blocks_json(manifest_json, wasm_bytes, extensions, None)
}
pub(in crate::storage) fn compute_plugin_revision_digest_with_blocks_json(
    manifest_json: &str,
    wasm_bytes: &[u8],
    extensions: Option<&opendash_core::admin_extensions::AdminExtensions>,
    blocks_json: Option<&str>,
) -> String {
    compute_plugin_revision_digest_with_l10n(
        manifest_json,
        wasm_bytes,
        extensions,
        blocks_json,
        None,
    )
}
pub(in crate::storage) fn compute_plugin_revision_digest_with_l10n(
    manifest_json: &str,
    wasm_bytes: &[u8],
    extensions: Option<&opendash_core::admin_extensions::AdminExtensions>,
    blocks_json: Option<&str>,
    l10n_files: Option<&BTreeMap<String, Vec<u8>>>,
) -> String {
    super::revision_templates::compute_plugin_revision_digest_with_l10n_and_templates(
        manifest_json,
        wasm_bytes,
        extensions,
        blocks_json,
        l10n_files,
        None,
    )
}

pub async fn set_plugin_enabled(
    db_pool: &SqlitePool,
    id: &str,
    enabled: bool,
) -> Result<(), String> {
    let mut tx = db_pool.begin().await.map_err(|e| e.to_string())?;
    let flag: i64 = if enabled { 1 } else { 0 };
    let res =
        sqlx::query("UPDATE plugins SET enabled = ?, last_error = CASE WHEN ? = 1 THEN NULL ELSE last_error END, revision_generation = revision_generation + 1, cas_version = cas_version + 1, updated_at = datetime('now') WHERE id = ?")
            .bind(flag)
            .bind(flag)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Lỗi cập nhật trạng thái plugin: {e}"))?;

    if res.rows_affected() == 0 {
        return Err("Plugin không tồn tại.".to_string());
    }
    crate::storage::content::set_plugin_cnt_provider_status_in_tx(&mut tx, id, enabled)
        .await
        .map_err(|error| error.1.into_owned())?;
    crate::storage::admin_extensions::set_owner_status_in_conn(&mut tx, "plugin", id, enabled)
        .await
        .map_err(|e| e.1.into_owned())?;
    crate::storage::page::set_owner_block_status_in_tx(
        &mut tx,
        "plugin",
        id,
        if enabled {
            ProviderStatus::Active
        } else {
            ProviderStatus::ProviderInactive
        },
    )
    .await
    .map_err(|e| e.1.into_owned())?;
    crate::storage::page::resync_plugin_block_acls_in_tx(&mut tx)
        .await
        .map_err(|e| e.1.into_owned())?;
    crate::storage::search::sync_builder_entries_in_conn(&mut tx)
        .await
        .map_err(|e| e.1.into_owned())?;
    if enabled {
        crate::storage::admin_extensions::require_capacity_in_conn(&mut tx, "plugin", id, None)
            .await
            .map_err(|e| e.1.into_owned())?;
    } else {
        crate::storage::plugin_projections::delete_plugin_projections_in_tx(&mut tx, id)
            .await
            .map_err(|e| format!("Lỗi xóa plugin projections: {e}"))?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}

#[allow(dead_code)]
pub async fn delete_plugin_owned_rows_in_tx(
    tx: &mut SqliteConnection,
    plugin_id: &str,
) -> Result<(), sqlx::Error> {
    for sql in [
        "DELETE FROM plugin_kv WHERE owner_kind = 'plugin' AND plugin_id = ?",
        "DELETE FROM plugin_entry_projections WHERE owner_kind = 'plugin' AND plugin_id = ?",
        "DELETE FROM plugin_logs WHERE owner_kind = 'plugin' AND plugin_id = ?",
        "DELETE FROM plugin_jobs WHERE plugin_id = ?",
    ] {
        sqlx::query(sql).bind(plugin_id).execute(&mut *tx).await?;
    }
    Ok(())
}

pub async fn record_plugin_execution_result(
    db_pool: &SqlitePool,
    id: &str,
    correlation_id: &str,
    level: &str,
    message: &str,
    last_error: Option<&str>,
) {
    record_owner_execution_result(
        db_pool,
        opendash_core::hooks::ExtensionOwnerKind::Plugin,
        id,
        correlation_id,
        level,
        message,
        last_error,
    )
    .await;
}

pub async fn record_owner_execution_result(
    db_pool: &SqlitePool,
    owner_kind: opendash_core::hooks::ExtensionOwnerKind,
    id: &str,
    correlation_id: &str,
    level: &str,
    message: &str,
    last_error: Option<&str>,
) {
    let write = async {
        sqlx::query(
            "INSERT INTO plugin_logs (owner_kind, plugin_id, correlation_id, level, message)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(owner_kind.as_str())
        .bind(id)
        .bind(correlation_id)
        .bind(level)
        .bind(message)
        .execute(db_pool)
        .await?;
        if owner_kind == opendash_core::hooks::ExtensionOwnerKind::Plugin {
            sqlx::query(
                "UPDATE plugins SET last_error = ?, updated_at = datetime('now') WHERE id = ?",
            )
            .bind(last_error)
            .bind(id)
            .execute(db_pool)
            .await?;
        }
        Ok::<_, sqlx::Error>(())
    };
    if !matches!(
        tokio::time::timeout(std::time::Duration::from_secs(1), write).await,
        Ok(Ok(()))
    ) {
        eprintln!(
            "Extension log unavailable: {}:{id} {correlation_id} {level}: {message}",
            owner_kind.as_str()
        );
    }
}

pub async fn insert_owner_log_in_conn(
    conn: &mut SqliteConnection,
    owner_kind: opendash_core::hooks::ExtensionOwnerKind,
    owner_id: &str,
    correlation_id: &str,
    level: &str,
    message: &str,
) -> Result<sqlx::sqlite::SqliteQueryResult, sqlx::Error> {
    sqlx::query(
        "INSERT INTO plugin_logs (owner_kind, plugin_id, correlation_id, level, message)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(owner_kind.as_str())
    .bind(owner_id)
    .bind(correlation_id)
    .bind(level)
    .bind(message)
    .execute(conn)
    .await
}

#[allow(dead_code)]
pub async fn read_raw_plugin_option_map(
    db: &SqlitePool,
    plugin_id: &str,
) -> Result<BTreeMap<String, serde_json::Value>, sqlx::Error> {
    read_raw_owner_option_map(
        db,
        opendash_core::hooks::ExtensionOwnerKind::Plugin,
        plugin_id,
    )
    .await
}

/// Legacy plugin `content_delete` wrapper: at S02 activation routes to recoverable Trash
/// through the shared lifecycle transaction while preserving role & plugin generation fences.
pub async fn delete_entry_with_plugin_fence(
    db: &SqlitePool,
    actor: &crate::auth::SessionContext,
    type_key: &str,
    entry_id: i64,
    expected_version: i64,
    fence: &crate::storage::entries::PluginActionFence,
) -> crate::error::ApiResult<crate::storage::entry_lifecycle::EntryCommitReceipt> {
    let cmd = crate::storage::entry_lifecycle::LifecycleCommand {
        operation: crate::storage::entry_lifecycle::LifecycleOperation::Trash,
        type_key: type_key.to_owned(),
        entry_id,
        expected_version,
    };
    let authority = crate::storage::entry_lifecycle::LifecycleAuthority {
        session: actor,
        plugin_fence: Some(fence),
        confirmation: crate::storage::entry_lifecycle::LifecycleConfirmationEvidence::None,
        scope: crate::storage::entry_lifecycle::LifecycleScope::Ordinary,
    };
    crate::storage::entry_lifecycle::execute_lifecycle_transition(db, &cmd, &authority).await
}
