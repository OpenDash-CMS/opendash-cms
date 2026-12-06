//! Registry commits paired with the journaled filesystem transaction.
use super::*;
use opendash_core::registry::ProviderStatus;
use std::{collections::BTreeMap, path::Path};

pub async fn publish(
    db: &SqlitePool,
    root: &Path,
    draft: &PackageDraft,
    files: &BTreeMap<String, Vec<u8>>,
    expected: Option<i64>,
) -> ApiResult<InstalledPackage> {
    publish_checked(db, root, draft, files, expected, false).await
}
pub async fn publish_install(
    db: &SqlitePool,
    root: &Path,
    draft: &PackageDraft,
    files: &BTreeMap<String, Vec<u8>>,
    expected: Option<i64>,
) -> ApiResult<InstalledPackage> {
    publish_checked(db, root, draft, files, expected, true).await
}
async fn publish_checked(
    db: &SqlitePool,
    root: &Path,
    draft: &PackageDraft,
    files: &BTreeMap<String, Vec<u8>>,
    expected: Option<i64>,
    install_only: bool,
) -> ApiResult<InstalledPackage> {
    let _guard = crate::package_fs::gate().write().await;
    crate::package_fs::require_no_pending_transaction(root, &draft.kind, &draft.package_id)?;
    let old = find(db, &draft.kind, &draft.package_id).await?;
    if install_only && old.as_ref().is_some_and(|p| p.availability != "removed") {
        return Err(ApiError::conflict("package_already_installed"));
    }
    if old.as_ref().is_some_and(|p| {
        p.availability != "removed" && p.folder_slug.as_deref() != Some(&draft.folder_slug)
    }) {
        return Err(ApiError::conflict("Package folder identity changed"));
    }
    let generation = old.as_ref().map_or(0, |p| p.install_generation);
    if expected.unwrap_or(0) != generation {
        return Err(ApiError::precondition_failed("Package generation changed"));
    }
    let operation = if generation == 0 || old.as_ref().is_some_and(|p| p.availability == "removed")
    {
        "install"
    } else {
        "update"
    };
    let journal = crate::package_fs::prepare(
        root,
        &draft.kind,
        &draft.package_id,
        &draft.folder_slug,
        generation,
        operation,
        Some(files),
    )?;
    if let Err(e) = journal.publish() {
        let _ = journal.rollback();
        return Err(e);
    }
    let result = register(db, draft, Some(generation), &journal.transaction_id).await;
    match result {
        Ok(p) => {
            if let Err(e) = journal.finish() {
                eprintln!("Package cleanup pending: {}", e.1);
            }
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(p)
        }
        Err(e) => {
            journal.rollback()?;
            Err(e)
        }
    }
}

pub async fn register(
    db: &SqlitePool,
    draft: &PackageDraft,
    expected: Option<i64>,
    tx_id: &str,
) -> ApiResult<InstalledPackage> {
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let p = save_in_tx(&mut conn, draft, expected, tx_id).await?;
    sync_registered_package_metadata_in_tx(&mut conn, draft, &p).await?;
    conn.commit().await?;
    Ok(p)
}

pub(super) async fn sync_registered_package_metadata_in_tx(
    mut conn: &mut SqliteConnection,
    draft: &PackageDraft,
    p: &InstalledPackage,
) -> ApiResult<()> {
    if draft.kind == "theme" {
        let manifest: opendash_core::theme::ThemeManifest =
            serde_json::from_str(&draft.manifest_json)?;
        manifest.validate().map_err(ApiError::bad_request)?;
        sqlx::query("INSERT INTO theme_packages(theme_id,display_name,source_format) VALUES(?,?,'v1') ON CONFLICT(theme_id) DO UPDATE SET display_name=excluded.display_name").bind(&p.package_id).bind(&manifest.name).execute(&mut *conn).await?;
        let selected: Option<String> =
            sqlx::query_scalar("SELECT theme_id FROM theme_active_selection WHERE id=1")
                .fetch_optional(&mut *conn)
                .await?
                .flatten();
        if selected.as_deref() == Some(p.package_id.as_str()) {
            let decls = crate::theme::parse_theme_declarations(&draft.manifest_json)
                .map_err(ApiError::bad_request)?;
            crate::storage::content::sync_theme_declarations_in_tx(
                &mut conn,
                &p.package_id,
                &decls,
            )
            .await?;
            let stored: BTreeMap<String, crate::storage::plugin::StoredBlock> =
                serde_json::from_str(&draft.blocks_json)?;
            let blocks: Vec<_> = stored
                .into_values()
                .map(|b| (b.schema, b.template))
                .collect();
            let loader_templates = crate::storage::theme::load_folder_loader_templates_in_conn(
                &mut conn,
                &draft.folder_slug,
            )
            .await;
            let block_policy = crate::theme::build_theme_block_url_policy(
                &draft.manifest_json,
                &manifest.assets,
                &p.package_id,
                &decls,
            )
            .map_err(ApiError::bad_request)?
            .with_block_loader_templates(crate::theme::filter_block_loader_templates(
                &loader_templates,
            ));
            crate::storage::page::sync_owner_blocks_with_policy_in_tx(
                &mut conn,
                "theme",
                &p.package_id,
                ProviderStatus::Active,
                &draft.content_digest,
                &blocks,
                Some(&block_policy),
            )
            .await?;
            let actions: Vec<_> = manifest
                .functions
                .as_ref()
                .map(|f| f.actions.iter().map(|a| a.id.clone()).collect())
                .unwrap_or_default();
            crate::storage::admin_extensions::require_capacity_in_conn(
                &mut conn,
                "theme",
                &p.package_id,
                manifest.admin_extensions.as_ref(),
            )
            .await?;
            crate::storage::admin_extensions::sync_owner_in_conn(
                &mut conn,
                "theme",
                &p.package_id,
                manifest.admin_extensions.as_ref(),
                "active",
                &actions,
            )
            .await?;
            sqlx::query("UPDATE theme_active_selection SET version=version+1 WHERE id=1")
                .execute(&mut *conn)
                .await?;
        }
    } else {
        let manifest = opendash_core::plugin::PluginManifest::from_json_str(&draft.manifest_json)
            .map_err(ApiError::bad_request)?;
        let provenance = serde_json::json!({
            "source": draft.source_origin,
            "folder_slug": draft.folder_slug,
        })
        .to_string();
        sqlx::query("INSERT INTO plugins(id,version,name,description,manifest_json,wasm_blob,enabled,active_revision_id,revision_generation,cas_version,provenance_json) VALUES(?,?,?,?,?,X'',0,?,?,1,?) ON CONFLICT(id) DO UPDATE SET version=excluded.version,name=excluded.name,description=excluded.description,manifest_json=excluded.manifest_json,wasm_blob=X'',active_revision_id=excluded.active_revision_id,revision_generation=excluded.revision_generation,cas_version=plugins.cas_version+1,provenance_json=excluded.provenance_json,last_error=NULL,updated_at=datetime('now')")
            .bind(&manifest.id).bind(&manifest.version).bind(&manifest.name).bind(&manifest.description).bind(serde_json::to_string(&manifest)?).bind(p.install_generation).bind(p.install_generation).bind(provenance).execute(&mut *conn).await?;
        let enabled: i64 = sqlx::query_scalar("SELECT enabled FROM plugins WHERE id=?")
            .bind(&manifest.id)
            .fetch_one(&mut *conn)
            .await?;
        crate::storage::content::sync_plugin_cnt_declarations_in_tx(
            &mut conn,
            &manifest.id,
            &manifest.declarations,
        )
        .await?;
        let extension: Option<opendash_core::admin_extensions::AdminExtensions> =
            serde_json::from_str::<serde_json::Value>(&draft.manifest_json)?
                .get("admin_extensions")
                .cloned()
                .map(serde_json::from_value)
                .transpose()?;
        let actions: Vec<_> = manifest.actions.iter().map(|a| a.id.clone()).collect();
        crate::storage::admin_extensions::require_capacity_in_conn(
            &mut conn,
            "plugin",
            &manifest.id,
            extension.as_ref(),
        )
        .await?;
        crate::storage::admin_extensions::sync_owner_in_conn(
            &mut conn,
            "plugin",
            &manifest.id,
            extension.as_ref(),
            if enabled == 1 { "active" } else { "inactive" },
            &actions,
        )
        .await?;
        let stored: BTreeMap<String, crate::storage::plugin::StoredBlock> =
            serde_json::from_str(&draft.blocks_json)?;
        let blocks: Vec<_> = stored
            .into_values()
            .map(|b| (b.schema, b.template))
            .collect();
        crate::storage::page::sync_owner_blocks_in_tx(
            &mut conn,
            "plugin",
            &manifest.id,
            if enabled == 1 {
                ProviderStatus::Active
            } else {
                ProviderStatus::ProviderInactive
            },
            &draft.content_digest,
            &blocks,
        )
        .await?;
        crate::storage::content::set_plugin_cnt_provider_status_in_tx(
            &mut conn,
            &manifest.id,
            enabled == 1,
        )
        .await?;
    }
    crate::storage::page::resync_plugin_block_acls_in_tx(&mut *conn).await?;
    crate::storage::search::sync_builder_entries_in_conn(&mut *conn).await?;
    Ok(())
}

pub fn theme_draft(
    pkg: &crate::theme::ThemePackage,
    slug: &str,
    origin: &str,
) -> ApiResult<PackageDraft> {
    let decls = crate::theme::parse_theme_declarations(&pkg.manifest_json)
        .map_err(ApiError::bad_request)?;
    let block_policy = crate::theme::build_theme_block_url_policy(
        &pkg.manifest_json,
        &pkg.manifest.assets,
        &pkg.manifest.theme_id,
        &decls,
    )
    .map_err(ApiError::bad_request)?;
    let (digest, files) = crate::storage::theme::compute_canonical_file_map_digest(&pkg.files);
    let blocks = crate::theme::collect_package_blocks(
        &pkg.files,
        &pkg.manifest.theme_id,
        Some(&block_policy),
    )
    .map_err(ApiError::bad_request)?;
    let stored: BTreeMap<_, _> = blocks
        .into_iter()
        .map(|(schema, template)| {
            (
                schema
                    .id
                    .rsplit('/')
                    .next()
                    .unwrap_or(&schema.id)
                    .to_owned(),
                crate::storage::plugin::StoredBlock { schema, template },
            )
        })
        .collect();
    Ok(PackageDraft {
        kind: "theme".into(),
        package_id: pkg.manifest.theme_id.clone(),
        folder_slug: slug.into(),
        display_version: pkg.manifest.version.clone(),
        source_origin: origin.into(),
        manifest_json: pkg.manifest_json.clone(),
        file_digests_json: serde_json::to_string(&files)?,
        blocks_json: serde_json::to_string(&stored)?,
        content_digest: digest,
    })
}
pub fn plugin_files(pkg: &crate::plugin::PluginPackage) -> ApiResult<BTreeMap<String, Vec<u8>>> {
    if let Some(files) = &pkg.accepted_files {
        return Ok(files.clone());
    }
    if pkg.manifest.manifest_schema == 4 {
        return Err(ApiError::bad_request("Missing validated schema 4 file map"));
    }
    let mut files = BTreeMap::new();
    let mut manifest = serde_json::to_value(&pkg.manifest)?;
    if let Some(ext) = &pkg.admin_extensions {
        manifest["admin_extensions"] = serde_json::to_value(ext)?;
    }
    files.insert("manifest.json".into(), serde_json::to_vec(&manifest)?);
    files.insert(pkg.manifest.entrypoint.clone(), pkg.wasm_bytes.clone());
    let blocks: BTreeMap<_, _> = pkg
        .blocks
        .iter()
        .map(|(schema, template)| {
            (
                schema
                    .id
                    .rsplit('/')
                    .next()
                    .unwrap_or(&schema.id)
                    .to_owned(),
                crate::storage::plugin::StoredBlock {
                    schema: schema.clone(),
                    template: template.clone(),
                },
            )
        })
        .collect();
    for (slug, block) in &blocks {
        files.insert(
            format!("blocks/{slug}/block.json"),
            serde_json::to_vec(&block.schema)?,
        );
        files.insert(
            format!("blocks/{slug}/render.html"),
            block.template.as_bytes().to_vec(),
        );
    }
    files.extend(pkg.l10n_files.clone());
    files.extend(pkg.template_files.clone());
    Ok(files)
}
pub fn plugin_draft(
    pkg: &crate::plugin::PluginPackage,
    slug: &str,
    origin: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> ApiResult<PackageDraft> {
    let (digest, hashes) = crate::storage::theme::compute_canonical_file_map_digest(files);
    let manifest_json = String::from_utf8(
        files
            .get("manifest.json")
            .ok_or_else(|| ApiError::bad_request("Missing manifest"))?
            .clone(),
    )
    .map_err(|_| ApiError::bad_request("Invalid manifest UTF-8"))?;
    Ok(PackageDraft {
        kind: "plugin".into(),
        package_id: pkg.manifest.id.clone(),
        folder_slug: slug.into(),
        display_version: pkg.manifest.version.clone(),
        source_origin: origin.into(),
        manifest_json,
        file_digests_json: serde_json::to_string(&hashes)?,
        blocks_json: serde_json::to_string(
            &pkg.blocks
                .iter()
                .map(|(schema, template)| {
                    (
                        schema
                            .id
                            .rsplit('/')
                            .next()
                            .unwrap_or(&schema.id)
                            .to_owned(),
                        crate::storage::plugin::StoredBlock {
                            schema: schema.clone(),
                            template: template.clone(),
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>(),
        )?,
        content_digest: digest,
    })
}
#[derive(Default)]
pub struct DeletePreconditions {
    pub generation: i64,
    pub plugin_cas: Option<i64>,
    pub selection_version: Option<i64>,
}
pub async fn delete(
    db: &SqlitePool,
    root: &Path,
    kind: &str,
    id: &str,
    expected: i64,
    delete_files: bool,
) -> ApiResult<bool> {
    delete_with_preconditions(
        db,
        root,
        kind,
        id,
        DeletePreconditions {
            generation: expected,
            ..Default::default()
        },
        delete_files,
    )
    .await
}
pub async fn delete_with_preconditions(
    db: &SqlitePool,
    root: &Path,
    kind: &str,
    id: &str,
    conditions: DeletePreconditions,
    delete_files: bool,
) -> ApiResult<bool> {
    let expected = conditions.generation;
    let _guard = crate::package_fs::gate().write().await;
    crate::package_fs::require_no_pending_transaction(root, kind, id)?;
    let p = find(db, kind, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Package not installed"))?;
    if p.install_generation != expected {
        return Err(ApiError::precondition_failed("Package generation changed"));
    }
    if kind == "theme" && id == crate::builtin_themes::STARTER_THEME_ID {
        return Err(ApiError::conflict("Fallback theme is protected"));
    }
    let slug = p
        .folder_slug
        .as_deref()
        .ok_or_else(|| ApiError::not_found("Package not installed"))?;
    let journal = crate::package_fs::prepare(
        root,
        kind,
        id,
        slug,
        expected,
        if delete_files { "delete" } else { "unregister" },
        None,
    )?;
    let result: ApiResult<()> = async {
        let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
        if kind == "theme" {
            if let Some(expected) = conditions.selection_version {
                let version: i64 =
                    sqlx::query_scalar("SELECT version FROM theme_active_selection WHERE id=1")
                        .fetch_one(&mut *conn)
                        .await?;
                if version != expected {
                    return Err(ApiError::precondition_failed("Theme selection changed"));
                }
            }
            let selected: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id=1")
                    .fetch_optional(&mut *conn)
                    .await?
                    .flatten();
            if selected.as_deref() == Some(id) {
                return Err(ApiError::conflict("Switch themes before deletion"));
            }
        } else {
            if let Some(expected) = conditions.plugin_cas {
                let version: Option<i64> =
                    sqlx::query_scalar("SELECT cas_version FROM plugins WHERE id=?")
                        .bind(id)
                        .fetch_optional(&mut *conn)
                        .await?;
                if version != Some(expected) {
                    return Err(ApiError::precondition_failed("Plugin state changed"));
                }
            }
            let enabled: Option<i64> = sqlx::query_scalar("SELECT enabled FROM plugins WHERE id=?")
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?;
            if enabled == Some(1) {
                return Err(ApiError::conflict("Disable plugin before deletion"));
            }
        }
        journal.publish()?;
        remove_in_tx(&mut conn, kind, id, expected, &journal.transaction_id).await?;
        crate::storage::admin_extensions::set_owner_status_in_conn(&mut conn, kind, id, false)
            .await?;
        crate::storage::page::set_owner_block_status_in_tx(
            &mut conn,
            kind,
            id,
            ProviderStatus::ProviderInactive,
        )
        .await?;
        sqlx::query("DELETE FROM plugin_entry_projections WHERE owner_kind=? AND plugin_id=?")
            .bind(kind)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        if kind == "plugin" {
            crate::storage::content::set_plugin_cnt_provider_status_in_tx(&mut conn, id, false)
                .await?;
            sqlx::query("DELETE FROM plugin_jobs WHERE plugin_id=?")
                .bind(id)
                .execute(&mut *conn)
                .await?;
            sqlx::query("DELETE FROM plugins WHERE id=?")
                .bind(id)
                .execute(&mut *conn)
                .await?;
        }
        crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
        crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
        conn.commit().await?;
        Ok(())
    }
    .await;
    if let Err(e) = result {
        journal.rollback()?;
        return Err(e);
    }
    let cleanup_pending = match journal.finish() {
        Ok(()) => false,
        Err(e) => {
            eprintln!("Package deletion cleanup pending: {}", e.1);
            true
        }
    };
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(cleanup_pending)
}

pub async fn install_current_plugin(
    db: &SqlitePool,
    root: &Path,
    pkg: &crate::plugin::PluginPackage,
) -> ApiResult<i64> {
    let old = find(db, "plugin", &pkg.manifest.id).await?;
    let slug = old
        .as_ref()
        .and_then(|p| p.folder_slug.clone())
        .unwrap_or_else(|| opendash_core::package_storage::package_slug(&pkg.manifest.id));
    let files = plugin_files(pkg)?;
    let draft = plugin_draft(pkg, &slug, "zip", &files)?;
    Ok(
        publish_install(db, root, &draft, &files, old.map(|p| p.install_generation))
            .await?
            .install_generation,
    )
}

/// Caller holds the package read gate when using the result for execution.
pub fn verify_current_files(p: &InstalledPackage, root: &Path) -> ApiResult<()> {
    let slug = p
        .folder_slug
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Package folder missing"))?;
    if !opendash_core::package_storage::valid_package_slug(slug) {
        return Err(ApiError::conflict("Invalid package folder"));
    }
    if p.kind == "theme" {
        if p.availability == "removed" {
            return Err(ApiError::conflict("Package unavailable"));
        }
        let dir = root.join(slug);
        if !dir.is_dir()
            || crate::secrets::ensure_no_reparse_or_symlink(&dir).is_err()
            || !dir.join("theme.json").is_file()
        {
            return Err(ApiError::conflict("Package folder invalid"));
        }
        return Ok(());
    }
    if p.availability != "ready" {
        return Err(ApiError::conflict("Package unavailable"));
    }
    let hashes: BTreeMap<String, String> = serde_json::from_str(&p.file_digests_json)?;
    for (path, hash) in hashes {
        opendash_core::backup::validate_safe_relative_key(&path).map_err(ApiError::conflict)?;
        if crate::package_fs::hash_file(&root.join(slug).join(path))? != hash {
            return Err(ApiError::conflict("Package integrity changed"));
        }
    }
    Ok(())
}
