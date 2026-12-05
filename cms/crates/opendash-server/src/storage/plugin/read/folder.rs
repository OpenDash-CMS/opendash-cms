use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use opendash_core::plugin::{PluginManifest, PluginPermissions};
use sqlx::SqlitePool;

use super::install_plugin_revision::list_plugins;
use crate::plugin::{PluginPackage, PluginSummary};

#[derive(Debug, Clone)]
pub struct DiscoveredFolderPlugin {
    pub slug: String,
    pub dir: PathBuf,
    pub manifest: Option<PluginManifest>,
    pub public_assets: Vec<String>,
    pub load_error: Option<String>,
}

pub fn valid_folder_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && !slug.starts_with('.')
        && !matches!(slug, ".staging" | "revisions" | "archives")
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn parse_folder_provenance(provenance_json: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(provenance_json).ok()?;
    if val.get("source").and_then(|v| v.as_str()) == Some("folder") {
        let slug = val.get("folder_slug").and_then(|v| v.as_str())?;
        if valid_folder_slug(slug) {
            return Some(slug.to_string());
        }
    }
    None
}

pub fn read_folder_plugin_package(
    plugins_root: &Path,
    slug: &str,
) -> Result<PluginPackage, String> {
    if !valid_folder_slug(slug) {
        return Err(format!("Invalid folder plugin slug: {slug}"));
    }
    let dir = plugins_root.join(slug);
    if !dir.is_dir() {
        return Err(format!("Plugin directory not found: {}", dir.display()));
    }
    PluginPackage::from_dir(&dir, &wasmi::Engine::default())
}

pub fn load_folder_plugin_entrypoint(
    plugins_root: &Path,
    slug: &str,
    manifest_json: &str,
) -> Result<Vec<u8>, String> {
    if !valid_folder_slug(slug) {
        return Err(format!("Invalid folder plugin slug: {slug}"));
    }
    let manifest = PluginManifest::from_json_str(manifest_json)?;
    let entry_path = plugins_root.join(slug).join(&manifest.entrypoint);
    fs::read(&entry_path).map_err(|e| {
        format!(
            "Could not read entrypoint {} of folder plugin '{slug}': {e}",
            manifest.entrypoint
        )
    })
}

pub fn scan_folder_plugins(plugins_root: &Path) -> Vec<DiscoveredFolderPlugin> {
    let Ok(entries) = fs::read_dir(plugins_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_folder_slug(&name) {
            continue;
        }
        let dir = entry.path();
        if !dir.join("manifest.json").is_file() {
            continue;
        }
        match PluginPackage::from_dir(&dir, &wasmi::Engine::default()) {
            Ok(pkg) => out.push(DiscoveredFolderPlugin {
                slug: name,
                dir,
                manifest: Some(pkg.manifest),
                public_assets: pkg.public_assets,
                load_error: None,
            }),
            Err(err) => out.push(DiscoveredFolderPlugin {
                slug: name,
                dir,
                manifest: None,
                public_assets: Vec::new(),
                load_error: Some(err),
            }),
        }
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

pub(crate) async fn sync_folder_plugin_calendar_unlocked(
    db_pool: &SqlitePool,
    plugins_root: &Path,
    slug: &str,
) -> crate::error::ApiResult<String> {
    let pkg = read_folder_plugin_package(plugins_root, slug)
        .map_err(crate::error::ApiError::unprocessable)?;
    crate::package_fs::require_no_pending_transaction(plugins_root, "plugin", &pkg.manifest.id)?;
    let files = match &pkg.accepted_files {
        Some(files) => files.clone(),
        None => crate::package_fs::read_files(&plugins_root.join(slug))?,
    };
    let draft = crate::storage::package_installations::plugin_draft(&pkg, slug, "folder", &files)?;
    let old =
        crate::storage::package_installations::find(db_pool, "plugin", &pkg.manifest.id).await?;
    let _p = crate::storage::package_installations::register(
        db_pool,
        &draft,
        old.map(|p| p.install_generation),
        &crate::auth::generate_random_token(),
    )
    .await?;
    Ok(pkg.manifest.id)
}

pub async fn activate_folder_plugin(
    db_pool: &SqlitePool,
    plugins_root: &Path,
    slug: &str,
    enable: bool,
) -> Result<i64, String> {
    if crate::storage::storage_layout::is_calendar(db_pool)
        .await
        .map_err(|e| e.1.to_string())?
    {
        let result: crate::error::ApiResult<i64> = async {
            let registration = crate::package_fs::gate().write().await;
            let plugin_id =
                sync_folder_plugin_calendar_unlocked(db_pool, plugins_root, slug).await?;
            let generation =
                crate::storage::package_installations::find(db_pool, "plugin", &plugin_id)
                    .await?
                    .map_or(0, |p| p.install_generation);
            drop(registration);
            if enable {
                super::set_plugin_enabled_cas(db_pool, &plugin_id, true, None, plugins_root)
                    .await
                    .map_err(|e| crate::error::ApiError::conflict(e.to_string()))?;
            }
            Ok(generation)
        }
        .await;
        return result.map_err(|e| e.1.into_owned());
    }
    let _package_guard = crate::storage::plugin::plugin_package_guard().lock().await;
    let pkg = read_folder_plugin_package(plugins_root, slug)?;
    if pkg.manifest.manifest_schema == 4 {
        return Err("Schema 4 requires current package storage.".into());
    }
    let manifest_json = serde_json::to_string(&pkg.manifest).map_err(|e| e.to_string())?;
    let provenance_json = serde_json::json!({
        "source": "folder",
        "folder_slug": slug,
    })
    .to_string();
    let version = format!("{}@folder:{slug}", pkg.manifest.version);
    let revision_digest = format!("folder-{slug}");
    let blocks_json = serde_json::to_string(&pkg.blocks).map_err(|e| e.to_string())?;

    let mut conn = db_pool.acquire().await.map_err(|e| e.to_string())?;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;

    let res: Result<i64, String> = async {
        let existing_enabled: Option<i64> =
            sqlx::query_scalar("SELECT enabled FROM plugins WHERE id = ?")
                .bind(&pkg.manifest.id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(|e| e.to_string())?;
        let final_enabled = if enable {
            1
        } else {
            existing_enabled.unwrap_or(0)
        };

        sqlx::query(
            "INSERT INTO plugins (
                id, version, name, description, manifest_json, wasm_blob, enabled,
                revision_generation, cas_version, provenance_json, updated_at
             ) VALUES (?, ?, ?, ?, ?, X'', ?, 1, 1, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
             ON CONFLICT(id) DO UPDATE SET
                version = excluded.version,
                name = excluded.name,
                description = excluded.description,
                manifest_json = excluded.manifest_json,
                wasm_blob = X'',
                enabled = ?,
                revision_generation = plugins.revision_generation + 1,
                cas_version = plugins.cas_version + 1,
                provenance_json = excluded.provenance_json,
                last_error = NULL,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        )
        .bind(&pkg.manifest.id)
        .bind(&version)
        .bind(&pkg.manifest.name)
        .bind(&pkg.manifest.description)
        .bind(&manifest_json)
        .bind(final_enabled)
        .bind(&provenance_json)
        .bind(final_enabled)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;

        // Replace any prior folder revision row for this plugin_id to avoid dual UNIQUE collisions.
        sqlx::query(
            "DELETE FROM plugin_revisions
             WHERE plugin_id = ? AND (provenance_json LIKE '%\"source\":\"folder\"%' OR revision_digest = ?)",
        )
        .bind(&pkg.manifest.id)
        .bind(&revision_digest)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;

        let rev_id: i64 = sqlx::query_scalar(
            "INSERT INTO plugin_revisions (
                plugin_id, version, revision_digest, manifest_schema, manifest_json, blocks_json, provenance_json
             ) VALUES (?, ?, ?, ?, ?, ?, ?)
             RETURNING id",
        )
        .bind(&pkg.manifest.id)
        .bind(&version)
        .bind(&revision_digest)
        .bind(i64::from(pkg.manifest.manifest_schema))
        .bind(&manifest_json)
        .bind(&blocks_json)
        .bind(&provenance_json)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;

        sqlx::query("UPDATE plugins SET active_revision_id = ? WHERE id = ?")
            .bind(rev_id)
            .bind(&pkg.manifest.id)
            .execute(&mut *conn)
            .await
            .map_err(|e| e.to_string())?;

        let (provider_status, status_str) = if final_enabled == 1 {
            (opendash_core::registry::ProviderStatus::Active, "active")
        } else {
            (
                opendash_core::registry::ProviderStatus::ProviderInactive,
                "inactive",
            )
        };
        crate::storage::content::sync_plugin_cnt_declarations_in_tx(
            &mut conn,
            &pkg.manifest.id,
            &pkg.manifest.declarations,
        )
        .await
        .map_err(|e| e.1.to_string())?;

        let action_ids: Vec<String> = pkg.manifest.actions.iter().map(|a| a.id.clone()).collect();
        crate::storage::admin_extensions::sync_owner_in_conn(
            &mut conn,
            "plugin",
            &pkg.manifest.id,
            pkg.admin_extensions.as_ref(),
            status_str,
            &action_ids,
        )
        .await
        .map_err(|e| e.1.to_string())?;

        crate::storage::page::sync_owner_blocks_in_tx(
            &mut conn,
            "plugin",
            &pkg.manifest.id,
            provider_status,
            &revision_digest,
            &pkg.blocks,
        )
        .await
        .map_err(|e| e.1.to_string())?;

        Ok(rev_id)
    }
    .await;

    match res {
        Ok(rev_id) => {
            sqlx::query("COMMIT")
                .execute(&mut *conn)
                .await
                .map_err(|e| e.to_string())?;
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(rev_id)
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(err)
        }
    }
}

pub async fn list_plugins_with_folders(
    db_pool: &SqlitePool,
    plugins_root: &Path,
) -> Result<Vec<PluginSummary>, String> {
    let mut items = list_plugins(db_pool).await?;
    let prov_rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, provenance_json FROM plugins")
            .fetch_all(db_pool)
            .await
            .map_err(|e| e.to_string())?;
    let prov_map: BTreeMap<String, String> = prov_rows.into_iter().collect();

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for item in &mut items {
        seen_ids.insert(item.id.clone());
        if let Some(prov) = prov_map.get(&item.id)
            && let Some(slug) = parse_folder_provenance(prov)
        {
            item.source_kind = "folder".to_string();
            item.folder_slug = Some(slug);
        }
    }

    for folder in scan_folder_plugins(plugins_root) {
        let id = folder
            .manifest
            .as_ref()
            .map(|m| m.id.clone())
            .unwrap_or_else(|| folder.slug.clone());
        if seen_ids.contains(&id) {
            continue;
        }
        seen_ids.insert(id.clone());
        let (version, name, description, permissions) = if let Some(m) = folder.manifest {
            (m.version, m.name, m.description, m.permissions)
        } else {
            (
                "0.0.0".to_string(),
                folder.slug.clone(),
                String::new(),
                PluginPermissions::default(),
            )
        };
        items.push(PluginSummary {
            id,
            version,
            name,
            description,
            enabled: false,
            permissions,
            last_error: folder.load_error,
            installed_at: String::new(),
            updated_at: String::new(),
            active_revision_id: None,
            revision_generation: 0,
            cas_version: 0,
            source_kind: "folder".to_string(),
            folder_slug: Some(folder.slug),
        });
    }

    items.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(items)
}

pub async fn list_enabled_folder_plugins(
    db_pool: &SqlitePool,
) -> Result<Vec<(String, String, String)>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT p.id, p.provenance_json, p.version
           FROM plugins p
           LEFT JOIN installed_packages ip
             ON ip.kind = 'plugin' AND ip.package_id = p.id
          WHERE p.enabled = 1
            AND p.provenance_json LIKE '%\"source\":\"folder\"%'
            AND (ip.source_origin IS NULL OR ip.source_origin = 'folder')",
    )
    .fetch_all(db_pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, prov, ver)| parse_folder_provenance(&prov).map(|slug| (id, slug, ver)))
        .collect())
}

pub fn folder_plugin_digest(plugins_root: &Path, slug: &str) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let dir = plugins_root.join(slug);
    let manifest_bytes = fs::read(dir.join("manifest.json")).map_err(|e| e.to_string())?;
    let manifest = PluginManifest::from_json_str(&String::from_utf8_lossy(&manifest_bytes))?;
    if manifest.manifest_schema == 4 {
        let package = read_folder_plugin_package(plugins_root, slug)?;
        let files = package
            .accepted_files
            .ok_or("Missing validated schema 4 file map")?;
        return Ok(crate::storage::theme::compute_canonical_file_map_digest(&files).0);
    }
    let entry_bytes = fs::read(dir.join(&manifest.entrypoint)).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    hasher.update(&manifest_bytes);
    hasher.update(&entry_bytes);
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
