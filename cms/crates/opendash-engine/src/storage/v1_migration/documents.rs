//! Compare persisted ASTs and serialized bodies against the registered V1 blocks.
use super::*;
use crate::storage::{builder, overrides, page, storage_layout};
use opendash_core::builder::{BuilderContextTarget, BuilderDocument, validate_preview_document};
use std::future::poll_fn;
pub(super) async fn check(root: &Path) -> Result<()> {
    let path = root.join(DB);
    let mut c = readonly(&path).await?;
    let mut reader = readonly(&path).await?;
    let catalog = page::load_unified_block_catalog_in_conn(&mut c)
        .await
        .map_err(|_| "block_catalog")?;
    let mut bodies=sqlx::query_as::<_,(String,i64,String)>(
 "WITH docs AS (
 SELECT e.content_type_key AS kind,d.entry_id IS NULL AS from_body,
 CASE WHEN d.entry_id IS NOT NULL THEN d.document_json
 WHEN e.content_type_key!='pattern' THEN json_extract(e.values_json,'$.body') END AS payload
 FROM content_entries e LEFT JOIN entry_builder_documents d ON d.entry_id=e.id
 WHERE e.trashed_at IS NULL)
 SELECT kind,from_body,payload FROM docs WHERE NOT from_body OR (typeof(payload)='text' AND instr(payload,'<!-- od:')>0)"
 ).fetch(&mut reader);
    while let Some(row) = poll_fn(|cx| bodies.as_mut().poll_next(cx)).await {
        let (content_type, from_body, raw) = row.map_err(|_| "builder_body")?;
        let doc = if from_body == 1 {
            let parsed =
                opendash_core::builder_blocks::parse_blocks_lenient_with_schemas(&raw, &catalog);
            require(
                !parsed.had_recovery && parsed.diagnostics.is_empty(),
                "builder_parse",
            )?;
            parsed.document
        } else {
            BuilderDocument::from_json(raw.as_bytes()).map_err(|_| "builder_document")?
        };
        let ctx = if content_type == "pattern" {
            BuilderContextTarget::Pattern
        } else {
            BuilderContextTarget::EntryBody { content_type }
        };
        validate_preview_document(&doc, &catalog, &ctx, None, true)
            .map_err(|_| "builder_blocks")?;
        builder::validate_media_refs_in_tx(&mut c, &doc)
            .await
            .map_err(|_| "builder_media")?;
    }
    drop(bodies);
    let mut rows = sqlx::query_as::<_, (String, String, String)>(
        "SELECT canonical_target_key,ast_json,base_theme_scope FROM template_overrides",
    )
    .fetch(&mut reader);
    while let Some(row) = poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
        let (key, raw, scope) = row.map_err(|_| "override_row")?;
        let target = overrides::target_from_key(&key).map_err(|_| "override_target")?;
        let doc = overrides::decode_layout_payload(&raw, overrides::layout_region(&target))
            .map_err(|_| "override_payload")?;
        let manifest:Option<String>=sqlx::query_scalar("SELECT manifest_json FROM installed_packages WHERE kind='theme' AND package_id=? AND availability='ready'").bind(scope).fetch_optional(&mut c).await.map_err(|_|"override_theme")?;
        let manifest = manifest
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|_| "override_manifest")?;
        let ctx = crate::theme::builder_context_for_manifest(&target, manifest.as_ref());
        validate_preview_document(&doc, &catalog, &ctx, None, true)
            .map_err(|_| "override_blocks")?;
        builder::validate_media_refs_in_tx(&mut c, &doc)
            .await
            .map_err(|_| "override_media")?;
    }
    let pool = storage_layout::open_read_only(&path)
        .await
        .map_err(|_| "secret_store")?;
    let refs = crate::storage::media_refs::collect_referenced_extension_secret_refs(&pool)
        .await
        .map_err(|_| "extension_refs")?;
    pool.close().await;
    for item in refs {
        let dir = root
            .join("database/secrets")
            .join(item.owner_subdir)
            .join(item.package_id);
        crate::secrets::SecretStore::for_plugin_dir(dir)
            .read_plugin_secret(&item.secret_ref)
            .map_err(|_| "extension_secret")?;
    }
    Ok(())
}
