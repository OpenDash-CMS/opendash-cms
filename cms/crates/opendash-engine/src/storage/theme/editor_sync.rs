//! In-place folder theme DB metadata resync for restore and Code Editor / CLI operations.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use opendash_core::registry::ProviderStatus;
use sqlx::{SqliteConnection, SqlitePool};

use super::*;
use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone)]
pub struct ResolvedEditableTheme {
    pub theme_id: String,
    pub folder_slug: Option<String>,
    pub theme_dir: Option<PathBuf>,
    pub is_active: bool,
    pub editable: bool,
    pub readonly_reason: Option<&'static str>,
    pub is_installed: bool,
}

#[derive(Debug, Clone)]
pub struct EditorAuditActor {
    pub user_id: Option<i64>,
    pub actor_label: String,
    pub channel: String,
    pub token_id: Option<String>,
    pub token_prefix: Option<String>,
}

struct PreparedThemeSync {
    package_id: String,
    slug: String,
    display_version: String,
    manifest_json: String,
    file_digests_json: String,
    blocks_json: String,
    content_digest: String,
    declarations: crate::theme::ThemeDeclarations,
    block_policy: crate::template_sec::ThemeUrlPolicy,
    blocks: Vec<(opendash_core::block_schema::BlockSchema, String)>,
    extension_decls: Option<opendash_core::admin_extensions::AdminExtensions>,
    theme_action_ids: Vec<String>,
}

fn prepare_sync_from_pkg(
    slug: &str,
    pkg: &crate::theme::ThemePackage,
    file_digests: &BTreeMap<String, String>,
    content_digest: &str,
) -> Result<PreparedThemeSync, ApiError> {
    let declarations = crate::theme::parse_theme_declarations(&pkg.manifest_json)
        .map_err(|msg| ApiError::unprocessable(msg.to_owned()))?;
    let mut block_files = pkg.files.clone();
    // Strip incomplete half-created blocks so in-progress block editing does not fail sync.
    crate::theme::retain_complete_block_entries(&mut block_files);
    let block_policy = crate::theme::build_theme_block_url_policy(
        &pkg.manifest_json,
        &pkg.manifest.assets,
        &pkg.manifest.theme_id,
        &declarations,
    )
    .map_err(|msg| ApiError::unprocessable(msg.to_owned()))?
    .with_block_loader_templates(crate::theme::filter_block_loader_templates(
        &pkg.loader_templates,
    ));
    let theme_field_sets = crate::theme::resolve_theme_field_sets_for_manifest(&pkg.manifest)
        .map_err(|e| ApiError::unprocessable(e.summary))?;
    let parsed_blocks = crate::theme::collect_package_blocks_with_origins(
        &block_files,
        &pkg.manifest.theme_id,
        Some(&block_policy),
        Some(&theme_field_sets),
        crate::theme::PackageBlockOptions::for_theme(),
    )
    .map_err(ApiError::unprocessable)?;
    let mut block_schemas: BTreeMap<String, crate::storage::plugin::StoredBlock> = BTreeMap::new();
    let mut blocks = Vec::with_capacity(parsed_blocks.len());
    for b in parsed_blocks {
        blocks.push((b.schema.clone(), b.template.clone()));
        block_schemas.insert(
            b.schema.id.clone(),
            crate::storage::plugin::StoredBlock {
                schema: b.schema,
                template: b.template,
                field_set_origins: b.field_set_origins,
            },
        );
    }
    let extension_manifest: serde_json::Value =
        serde_json::from_str(&pkg.manifest_json).unwrap_or_default();
    let extension_decls: Option<opendash_core::admin_extensions::AdminExtensions> =
        extension_manifest
            .get("admin_extensions")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok());
    let theme_action_ids: Vec<String> = pkg
        .manifest
        .functions
        .as_ref()
        .map(|f| f.actions.iter().map(|a| a.id.clone()).collect())
        .unwrap_or_default();
    Ok(PreparedThemeSync {
        package_id: pkg.manifest.theme_id.clone(),
        slug: slug.to_owned(),
        display_version: pkg.manifest.version.clone(),
        manifest_json: pkg.manifest_json.clone(),
        file_digests_json: serde_json::to_string(file_digests)?,
        blocks_json: serde_json::to_string(&block_schemas)?,
        content_digest: content_digest.to_owned(),
        declarations,
        block_policy,
        blocks,
        extension_decls,
        theme_action_ids,
    })
}

async fn apply_theme_sync_in_tx(
    conn: &mut SqliteConnection,
    item: &PreparedThemeSync,
    active_sel: &ActiveThemeSelection,
) -> ApiResult<bool> {
    let matches_builtin = crate::builtin_themes::builtin_theme_files(&item.package_id)
        .is_some_and(|f| compute_canonical_file_map_digest(&f).0 == item.content_digest);
    sqlx::query(
        "UPDATE installed_packages
            SET display_version = ?, manifest_json = ?, file_digests_json = ?,
                blocks_json = ?, content_digest = ?,
                source_origin = CASE
                    WHEN ? THEN source_origin
                    WHEN source_origin = 'builtin' THEN 'folder'
                    ELSE source_origin
                END,
                availability = 'ready',
                error_code = NULL, updated_at = datetime('now')
          WHERE kind = 'theme' AND package_id = ? AND availability != 'removed'",
    )
    .bind(&item.display_version)
    .bind(&item.manifest_json)
    .bind(&item.file_digests_json)
    .bind(&item.blocks_json)
    .bind(&item.content_digest)
    .bind(matches_builtin)
    .bind(&item.package_id)
    .execute(&mut *conn)
    .await?;

    if active_sel.theme_id.as_deref() != Some(item.package_id.as_str()) {
        return Ok(false);
    }

    crate::storage::page::sync_owner_blocks_with_policy_in_tx(
        &mut *conn,
        "theme",
        &item.package_id,
        ProviderStatus::Active,
        &item.content_digest,
        &item.blocks,
        Some(&item.block_policy),
    )
    .await?;
    crate::storage::content::sync_theme_declarations_in_tx(
        &mut *conn,
        &item.package_id,
        &item.declarations,
    )
    .await?;
    crate::storage::admin_extensions::require_capacity_in_conn(
        &mut *conn,
        "theme",
        &item.package_id,
        item.extension_decls.as_ref(),
    )
    .await?;
    crate::storage::admin_extensions::sync_owner_in_conn(
        &mut *conn,
        "theme",
        &item.package_id,
        item.extension_decls.as_ref(),
        "active",
        &item.theme_action_ids,
    )
    .await?;
    if active_sel
        .revision_id
        .as_deref()
        .is_some_and(|r| r.starts_with("folder:"))
    {
        let db_ver = format!("{}@folder:{}", item.display_version, item.slug);
        sqlx::query(
            "UPDATE theme_revisions
                SET version = ?, manifest_json = ?, file_digests_json = ?
              WHERE revision_id = ?",
        )
        .bind(&db_ver)
        .bind(&item.manifest_json)
        .bind(&item.file_digests_json)
        .bind(format!("folder:{}", item.slug))
        .execute(&mut *conn)
        .await?;
    }
    Ok(true)
}

fn find_unregistered_theme_folder(themes_root: &Path, theme_id: &str) -> Option<(String, PathBuf)> {
    let entries = fs::read_dir(themes_root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if crate::secrets::ensure_no_reparse_or_symlink(&path).is_err() || !path.is_dir() {
            continue;
        }
        let Some(slug) = entry.file_name().to_str().map(ToOwned::to_owned) else {
            continue;
        };
        if !valid_folder_slug(&slug) {
            continue;
        }
        let manifest_path = path.join("theme.json");
        if crate::secrets::ensure_no_reparse_or_symlink(&manifest_path).is_err() {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&manifest_path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            && val.get("theme_id").and_then(|v| v.as_str()) == Some(theme_id)
        {
            return Some((slug, path));
        }
        if slug == theme_id {
            return Some((slug, path));
        }
    }
    None
}

/// Resolves a theme ID to its editable live folder directory (or readonly immutable revision).
pub async fn resolve_editable_theme(
    db: &SqlitePool,
    themes_root: &Path,
    theme_id: &str,
    is_safe_mode: bool,
) -> ApiResult<ResolvedEditableTheme> {
    validate_package_id(theme_id).map_err(ApiError::bad_request)?;
    let active_sel = get_active_selection(db).await?;
    let is_active = active_sel.theme_id.as_deref() == Some(theme_id);

    if let Some(pkg) = crate::storage::package_installations::find(db, "theme", theme_id)
        .await?
        .filter(|p| p.availability != "removed")
        && let Some(ref slug) = pkg.folder_slug
        && valid_folder_slug(slug)
    {
        let dir = themes_root.join(slug);
        crate::secrets::ensure_no_reparse_or_symlink(&dir)
            .map_err(|_| ApiError::conflict("The theme folder contains an invalid symlink."))?;
        if dir.is_dir() {
            return Ok(ResolvedEditableTheme {
                theme_id: theme_id.to_owned(),
                folder_slug: Some(slug.clone()),
                theme_dir: Some(dir),
                is_active,
                editable: !is_safe_mode,
                readonly_reason: is_safe_mode.then_some("safe_mode"),
                is_installed: true,
            });
        }
    }

    let rev_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT revision_id, provenance_json
           FROM runtime_theme_revisions
          WHERE theme_id = ?
          ORDER BY created_at DESC, revision_id DESC",
    )
    .bind(theme_id)
    .fetch_all(db)
    .await?;
    for (_rev_id, provenance_json) in &rev_rows {
        if let Some(slug) = parse_folder_provenance(provenance_json)
            && valid_folder_slug(&slug)
        {
            let dir = themes_root.join(&slug);
            if dir.is_dir() && crate::secrets::ensure_no_reparse_or_symlink(&dir).is_ok() {
                return Ok(ResolvedEditableTheme {
                    theme_id: theme_id.to_owned(),
                    folder_slug: Some(slug),
                    theme_dir: Some(dir),
                    is_active,
                    editable: !is_safe_mode,
                    readonly_reason: is_safe_mode.then_some("safe_mode"),
                    is_installed: false,
                });
            }
        }
    }
    if !rev_rows.is_empty() {
        return Ok(ResolvedEditableTheme {
            theme_id: theme_id.to_owned(),
            folder_slug: None,
            theme_dir: None,
            is_active,
            editable: false,
            readonly_reason: Some("immutable_revision"),
            is_installed: false,
        });
    }

    if let Some((slug, dir)) = find_unregistered_theme_folder(themes_root, theme_id) {
        return Ok(ResolvedEditableTheme {
            theme_id: theme_id.to_owned(),
            folder_slug: Some(slug),
            theme_dir: Some(dir),
            is_active,
            editable: !is_safe_mode,
            readonly_reason: is_safe_mode.then_some("safe_mode"),
            is_installed: false,
        });
    }

    Err(ApiError::not_found("Không tìm thấy theme."))
}

/// Syncs DB package metadata, active-theme declarations/blocks, caches, and `activity_logs`
/// after a disk file edit/delete or reload. Caller MUST hold `package_fs::gate().write()`.
#[allow(clippy::too_many_arguments)]
pub async fn sync_theme_metadata_after_disk_change(
    db: &SqlitePool,
    themes_root: &Path,
    theme_id: &str,
    slug: &str,
    pkg: Option<(&crate::theme::ThemePackage, &BTreeMap<String, String>, &str)>,
    actor: &EditorAuditActor,
    action: &str,
    file_path: Option<&str>,
) -> ApiResult<bool> {
    let prepared = if let Some((pkg, file_digests, content_digest)) = pkg {
        Some(prepare_sync_from_pkg(
            slug,
            pkg,
            file_digests,
            content_digest,
        )?)
    } else {
        None
    };

    let mut is_active = false;
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    let tx_res: ApiResult<()> = async {
        let active_sel = {
            let row: Option<(Option<String>, Option<String>, i64, Option<String>)> =
                sqlx::query_as(
                    "SELECT s.revision_id, COALESCE(r.theme_id, s.theme_id), s.version, r.source_format
                       FROM theme_active_selection s
                       LEFT JOIN runtime_theme_revisions r ON r.revision_id = s.revision_id
                      WHERE s.id = 1",
                )
                .fetch_optional(&mut *conn)
                .await?;
            match row {
                Some((revision_id, t_id, version, _)) => ActiveThemeSelection {
                    revision_id,
                    theme_id: t_id,
                    version,
                    source_format: None,
                },
                None => ActiveThemeSelection {
                    revision_id: None,
                    theme_id: None,
                    version: 0,
                    source_format: None,
                },
            }
        };
        is_active = active_sel.theme_id.as_deref() == Some(theme_id);
        if let Some(ref item) = prepared
            && apply_theme_sync_in_tx(&mut conn, item, &active_sel).await?
        {
            crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
            crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
            Box::pin(super::source_media::refresh(&mut conn,themes_root)).await?;
        }
        Ok(())
    }
    .await;

    match tx_res {
        Ok(()) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    }
    drop(conn);

    super::live_cache::invalidate_live_theme_cache(Some(themes_root), Some(slug));
    crate::page::BlockTemplateCache::global().clear();
    crate::template_sec::ThemeCompositionCache::global().clear();
    crate::cache::SiteCacheEpoch::global().bump();

    let actor_type = if actor.token_id.is_some() {
        "agent"
    } else if actor.user_id.is_some() {
        "user"
    } else {
        "system"
    };
    let channel = if matches!(
        actor.channel.as_str(),
        "admin_ui" | "api_v1" | "mcp" | "system"
    ) {
        actor.channel.clone()
    } else {
        "system".to_owned()
    };
    let meta_json = serde_json::json!({
        "folder_slug": slug,
        "file_path": file_path,
        "is_active": is_active,
    })
    .to_string();
    crate::storage::activity_logs::insert_activity_log(
        db,
        &crate::storage::activity_logs::NewActivityLog {
            actor_type: actor_type.to_owned(),
            actor_user_id: actor.user_id,
            actor_label: actor.actor_label.clone(),
            token_id: actor.token_id.clone(),
            token_prefix: actor.token_prefix.clone(),
            channel,
            category: "studio".to_owned(),
            action: action.to_owned(),
            target_type: Some("theme".to_owned()),
            target_id: Some(theme_id.to_owned()),
            target_title: file_path
                .map(str::to_owned)
                .or_else(|| Some(theme_id.to_owned())),
            locale: None,
            outcome: "ok".to_owned(),
            http_status: 200,
            ip_address: None,
            meta_json: Some(meta_json),
        },
    )
    .await?;

    Ok(is_active)
}

/// Refreshes DB package metadata and active declarations/blocks for live-editable folder themes
/// after snapshot restoration, preserving `install_generation` and leaving plugins untouched.
pub async fn sync_restored_folder_themes_in_db(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<()> {
    let packages = crate::storage::package_installations::list(db, "theme").await?;
    let active_sel = get_active_selection(db).await?;

    let mut prepared = Vec::new();
    for pkg_row in packages {
        let Some(ref slug) = pkg_row.folder_slug else {
            continue;
        };
        if !valid_folder_slug(slug) {
            continue;
        }
        let files_res = {
            let _read_guard = crate::package_fs::gate().read().await;
            read_folder_theme_files(themes_root, slug)
        };
        let Ok(files) = files_res else {
            continue;
        };
        let Ok((pkg, file_digests, content_digest)) = validate_folder_theme_files(files) else {
            continue;
        };
        if pkg.manifest.theme_id != pkg_row.package_id {
            continue;
        }
        if let Ok(item) = prepare_sync_from_pkg(slug, &pkg, &file_digests, &content_digest) {
            prepared.push(item);
        }
    }

    let _package_guard = crate::package_fs::gate().write().await;
    if prepared.is_empty() {
        super::live_cache::invalidate_live_theme_cache(Some(themes_root), None);
        crate::page::BlockTemplateCache::global().clear();
        crate::template_sec::ThemeCompositionCache::global().clear();
        crate::cache::SiteCacheEpoch::global().bump();
        return Ok(());
    }

    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    let tx_res: ApiResult<()> = async {
        let mut active_synced = false;
        for item in &prepared {
            active_synced |= apply_theme_sync_in_tx(&mut conn, item, &active_sel).await?;
        }
        if active_synced {
            crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
            crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
            Box::pin(super::source_media::refresh(&mut conn, themes_root)).await?;
        }
        Ok(())
    }
    .await;

    match tx_res {
        Ok(()) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    };

    super::live_cache::invalidate_live_theme_cache(Some(themes_root), None);
    crate::page::BlockTemplateCache::global().clear();
    crate::template_sec::ThemeCompositionCache::global().clear();
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}
