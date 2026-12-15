use super::*;
use crate::{
    secrets::{AuthSecretStore, SecretStore},
    storage,
};
use sqlx::SqlitePool;
type Files = BTreeMap<String, String>;

pub(crate) async fn packages(root: &Path, files: &Files, version: i64) -> Result<i64> {
    let mut db = readonly(&root.join(DB)).await?;
    let mut changed = 0;
    for name in files.keys() {
        if name.starts_with("database/")
            && name != DB
            && name != "database/README.md"
            && !name.starts_with("database/secrets/")
        {
            let mut aux = readonly(&root.join(name)).await?;
            let sig = fingerprint(&mut aux).await?;
            require(
                number(&mut aux, "PRAGMA user_version".into()).await? == 0,
                "sidecar_version",
            )?;
            match name.as_str() {
                "database/activity.db" => require(
                    matches!(
                        sig.as_str(),
                        "eba378e278b9325e6ea59a94e59f4950ac92dd4d1da8949d4c5517c80cf4f569"
                            | "1b1ddb945196a8ebbcf8e5f5c76c6b2bc886d5bafba9e80a2a7ec4f8c710c30d"
                            | "bcb39b34cfb454ddc2437a6c28b6148d1aff8cf920f56a76e7025dce1b5b0fee"
                    ),
                    "activity_schema",
                )?,
                "database/plugins/opendash-hub.db" => {
                    require(
                        sig == "c618e378b28e1a97a602822095a056347715a4e2fd50250b83a73386b2766e39",
                        "plugin_schema",
                    )?;
                    require(number(&mut db,"SELECT count(*) FROM installed_packages WHERE kind='plugin' AND package_id='opendash-hub' AND availability='ready'".into()).await?==1,"sidecar_owner")?;
                }
                _ => return Err("unknown_database"),
            }
            integrity(&mut aux).await?;
        }
    }
    let rows=sqlx::query_as::<_,(String,String,String,String,Option<String>,String)>("SELECT kind,package_id,source_origin,availability,folder_slug,file_digests_json FROM installed_packages").fetch(&mut db);
    let mut rows = rows;
    while let Some(row) = std::future::poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
        let (kind, id, origin, status, folder, raw) = row.map_err(|_| "package_row")?;
        if status == "removed" {
            require(folder.is_none(), "removed_folder")?;
            continue;
        }
        let slug = folder.ok_or("missing_folder")?;
        require(
            !slug.is_empty()
                && !slug.contains(['/', '&', '#', '\\'])
                && !matches!(slug.as_str(), "." | ".."),
            "package_path",
        )?;
        let prefix = format!("{kind}s/{slug}/");
        let folder = root.join(&prefix);
        let expected: Files = serde_json::from_str(&raw).map_err(|_| "package_map")?;
        if kind == "theme" {
            let payload =
                crate::theme::load_theme_files_from_dir(&folder).map_err(|_| "theme_files")?;
            let (_, actual) = storage::theme::compute_canonical_file_map_digest(&payload);
            let pkg = crate::theme::validate_theme_files(payload).map_err(|_| "invalid_theme")?;
            require(pkg.manifest.theme_id == id, "theme_identity")?;
            if origin == "builtin" {
                require(
                    crate::builtin_themes::is_builtin_theme_id(&id),
                    "builtin_identity",
                )?;
            }
            if origin == "folder" && actual != expected {
                require(version != 1, "folder_metadata")?;
                changed += 1;
            } else {
                require(actual == expected, "immutable_theme_digest")?;
            }
        } else {
            let pkg = crate::plugin::PluginPackage::from_dir_default_engine(&folder)
                .map_err(|_| "plugin_manifest")?;
            let payload = pkg.accepted_files.ok_or("plugin_schema")?;
            let (_, actual) = storage::theme::compute_canonical_file_map_digest(&payload);
            require(
                pkg.manifest.id == id && pkg.manifest.manifest_schema == 4 && actual == expected,
                "plugin_identity",
            )?;
        }
    }
    drop(rows);
    let mut media=sqlx::query_as::<_,(String,Option<String>)>("SELECT original_relative_path,thumbnail_relative_path FROM media_assets WHERE lifecycle_state='active'").fetch(&mut db);
    while let Some(row) = std::future::poll_fn(|cx| media.as_mut().poll_next(cx)).await {
        let (orig, thumb) = row.map_err(|_| "media_location")?;
        for path in std::iter::once(orig).chain(thumb) {
            require(
                files.contains_key(&format!("uploads/{path}")),
                "missing_media",
            )?;
        }
    }
    drop(media);
    let base = root.join("database/secrets");
    if version >= 80 || version == 1 {
        let auth = AuthSecretStore::new(base.join("auth"));
        for id in sqlx::query_scalar::<_, String>(
            "SELECT totp_secret_ref FROM users WHERE totp_enabled=1",
        )
        .fetch_all(&mut db)
        .await
        .map_err(|_| "auth_ref")?
        {
            auth.read_totp_secret(&id).map_err(|_| "auth_secret")?;
        }
    }
    let smtp = SecretStore::new(base.join("smtp"));
    let sql = if version == 72 {
        "SELECT secret_ref FROM site_smtp_settings WHERE secret_ref IS NOT NULL"
    } else {
        "SELECT secret_ref FROM site_smtp_settings WHERE secret_ref IS NOT NULL UNION SELECT secret_ref FROM contact_form_sheet_configs WHERE secret_ref IS NOT NULL"
    };
    for id in sqlx::query_scalar::<_, String>(sql)
        .fetch_all(&mut db)
        .await
        .map_err(|_| "smtp_ref")?
    {
        smtp.read_smtp_secret(&id).map_err(|_| "smtp_secret")?;
    }
    super::documents::check(root).await?;
    Ok(changed)
}
pub(super) async fn sync_folder_hashes(db: &SqlitePool, root: &Path) -> Result<()> {
    let rows:Vec<(String,String)>=sqlx::query_as("SELECT package_id,folder_slug FROM installed_packages WHERE kind='theme' AND availability='ready' AND source_origin='folder'").fetch_all(db).await.map_err(|_|"folder_theme")?;
    for (id, slug) in rows {
        let payload = crate::theme::load_theme_files_from_dir(&root.join("themes").join(slug))
            .map_err(|_| "theme_files")?;
        let (digest, files) = storage::theme::compute_canonical_file_map_digest(&payload);
        let raw = serde_json::to_string(&files).map_err(|_| "theme_files")?;
        sqlx::query("UPDATE installed_packages SET file_digests_json=?,content_digest=? WHERE kind='theme' AND package_id=? AND source_origin='folder'").bind(raw).bind(digest).bind(id).execute(db).await.map_err(|_|"folder_sync")?;
    }
    Ok(())
}
