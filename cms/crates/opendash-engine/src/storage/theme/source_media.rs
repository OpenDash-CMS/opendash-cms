//! Capture source once under the package gate. Overrides and provider changes
//! replay this snapshot in the same writer transaction, without filesystem I/O.
use super::{
    source_media_graph::{self as graph, Catalog, Graph},
    *,
};
use sqlx::SqliteConnection;

type Generation = (String, String, String, i64);
async fn generation(conn: &mut SqliteConnection) -> ApiResult<Option<Generation>> {
    Ok(sqlx::query_as("SELECT r.theme_id,r.revision_id,r.revision_digest,a.version FROM runtime_theme_selection a JOIN runtime_theme_revisions r ON r.revision_id=a.revision_id WHERE a.id=1")
 .fetch_optional(conn).await?)
}
pub async fn refresh_theme_source_media(db: &SqlitePool, root: &Path) -> ApiResult<()> {
    let _guard = crate::package_fs::gate().read().await;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    Box::pin(refresh(&mut tx, root)).await?;
    tx.commit().await?;
    Ok(())
}

pub(in crate::storage) async fn clear(conn: &mut SqliteConnection) -> ApiResult<()> {
    sqlx::query("DELETE FROM theme_media_generation")
        .execute(&mut *conn)
        .await?;
    store(conn, Graph::default()).await
}

pub(in crate::storage) async fn refresh(conn: &mut SqliteConnection, root: &Path) -> ApiResult<()> {
    sqlx::query("DELETE FROM theme_media_generation")
        .execute(&mut *conn)
        .await?;
    let Some(expected) = generation(conn).await? else {
        return store(conn, Graph::default()).await;
    };
    let (tid, rid, digest, version) = &expected;
    if crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.dev_theme_root().is_some()) {
        return store(conn, Graph::default()).await;
    }
    invalidate_live_theme_cache(Some(root), None);
    let Some(theme) = verified_source(conn, root, tid, rid, digest).await? else {
        return store(conn, Graph::default()).await;
    };
    let catalog = crate::storage::page::load_unified_block_catalog_in_conn(conn).await?;
    let sources = graph::capture(&theme, &catalog)?;
    if generation(conn).await?.as_ref() != Some(&expected) {
        return Err(ApiError::precondition_failed(
            "Theme changed during media indexing",
        ));
    }
    sqlx::query("INSERT INTO theme_media_generation VALUES (1,?,?,?,?,?)")
        .bind(tid)
        .bind(rid)
        .bind(digest)
        .bind(version)
        .bind(serde_json::to_string(&sources)?)
        .execute(&mut *conn)
        .await?;
    project(conn, sources, &catalog, &theme.manifest).await
}

pub(in crate::storage) async fn replay(conn: &mut SqliteConnection) -> ApiResult<()> {
    let Some((raw,manifest))=sqlx::query_as::<_,(String,String)>("SELECT g.sources_json,r.manifest_json FROM theme_media_generation g JOIN runtime_theme_selection a ON a.id=g.id AND a.version=g.selection_version AND a.revision_id=g.revision_id JOIN runtime_theme_revisions r ON r.revision_id=g.revision_id AND r.theme_id=g.theme_id AND r.revision_digest=g.digest")
 .fetch_optional(&mut *conn).await? else{return Ok(())};
    let catalog = crate::storage::page::load_unified_block_catalog_in_conn(conn).await?;
    project(
        conn,
        serde_json::from_str(&raw)?,
        &catalog,
        &serde_json::from_str(&manifest)?,
    )
    .await
}
async fn project(
    conn: &mut SqliteConnection,
    mut sources: graph::Sources,
    catalog: &Catalog,
    manifest: &ThemeManifest,
) -> ApiResult<()> {
    if crate::storage::settings::is_commerce_enabled_in_conn(conn).await?
        && !sources.contains_key("archive:type:product")
    {
        sources.insert(
            "archive:type:product".to_owned(),
            graph::virtual_commerce_shop_source(),
        );
    }
    for layout in opendash_core::theme::core_page_layouts() {
        let key = format!("page_layout:{}", layout.key);
        if !sources.contains_key(&key) {
            sources.insert(
                key,
                graph::core_page_layout_source(layout, catalog, manifest)?,
            );
        }
    }
    let rows=sqlx::query_as::<_,(String,i64,i64,String)>("SELECT canonical_target_key,id,version,ast_json FROM template_overrides WHERE base_theme_scope=?")
 .bind(&manifest.theme_id).fetch_all(&mut *conn).await?;
    let overrides = rows
        .into_iter()
        .map(|(key, id, v, raw)| (key, (id, v, raw)))
        .collect();
    store(conn, Graph::build(sources, overrides, catalog, manifest)?).await
}
async fn store(conn: &mut SqliteConnection, g: Graph) -> ApiResult<()> {
    // Fixed number of SQL statements even for shared parts and large fan-out.
    macro_rules! replace {
        ($table:literal,$rows:expr,$columns:literal) => {{
            sqlx::query(concat!("DELETE FROM ", $table))
                .execute(&mut *conn)
                .await?;
            sqlx::query(concat!(
                "INSERT INTO ",
                $table,
                " SELECT ",
                $columns,
                " FROM json_each(?)"
            ))
            .bind(serde_json::to_string(&$rows)?)
            .execute(&mut *conn)
            .await?;
        }};
    }
    replace!(
        "theme_media_nodes",
        g.nodes,
        "json_extract(value,'$[0]'),json_extract(value,'$[1]'),json_extract(value,'$[2]'),json_extract(value,'$[3]'),json_extract(value,'$[4]')"
    );
    replace!(
        "theme_media_paths",
        g.paths,
        "json_extract(value,'$[0]'),json_extract(value,'$[1]')"
    );
    replace!(
        "theme_media_edges",
        g.edges,
        "json_extract(value,'$[0]'),json_extract(value,'$[1]')"
    );
    replace!(
        "theme_media_links",
        g.links,
        "json_extract(value,'$[0]'),json_extract(value,'$[1]'),json_extract(value,'$[2]'),json_extract(value,'$[3]')"
    );
    replace!(
        "theme_media_patterns",
        g.patterns,
        "json_extract(value,'$[0]'),json_extract(value,'$[1]')"
    );
    Ok(())
}

/// Verify the registered bytes *before* loading. Runtime assembly can compile PO
/// catalogs to MO and normalize incomplete extensions. Its digest is not the
/// package digest. The caller already holds the package gate (possibly for write).
pub(in crate::storage) async fn verified_source(
    conn: &mut SqliteConnection,
    root: &Path,
    tid: &str,
    rid: &str,
    digest: &str,
) -> ApiResult<Option<ActiveTheme>> {
    if !rid.starts_with("current:") && !rid.starts_with("folder:") {
        return Ok(Box::pin(load_active_theme_guarded(conn, root, None))
            .await?
            .filter(|t| {
                t.revision_id == rid
                    && t.revision_digest == digest
                    && t.manifest.theme_id == tid
                    && !t.is_preview_theme
            }));
    }
    let Some(row) = sqlx::query_as::<_, RevisionRow>(
        "SELECT revision_id, theme_id, version, revision_digest, source_format,
                manifest_json,file_digests_json,provenance_json,created_at
         FROM runtime_theme_revisions WHERE revision_id=? AND theme_id=? AND revision_digest=?",
    )
    .bind(rid)
    .bind(tid)
    .bind(digest)
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    let revision = row_to_revision(row)?;
    let Some(slug) =
        active_folder_slug_for_revision(conn, rid, tid, &revision.provenance_json).await
    else {
        return Ok(None);
    };
    let Ok(files) = read_folder_theme_files(root, &slug) else {
        return Ok(None);
    };
    let (actual, hashes) = compute_canonical_file_map_digest(&files);
    if (rid.starts_with("current:") && actual != digest)
        || (rid.starts_with("folder:") && revision.file_digests != hashes)
    {
        eprintln!("Theme media: selected files do not match the installed revision");
        return Ok(None);
    }
    let Ok(bundle) =
        super::live_bundle_builder::build_live_bundle_from_files(files, &slug, tid, actual)
    else {
        return Ok(None);
    };
    Ok(Some(active_theme_from_bundle(revision, &bundle)))
}
