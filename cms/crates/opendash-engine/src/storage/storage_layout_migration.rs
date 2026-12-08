//! SQL and canonical database snapshots for offline layout conversion.
use crate::{
    error::{ApiError, ApiResult},
    storage_migration::MigrationPlan,
};
use sha2::{Digest, Sha256};
use sqlx::{Column, Row, SqlitePool, TypeInfo, ValueRef};

pub async fn site_timezone(db: &SqlitePool) -> ApiResult<String> {
    Ok(
        sqlx::query_scalar("SELECT timezone FROM site_general_settings WHERE id=1")
            .fetch_optional(db)
            .await?
            .unwrap_or_else(|| "UTC".into()),
    )
}
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
pub async fn snapshot_digest(db: &SqlitePool) -> ApiResult<String> {
    let mut sha = Sha256::new();
    let objects: Vec<(String, String, String)> =
        sqlx::query_as("SELECT type,name,COALESCE(sql,'') FROM sqlite_schema ORDER BY type,name")
            .fetch_all(db)
            .await?;
    for (kind, name, sql) in &objects {
        for v in [kind, name, sql] {
            sha.update((v.len() as u64).to_le_bytes());
            sha.update(v.as_bytes());
        }
    }
    for (_, table, _) in objects.iter().filter(|(kind, _, _)| kind == "table") {
        let cols = sqlx::query(sqlx::AssertSqlSafe(format!(
            "PRAGMA table_info({})",
            quoted(table)
        )))
        .fetch_all(db)
        .await?;
        let columns: Vec<String> = cols.iter().map(|r| r.get::<String, _>("name")).collect();
        if columns.is_empty() {
            continue;
        }
        let ordering = columns
            .iter()
            .map(|c| format!("typeof({0}),quote({0})", quoted(c)))
            .collect::<Vec<_>>()
            .join(",");
        let mut offset = 0i64;
        loop {
            let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
                "SELECT * FROM {} ORDER BY {} LIMIT 16 OFFSET ?",
                quoted(table),
                ordering
            )))
            .bind(offset)
            .fetch_all(db)
            .await?;
            if rows.is_empty() {
                break;
            }
            for row in &rows {
                sha.update([0xff]);
                for i in 0..row.len() {
                    let raw = row.try_get_raw(i)?;
                    let ty = raw.type_info().name().to_owned();
                    if raw.is_null() {
                        sha.update([0]);
                        continue;
                    }
                    match ty.as_str() {
                        "INTEGER" => {
                            sha.update([1]);
                            sha.update(row.try_get::<i64, _>(i)?.to_le_bytes());
                        }
                        "REAL" => {
                            sha.update([2]);
                            sha.update(row.try_get::<f64, _>(i)?.to_bits().to_le_bytes());
                        }
                        "BLOB" => {
                            let b: Vec<u8> = row.try_get(i)?;
                            sha.update([3]);
                            sha.update((b.len() as u64).to_le_bytes());
                            sha.update(b);
                        }
                        _ => {
                            let v: String = row.try_get(i)?;
                            sha.update([4]);
                            sha.update((v.len() as u64).to_le_bytes());
                            sha.update(v.as_bytes());
                        }
                    }
                }
            }
            offset += rows.len() as i64;
        }
    }
    Ok(format!("{:x}", sha.finalize()))
}
pub async fn commit_layout(db: &SqlitePool, plan: &MigrationPlan) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let format: i64 = sqlx::query_scalar("SELECT format FROM site_storage_layout WHERE id=1")
        .fetch_one(&mut *tx)
        .await?;
    if format != 1 {
        return Err(ApiError::conflict("Layout already switched"));
    }
    for pkg in &plan.packages {
        let p = crate::storage::package_installations::save_in_tx(
            &mut tx,
            &pkg.draft,
            None,
            &plan.run_id,
        )
        .await?;
        let generation = std::cmp::max(
            p.install_generation,
            pkg.old_generation
                .checked_add(1)
                .ok_or_else(|| ApiError::conflict("Generation overflow"))?,
        );
        sqlx::query(
            "UPDATE installed_packages SET install_generation=? WHERE kind=? AND package_id=?",
        )
        .bind(generation)
        .bind(&p.kind)
        .bind(&p.package_id)
        .execute(&mut *tx)
        .await?;
        if p.kind == "plugin" {
            sqlx::query("UPDATE plugins SET wasm_blob=X'',revision_generation=?,active_revision_id=?,cas_version=cas_version+1,provenance_json=?,enabled=? WHERE id=?").bind(generation).bind(generation).bind(serde_json::json!({"source":"folder","folder_slug":pkg.draft.folder_slug}).to_string()).bind(pkg.enabled).bind(&p.package_id).execute(&mut *tx).await?;
        }
    }
    for media in &plan.media {
        crate::storage::storage_layout::set_location(&mut tx, &media.id, &media.location).await?;
        let base = media
            .location
            .original_relative_path
            .rsplit_once('.')
            .ok_or_else(|| ApiError::internal("Missing media extension"))?
            .0;
        sqlx::query("UPDATE media_variants SET relative_path=? || '-' || spec || '.' || CASE format WHEN 'jpeg' THEN 'jpg' ELSE format END WHERE media_id=? AND version=(SELECT version FROM media_assets WHERE id=?)").bind(base).bind(&media.id).bind(&media.id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM media_variants WHERE media_id=? AND version!=(SELECT version FROM media_assets WHERE id=?)").bind(&media.id).bind(&media.id).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE theme_active_selection SET theme_id=?,revision_id=NULL,version=version+1 WHERE id=1").bind(&plan.selected_theme).execute(&mut *tx).await?;
    sqlx::query("UPDATE site_storage_layout SET format=2,run_id=?,phase='cleanup_pending',manifest_relative_path=?,manifest_sha256=? WHERE id=1").bind(&plan.run_id).bind(format!("runtime/storage-migration/{}/manifest.json",plan.run_id)).bind(crate::storage_migration::digest_json(plan)?).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
pub async fn finish_layout(db: &SqlitePool, run: &str) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("UPDATE plugins SET active_revision_id=NULL,wasm_blob=X''")
        .execute(&mut *tx)
        .await?;
    // Current plugin readers join by package ID; pointers are retired after cleanup.
    sqlx::query("DELETE FROM plugin_revisions")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM theme_revisions")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE site_storage_layout SET phase='complete' WHERE id=1 AND format=2 AND run_id=?",
    )
    .bind(run)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
pub async fn initialize_new_layout(db: &SqlitePool) -> ApiResult<()> {
    initialize_new_layout_with_bootstrap(db, None, None).await
}

pub async fn initialize_new_layout_with_bootstrap(
    db: &SqlitePool,
    bootstrap_lang: Option<&str>,
    bootstrap_title: Option<&str>,
) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("UPDATE site_storage_layout SET format=2 WHERE id=1")
        .execute(&mut *tx)
        .await?;
    let effective_locale = if let Some(raw_lang) = bootstrap_lang {
        match crate::storage::settings::apply_single_locale_content_language_in_conn(
            &mut tx, raw_lang, true,
        )
        .await?
        {
            crate::storage::settings::SingleLocaleSwitchOutcome::Unchanged(code)
            | crate::storage::settings::SingleLocaleSwitchOutcome::Switched(code) => {
                let base_code = code.split('-').next().unwrap_or(&code);
                if let Some(opt) = opendash_core::i18n::CMS_LANGUAGE_CATALOG
                    .iter()
                    .find(|opt| (opt.code == code || opt.code == base_code) && opt.installed)
                {
                    sqlx::query(
                        "UPDATE site_general_settings
                         SET cms_locale = ?, version = version + 1
                         WHERE id = 1",
                    )
                    .bind(opt.code)
                    .execute(&mut *tx)
                    .await?;
                }
                Some(code)
            }
            crate::storage::settings::SingleLocaleSwitchOutcome::ReservedLanguage(msg) => {
                return Err(ApiError::unprocessable(msg));
            }
            crate::storage::settings::SingleLocaleSwitchOutcome::MultiLocaleConflict
            | crate::storage::settings::SingleLocaleSwitchOutcome::OrphanedLocaleConflict => {
                return Err(ApiError::conflict(
                    "Cannot apply bootstrap content_language on non-single-locale database.",
                ));
            }
        }
    } else {
        None
    };
    if let Some(raw_title) = bootstrap_title {
        let clean_title = raw_title.trim();
        let target_locale = match effective_locale {
            Some(code) => code,
            None => sqlx::query_scalar::<_, String>(
                "SELECT code FROM site_locales WHERE is_default = 1 AND deleted_at IS NULL LIMIT 1",
            )
            .fetch_one(&mut *tx)
            .await?,
        };
        sqlx::query(
            "UPDATE site_general_settings
             SET site_title = ?, version = version + 1
             WHERE id = 1",
        )
        .bind(clean_title)
        .execute(&mut *tx)
        .await?;
        let cur_tagline: String = sqlx::query_scalar::<_, String>(
            "SELECT tagline FROM site_general_settings_locales WHERE locale = ?",
        )
        .bind(&target_locale)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or_default();
        sqlx::query(
            "INSERT INTO site_general_settings_locales (locale, site_title, tagline, version)
             VALUES (?, ?, ?, 2)
             ON CONFLICT(locale) DO UPDATE SET
                 site_title = excluded.site_title,
                 version = site_general_settings_locales.version + 1",
        )
        .bind(&target_locale)
        .bind(clean_title)
        .bind(&cur_tagline)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
pub async fn layout_status(db: &SqlitePool) -> ApiResult<(i64, Option<String>, String)> {
    Ok(
        sqlx::query_as("SELECT format,run_id,phase FROM site_storage_layout WHERE id=1")
            .fetch_one(db)
            .await?,
    )
}

pub async fn verify_integrity(db: &SqlitePool) -> ApiResult<()> {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(db)
        .await?;
    if integrity != "ok"
        || !sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(db)
            .await?
            .is_empty()
    {
        return Err(ApiError::conflict("Database integrity check failed"));
    }
    Ok(())
}

pub async fn detach_restored_run(db: &SqlitePool) -> ApiResult<()> {
    sqlx::query("UPDATE site_storage_layout SET run_id=NULL,phase='idle',manifest_relative_path=NULL,manifest_sha256=NULL WHERE id=1 AND format=2").execute(db).await?;
    Ok(())
}

/// Compare all user-owned rows with the immutable pre-upgrade snapshot. Only
/// explicitly derived/runtime bookkeeping columns may change during cutover.
pub async fn verify_preserved_data(
    db_path: &std::path::Path,
    reference: &std::path::Path,
) -> ApiResult<()> {
    use sqlx::Connection;
    let reference = crate::paths::sqlite_open_path(reference);
    let mut conn = sqlx::SqliteConnection::connect_with(
        &sqlx::sqlite::SqliteConnectOptions::new()
            .filename(crate::paths::sqlite_open_path(db_path))
            .read_only(true),
    )
    .await?;
    sqlx::query("ATTACH DATABASE ? AS reference_snapshot")
        .bind(reference.to_string_lossy().as_ref())
        .execute(&mut conn)
        .await?;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM reference_snapshot.sqlite_schema WHERE type='table' ORDER BY name",
    )
    .fetch_all(&mut conn)
    .await?;
    for table in tables {
        if matches!(
            table.as_str(),
            "_sqlx_migrations"
                | "theme_active_selection"
                | "theme_revisions"
                | "plugin_revisions"
                | "sqlite_sequence"
                | "builder_block_definitions"
                | "plugin_entry_projections"
        ) || table.starts_with("entry_search_fts")
        {
            continue;
        }
        let columns = sqlx::query(sqlx::AssertSqlSafe(format!(
            "PRAGMA reference_snapshot.table_info({})",
            quoted(&table)
        )))
        .fetch_all(&mut conn)
        .await?;
        let mut names: Vec<String> = columns
            .into_iter()
            .map(|r| r.get::<String, _>("name"))
            .collect();
        if table == "plugins" {
            names.retain(|n| {
                !matches!(
                    n.as_str(),
                    "wasm_blob"
                        | "revision_generation"
                        | "active_revision_id"
                        | "cas_version"
                        | "provenance_json"
                )
            });
        }
        if table == "media_variants" {
            names.retain(|n| n != "relative_path");
        }
        if names.is_empty() {
            continue;
        }
        let fields = names
            .iter()
            .map(|n| quoted(n))
            .collect::<Vec<_>>()
            .join(",");
        let filter = if table == "media_variants" {
            " WHERE version=(SELECT version FROM reference_snapshot.media_assets a WHERE a.id=media_id)"
        } else {
            ""
        };
        let (left, right) = if table == "content_types" {
            let select_exprs = names
                .iter()
                .map(|n| {
                    if n == "definition_json" {
                        "CASE WHEN \"key\" = 'post' AND \"owner_kind\" = 'core' AND json_type(\"definition_json\", '$.settings.supports') = 'array' THEN json_set(\"definition_json\", '$.settings.supports', COALESCE((SELECT json_group_array(je.value) FROM json_each(\"definition_json\", '$.settings.supports') je WHERE je.value != 'excerpt'), json('[]'))) ELSE \"definition_json\" END AS \"definition_json\""
                            .to_owned()
                    } else {
                        quoted(n)
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            (
                format!(
                    "SELECT {fields},count(*) FROM (SELECT {select_exprs} FROM main.{} ) GROUP BY {fields}",
                    quoted(&table)
                ),
                format!(
                    "SELECT {fields},count(*) FROM (SELECT {select_exprs} FROM reference_snapshot.{} ) GROUP BY {fields}",
                    quoted(&table)
                ),
            )
        } else {
            (
                format!(
                    "SELECT {fields},count(*) FROM main.{}{filter} GROUP BY {fields}",
                    quoted(&table)
                ),
                format!(
                    "SELECT {fields},count(*) FROM reference_snapshot.{}{filter} GROUP BY {fields}",
                    quoted(&table)
                ),
            )
        };
        // Identifiers come from the validated compiled schema and are quoted in full.
        let changed:i64=sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT EXISTS(SELECT * FROM ({left} EXCEPT {right})) OR EXISTS(SELECT * FROM ({right} EXCEPT {left}))"))).fetch_one(&mut conn).await?;
        if changed != 0 {
            return Err(ApiError::conflict(format!(
                "Preserved data changed during migration: {table}"
            )));
        }
    }
    conn.close().await?;
    Ok(())
}
