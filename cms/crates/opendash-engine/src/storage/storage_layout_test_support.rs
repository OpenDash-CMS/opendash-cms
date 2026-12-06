//! Real schema-0068 fixtures used by the offline migration regression suite.
#![cfg(test)]
use crate::error::ApiResult;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::{borrow::Cow, path::Path};

pub async fn legacy_site(root: &Path) -> ApiResult<String> {
    std::fs::create_dir_all(root.join("database")).unwrap();
    let db = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(root.join("database/opendash.sqlite"))
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await?;
    let base = super::migrator();
    let migrator = sqlx::migrate::Migrator {
        migrations: Cow::Owned(
            base.migrations
                .iter()
                .filter(|m| m.version < 69)
                .cloned()
                .collect(),
        ),
        ignore_missing: base.ignore_missing,
        locking: base.locking,
        no_tx: base.no_tx,
        table_name: base.table_name.clone(),
        create_schemas: base.create_schemas.clone(),
    };
    migrator
        .run(&db)
        .await
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?;
    let password = crate::auth::hash_password("Storage-Migration-Test-123!").unwrap();
    sqlx::query("INSERT INTO users(username,password_hash,role)VALUES('admin',?,'admin')")
        .bind(password)
        .execute(&db)
        .await?;
    sqlx::query("UPDATE bootstrap SET initialized=1 WHERE id=1")
        .execute(&db)
        .await?;
    let files = crate::builtin_themes::builtin_starter_theme_files();
    let (digest, hashes) = super::theme::compute_canonical_file_map_digest(&files);
    let manifest = String::from_utf8(files["theme.json"].clone()).unwrap();
    let pkg: opendash_core::theme::ThemeManifest = serde_json::from_str(&manifest)?;
    let dir = root.join("themes/revisions").join(&digest);
    for (name, bytes) in &files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    std::fs::write(dir.join(".complete"), &digest).unwrap();
    sqlx::query("INSERT INTO theme_packages(theme_id,display_name,source_format)VALUES(?,?,'v1')")
        .bind(&pkg.theme_id)
        .bind(&pkg.name)
        .execute(&db)
        .await?;
    sqlx::query("INSERT INTO theme_revisions(revision_id,theme_id,version,revision_digest,source_format,manifest_json,file_digests_json,provenance_json)VALUES('old-starter',?,?,?,'v1',?,?,'{}')").bind(&pkg.theme_id).bind(&pkg.version).bind(&digest).bind(&manifest).bind(serde_json::to_string(&hashes)?).execute(&db).await?;
    sqlx::query("UPDATE theme_active_selection SET revision_id='old-starter',version=7 WHERE id=1")
        .execute(&db)
        .await?;
    let manifest = include_str!("../../../../examples/plugins/plugin-js-example/manifest.json");
    let plugin: opendash_core::plugin::PluginManifest = serde_json::from_str(manifest)?;
    let plugin_files = std::collections::BTreeMap::from([
        ("manifest.json".to_string(), manifest.as_bytes().to_vec()),
        (
            "plugin.js".to_string(),
            include_bytes!("../../../../examples/plugins/plugin-js-example/plugin.js").to_vec(),
        ),
    ]);
    let plugin_digest = super::plugin::compute_plugin_revision_digest_with_l10n(
        manifest,
        &plugin_files["plugin.js"],
        None,
        None,
        None,
    );
    let plugin_dir = root.join("plugins/revisions").join(&plugin_digest);
    std::fs::create_dir_all(&plugin_dir).unwrap();
    for (n, b) in &plugin_files {
        std::fs::write(plugin_dir.join(n), b).unwrap();
    }
    std::fs::write(plugin_dir.join(".complete"), &plugin_digest).unwrap();
    sqlx::query("INSERT INTO plugins(id,version,name,description,manifest_json,wasm_blob,enabled,revision_generation,cas_version)VALUES(?,?,?,?,?,?,1,7,3)").bind(&plugin.id).bind(&plugin.version).bind(&plugin.name).bind(&plugin.description).bind(manifest).bind(&plugin_files["plugin.js"]).execute(&db).await?;
    let rev=sqlx::query("INSERT INTO plugin_revisions(plugin_id,version,revision_digest,manifest_schema,manifest_json,blocks_json)VALUES(?,?,?,3,?,'{}')").bind(&plugin.id).bind(&plugin.version).bind(&plugin_digest).bind(manifest).execute(&db).await?.last_insert_rowid();
    sqlx::query("UPDATE plugins SET active_revision_id=? WHERE id=?")
        .bind(rev)
        .bind(&plugin.id)
        .execute(&db)
        .await?;
    sqlx::query("INSERT INTO plugin_kv(owner_kind,plugin_id,key,value_json)VALUES('plugin',?,'customer-state','{\"retained\":true}')").bind(&plugin.id).execute(&db).await?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(8, 4)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let decoded = crate::media::decode_image(bytes.into_inner(), "image/png")?;
    let id = decoded.id.clone();
    let store = crate::media::MediaStore::new(root.join("uploads"));
    let stage = store.create_upload_staging_dir().await?;
    store.stage_image_bundle(&stage, &decoded).await?;
    // Media insertion uses legacy columns because this fixture predates 0069.
    sqlx::query("INSERT INTO media_assets(id,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height,kind,lifecycle_state,generation,version,content_sha256,variants_ready_version,title,alt_text)VALUES(?,'Phòng khách.png','image/png','png',?,8,4,8,4,'image','active',1,1,?,1,'Original title','Original alt')").bind(&id).bind(decoded.original.len()as i64).bind(&id).execute(&db).await?;
    store
        .promote_staged_image_bundle(&stage, &id, &decoded, 1)
        .await?;
    for v in &decoded.variants {
        let path = crate::media::MediaStore::variant_relative_path(&id, 1, v.spec, v.format)?;
        sqlx::query("INSERT INTO media_variants(media_id,version,spec,format,width,height,byte_size,relative_path,sha256)VALUES(?,1,?,?,?,?,?,?,?)").bind(&id).bind(v.spec.as_str()).bind(v.format.as_str()).bind(v.width as i64).bind(v.height as i64).bind(v.bytes.len()as i64).bind(path).bind(&v.sha256).execute(&db).await?;
    }
    sqlx::query("INSERT INTO content_entries(id,content_type_key,locale,translation_group_id,slug,title,values_json,publication_status)VALUES(901,'post',(SELECT code FROM site_locales WHERE is_default=1),'migration-draft','private-draft','Bản nháp giữ nguyên','{\"body\":\"<p>Private draft</p>\"}','draft')").execute(&db).await?;
    sqlx::query("INSERT INTO entry_revisions(entry_id,content_type_key,revision_number,content_hash,source,title,slug,values_json,entry_version)VALUES(901,'post',1,?,'create','Bản nháp giữ nguyên','private-draft','{\"body\":\"<p>Private draft</p>\"}',1)").bind("a".repeat(64)).execute(&db).await?;
    sqlx::query("INSERT INTO theme_option_values(theme_id,owner_kind,owner_id,option_key,value_json)VALUES('opendash-starter','theme','opendash-starter','retained-brand','\"Custom brand\"')").execute(&db).await?;
    let secret = root.join("database/secrets/plugins/plugin-js-example/retained.json");
    std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
    std::fs::write(secret, b"retained encrypted secret fixture").unwrap();
    db.close().await;
    Ok(id)
}
pub async fn retained_state(
    db: &sqlx::SqlitePool,
    id: &str,
) -> ApiResult<(String, String, String, i64, i64)> {
    let (title, alt): (String, String) =
        sqlx::query_as("SELECT title,alt_text FROM media_assets WHERE id=?")
            .bind(id)
            .fetch_one(db)
            .await?;
    let kv:String=sqlx::query_scalar("SELECT value_json FROM plugin_kv WHERE plugin_id='plugin-js-example' AND key='customer-state'").fetch_one(db).await?;
    let generation: i64 =
        sqlx::query_scalar("SELECT revision_generation FROM plugins WHERE id='plugin-js-example'")
            .fetch_one(db)
            .await?;
    let blobs: i64 =
        sqlx::query_scalar("SELECT length(wasm_blob) FROM plugins WHERE id='plugin-js-example'")
            .fetch_one(db)
            .await?;
    Ok((title, alt, kv, generation, blobs))
}
pub async fn insert_dirty_write(db: &sqlx::SqlitePool) -> ApiResult<()> {
    sqlx::query("UPDATE media_assets SET title='Changed after migration'")
        .execute(db)
        .await?;
    Ok(())
}
pub async fn history_count(db: &sqlx::SqlitePool) -> ApiResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM theme_revisions)+(SELECT count(*) FROM plugin_revisions)",
    )
    .fetch_one(db)
    .await?)
}

pub async fn retained_content(db: &sqlx::SqlitePool) -> ApiResult<(String, String, String, i64)> {
    Ok(sqlx::query_as("SELECT e.title,e.publication_status,v.value_json,(SELECT count(*) FROM entry_revisions WHERE entry_id=901) FROM content_entries e JOIN theme_option_values v ON v.option_key='retained-brand' WHERE e.id=901").fetch_one(db).await?)
}

pub async fn schema_object_count(db: &sqlx::SqlitePool) -> ApiResult<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM sqlite_schema")
        .fetch_one(db)
        .await?)
}

pub async fn convert_fixture_packages_to_legacy_folders(root: &Path) -> ApiResult<String> {
    let db =
        super::storage_layout::open_legacy_recovery(&root.join("database/opendash.sqlite")).await?;
    let digest: String = sqlx::query_scalar(
        "SELECT revision_digest FROM theme_revisions WHERE revision_id='old-starter'",
    )
    .fetch_one(&db)
    .await?;
    let theme = root.join("themes/legacy-theme");
    std::fs::rename(root.join("themes/revisions").join(&digest), &theme).unwrap();
    std::fs::remove_file(theme.join(".complete")).unwrap();
    sqlx::query("UPDATE theme_revisions SET revision_digest='folder-legacy-theme',provenance_json='{\"source\":\"folder\",\"folder_slug\":\"legacy-theme\"}'").execute(&db).await?;
    let plugin_digest: String =
        sqlx::query_scalar("SELECT revision_digest FROM plugin_revisions LIMIT 1")
            .fetch_one(&db)
            .await?;
    let plugin = root.join("plugins/legacy_plugin");
    std::fs::rename(root.join("plugins/revisions").join(plugin_digest), &plugin).unwrap();
    std::fs::remove_file(plugin.join(".complete")).unwrap();
    sqlx::query("UPDATE plugins SET provenance_json='{\"source\":\"folder\",\"folder_slug\":\"legacy_plugin\"}'").execute(&db).await?;
    sqlx::query("UPDATE plugin_revisions SET revision_digest='folder-legacy_plugin'")
        .execute(&db)
        .await?;
    db.close().await;
    Ok(format!("folder-legacy-theme-{}", &digest[..12]))
}

pub async fn begin_legacy_delete(root: &Path, id: &str) -> ApiResult<()> {
    let db =
        super::storage_layout::open_legacy_recovery(&root.join("database/opendash.sqlite")).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    super::media_lifecycle::tombstone_media_in_tx(&mut tx, id, 1, 1)
        .await
        .unwrap();
    tx.commit().await?;
    db.close().await;
    Ok(())
}

pub async fn plugin_cas(db: &sqlx::SqlitePool, id: &str) -> ApiResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT cas_version FROM plugins WHERE id=?")
            .bind(id)
            .fetch_one(db)
            .await?,
    )
}
pub async fn retained_plugin_kv(db: &sqlx::SqlitePool, id: &str) -> ApiResult<String> {
    Ok(sqlx::query_scalar(
        "SELECT value_json FROM plugin_kv WHERE plugin_id=? AND key='customer-state'",
    )
    .bind(id)
    .fetch_one(db)
    .await?)
}
