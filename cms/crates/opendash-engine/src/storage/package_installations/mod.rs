//! Authoritative current package descriptors and durable generation tombstones.
use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct InstalledPackage {
    pub kind: String,
    pub package_id: String,
    pub folder_slug: Option<String>,
    pub display_version: String,
    pub source_origin: String,
    pub manifest_json: String,
    pub file_digests_json: String,
    pub blocks_json: String,
    pub content_digest: Option<String>,
    pub install_generation: i64,
    pub availability: String,
    pub last_transaction_id: String,
    pub error_code: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageDraft {
    pub kind: String,
    pub package_id: String,
    pub folder_slug: String,
    pub display_version: String,
    pub source_origin: String,
    pub manifest_json: String,
    pub file_digests_json: String,
    pub blocks_json: String,
    pub content_digest: String,
}

#[derive(Debug, Clone, Default)]
pub struct PublishPackageOptions {
    pub feed_guard: Option<crate::storage::updates::feed_health::ApplyGuard>,
    pub allow_official_public_asset_expansion: bool,
    pub allow_adopt_existing_folder: bool,
    pub official_digest_update: Option<(String, Option<String>)>,
}

pub(super) fn serialize_theme_stored_blocks(
    pkg: &crate::theme::ThemePackage,
    block_policy: &crate::template_sec::ThemeUrlPolicy,
) -> ApiResult<String> {
    let sets = crate::theme::resolve_theme_field_sets_for_manifest(&pkg.manifest)
        .map_err(|e| ApiError::bad_request(e.summary))?;
    let blocks = crate::theme::collect_package_blocks_with_origins(
        &pkg.files,
        &pkg.manifest.theme_id,
        Some(block_policy),
        Some(&sets),
        crate::theme::PackageBlockOptions::for_theme(),
    )
    .map_err(ApiError::bad_request)?;
    let stored: std::collections::BTreeMap<_, _> = blocks
        .into_iter()
        .map(|b| {
            let key = b
                .schema
                .id
                .rsplit('/')
                .next()
                .unwrap_or(&b.schema.id)
                .to_owned();
            let sb = crate::storage::plugin::StoredBlock {
                schema: b.schema,
                template: b.template,
                field_set_origins: b.field_set_origins,
            };
            (key, sb)
        })
        .collect();
    Ok(serde_json::to_string(&stored)?)
}

pub(super) fn serialize_plugin_stored_blocks(
    pkg: &crate::plugin::PluginPackage,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
) -> ApiResult<String> {
    let origins: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        crate::theme::collect_package_blocks_with_origins(
            files,
            &pkg.manifest.id,
            None,
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .map(|items| {
            items
                .into_iter()
                .map(|b| (b.schema.id, b.field_set_origins))
                .collect()
        })
        .unwrap_or_default();
    let stored: std::collections::BTreeMap<_, _> = pkg
        .blocks
        .iter()
        .map(|(schema, template)| {
            let key = schema
                .id
                .rsplit('/')
                .next()
                .unwrap_or(&schema.id)
                .to_owned();
            let sb = crate::storage::plugin::StoredBlock {
                schema: schema.clone(),
                template: template.clone(),
                field_set_origins: origins.get(&schema.id).cloned().unwrap_or_default(),
            };
            (key, sb)
        })
        .collect();
    Ok(serde_json::to_string(&stored)?)
}

pub async fn find(db: &SqlitePool, kind: &str, id: &str) -> ApiResult<Option<InstalledPackage>> {
    Ok(
        sqlx::query_as("SELECT * FROM installed_packages WHERE kind=? AND package_id=?")
            .bind(kind)
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}
pub async fn find_by_folder_slug(
    db: &SqlitePool,
    kind: &str,
    slug: &str,
) -> ApiResult<Option<InstalledPackage>> {
    Ok(
        sqlx::query_as("SELECT * FROM installed_packages WHERE kind=? AND folder_slug=?")
            .bind(kind)
            .bind(slug)
            .fetch_optional(db)
            .await?,
    )
}

pub async fn list(db: &SqlitePool, kind: &str) -> ApiResult<Vec<InstalledPackage>> {
    Ok(sqlx::query_as("SELECT * FROM installed_packages WHERE kind=? AND availability!='removed' ORDER BY package_id").bind(kind).fetch_all(db).await?)
}
pub async fn save_in_tx(
    conn: &mut SqliteConnection,
    draft: &PackageDraft,
    expected: Option<i64>,
    tx_id: &str,
) -> ApiResult<InstalledPackage> {
    save_in_tx_with_options(
        conn,
        draft,
        expected,
        tx_id,
        &PublishPackageOptions::default(),
    )
    .await
}

pub async fn save_in_tx_with_options(
    conn: &mut SqliteConnection,
    draft: &PackageDraft,
    expected: Option<i64>,
    tx_id: &str,
    options: &PublishPackageOptions,
) -> ApiResult<InstalledPackage> {
    opendash_core::id::validate_package_id(&draft.package_id).map_err(ApiError::bad_request)?;
    if !matches!(draft.kind.as_str(), "theme" | "plugin")
        || !opendash_core::package_storage::valid_package_slug(&draft.folder_slug)
        || !opendash_core::backup::is_valid_sha256_hex(&draft.content_digest)
    {
        return Err(ApiError::bad_request("Invalid package descriptor"));
    }
    let previous: Option<InstalledPackage> =
        sqlx::query_as("SELECT * FROM installed_packages WHERE kind=? AND package_id=?")
            .bind(&draft.kind)
            .bind(&draft.package_id)
            .fetch_optional(&mut *conn)
            .await?;
    if previous.as_ref().is_some_and(|p| {
        p.availability != "removed" && p.folder_slug.as_deref() != Some(draft.folder_slug.as_str())
    }) {
        return Err(ApiError::conflict("Package folder identity changed"));
    }
    let current = previous.as_ref().map_or(0, |p| p.install_generation);
    if expected.unwrap_or(0) != current {
        return Err(ApiError::precondition_failed("Package generation changed"));
    }
    if draft.kind == "plugin"
        && !options.allow_official_public_asset_expansion
        && let Some(installed) = previous.as_ref().filter(|p| p.availability != "removed")
        && !(draft.source_origin == "folder" && installed.source_origin == "folder")
    {
        use opendash_core::plugin::PluginManifest;
        let (_, after) = PluginManifest::from_json_with_package_assets(&draft.manifest_json)
            .map_err(ApiError::bad_request)?;
        if !after.is_empty() {
            let (_, before) =
                PluginManifest::from_json_with_package_assets(&installed.manifest_json)
                    .map_err(ApiError::bad_request)?;
            if after.iter().any(|path| !before.contains(path)) {
                return Err(ApiError::conflict(
                    "Plugin public assets expanded; uninstall and explicitly reinstall the reviewed package",
                ));
            }
        }
    }
    let next = current
        .checked_add(1)
        .ok_or_else(|| ApiError::conflict("Package generation exhausted"))?;
    if previous
        .as_ref()
        .is_none_or(|p| p.availability == "removed")
    {
        super::updates::forget_package(conn, &draft.kind, &draft.package_id).await?;
    }
    let collision: Option<String> = sqlx::query_scalar("SELECT package_id FROM installed_packages WHERE kind=? AND lower(folder_slug)=lower(?) AND package_id!=?").bind(&draft.kind).bind(&draft.folder_slug).bind(&draft.package_id).fetch_optional(&mut *conn).await?;
    if collision.is_some() {
        return Err(ApiError::conflict("Package folder identity conflict"));
    }
    sqlx::query("INSERT INTO installed_packages(kind,package_id,folder_slug,display_version,source_origin,manifest_json,file_digests_json,blocks_json,content_digest,install_generation,availability,last_transaction_id) VALUES(?,?,?,?,?,?,?,?,?,?,'ready',?) ON CONFLICT(kind,package_id) DO UPDATE SET folder_slug=excluded.folder_slug,display_version=excluded.display_version,source_origin=excluded.source_origin,manifest_json=excluded.manifest_json,file_digests_json=excluded.file_digests_json,blocks_json=excluded.blocks_json,content_digest=excluded.content_digest,install_generation=excluded.install_generation,availability='ready',last_transaction_id=excluded.last_transaction_id,error_code=NULL,updated_at=datetime('now')")
        .bind(&draft.kind).bind(&draft.package_id).bind(&draft.folder_slug).bind(&draft.display_version).bind(&draft.source_origin).bind(&draft.manifest_json).bind(&draft.file_digests_json).bind(&draft.blocks_json).bind(&draft.content_digest).bind(next).bind(tx_id).execute(&mut *conn).await?;
    Ok(
        sqlx::query_as("SELECT * FROM installed_packages WHERE kind=? AND package_id=?")
            .bind(&draft.kind)
            .bind(&draft.package_id)
            .fetch_one(conn)
            .await?,
    )
}
pub async fn remove_in_tx(
    conn: &mut SqliteConnection,
    kind: &str,
    id: &str,
    expected: i64,
    tx_id: &str,
) -> ApiResult<InstalledPackage> {
    let next = expected
        .checked_add(1)
        .ok_or_else(|| ApiError::conflict("Package generation exhausted"))?;
    let done=sqlx::query("UPDATE installed_packages SET folder_slug=NULL,manifest_json='{}',file_digests_json='{}',blocks_json='{}',content_digest=NULL,availability='removed',install_generation=?,last_transaction_id=?,updated_at=datetime('now') WHERE kind=? AND package_id=? AND install_generation=?").bind(next).bind(tx_id).bind(kind).bind(id).bind(expected).execute(&mut *conn).await?;
    super::updates::forget_package(conn, kind, id).await?;
    if done.rows_affected() != 1 {
        return Err(ApiError::precondition_failed("Package generation changed"));
    }
    Ok(
        sqlx::query_as("SELECT * FROM installed_packages WHERE kind=? AND package_id=?")
            .bind(kind)
            .bind(id)
            .fetch_one(conn)
            .await?,
    )
}

mod lifecycle;
pub use lifecycle::*;
mod official_updates;
pub use official_updates::*;
