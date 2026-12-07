use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use opendash_core::{
    builder::BlockNode,
    builder_blocks::parse_blocks_to_builder_document,
    cloud_library::{
        CloudCatalogCategoryV1, CloudCatalogCollectionV1, CloudCatalogIndexV1, CloudCatalogItemV1,
        CloudExportMetaInput, CloudTemplateAssetV1, CloudTemplateKind, MAX_CLOUD_INDEX_BYTES,
        MAX_CLOUD_ITEM_BYTES, MAX_CLOUD_TOTAL_ASSETS_BYTES, build_verified_export_package,
        extract_cloud_media_ids_and_rewrite, sanitize_cloud_export_slug, validate_catalog_index,
    },
    hub::{
        HUB_CURRENT_POINTER_FILE, HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR, HubCloudSyncReport,
        HubTemplateWarningDto, valid_hub_generation_id,
    },
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{
    cloud_feed_base_dir, ensure_safe_dir_tree, new_cloud_generation_id, now_utc_rfc3339_secs,
    random_hex_id, read_pointer_file, set_dir_permissions_public, set_file_permissions_public,
    swap_feed_generation_pointers,
};
use crate::{
    error::{ApiError, ApiResult},
    media::MAX_MEDIA_BYTES,
    package_fs::{
        ensure_safe_parent_dirs, io_error, rename, sync_directory_chain, write_file_atomic,
    },
    state::AppState,
    storage::hub::{
        find_active_image_by_id, load_hub_publisher_state, load_published_cloud_templates_for_feed,
        save_hub_publisher_state,
    },
};

fn ext_for_image_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "image/webp" => Some("webp"),
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        _ => None,
    }
}

fn parse_tags_csv(raw: Option<&str>) -> Vec<String> {
    let Some(csv) = raw else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for piece in csv.split(',') {
        let norm = sanitize_cloud_export_slug(piece);
        if norm.is_empty() || norm == "template" && piece.trim() != "template" {
            continue;
        }
        let clean = piece.trim().to_ascii_lowercase();
        let valid_token = clean
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !clean.is_empty()
            && !clean.starts_with('-')
            && !clean.ends_with('-')
            && !clean.contains("--");
        let token = if valid_token { clean } else { norm };
        if seen.insert(token.clone()) {
            out.push(token);
            if out.len() >= 12 {
                break;
            }
        }
    }
    out
}

fn collect_block_stats_recursive(
    nodes: &[BlockNode],
    count: &mut u16,
    required_blocks: &mut BTreeSet<String>,
) {
    for node in nodes {
        *count = count.saturating_add(1);
        required_blocks.insert(node.block_id.clone());
        collect_block_stats_recursive(&node.children, count, required_blocks);
    }
}

async fn read_active_image_bytes(
    state: &AppState,
    media_id: &str,
) -> ApiResult<(String, Vec<u8>, &'static str)> {
    let asset = find_active_image_by_id(&state.db, media_id)
        .await?
        .ok_or_else(|| ApiError::unprocessable("Referenced image asset not found or inactive."))?;
    let ext = ext_for_image_mime(&asset.mime_type)
        .ok_or_else(|| ApiError::unprocessable("Unsupported cloud image MIME type."))?;
    let lease = state.media_store.acquire_read_lease(&asset.id).await?;
    let located = state.media_store.for_asset(&asset)?;
    let bytes = located
        .read_with_lease(&lease, &asset.id, &asset.extension, false)
        .await?;
    drop(lease);
    if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
        return Err(ApiError::unprocessable(
            "Image asset exceeds Cloud Library 8 MiB limit.",
        ));
    }
    Ok((asset.mime_type, bytes, ext))
}

fn write_stage_file(root: &Path, rel: &str, bytes: &[u8]) -> ApiResult<()> {
    let dest = root.join(rel);
    ensure_safe_parent_dirs(root, &dest)?;
    write_file_atomic(&dest, bytes)?;
    set_file_permissions_public(&dest)?;
    Ok(())
}

pub async fn sync_cloud_feed_from_db(state: &AppState) -> ApiResult<HubCloudSyncReport> {
    let dirty_seq = state.hooks.current_cloud_feed_dirty_seq();
    let snapshot = load_published_cloud_templates_for_feed(&state.db).await?;
    let mut conn = state.db.acquire().await?;
    let block_catalog = crate::storage::page::load_unified_block_catalog_in_conn(&mut conn).await?;
    drop(conn);

    let mut categories: Vec<CloudCatalogCategoryV1> = snapshot
        .categories
        .iter()
        .map(|c| CloudCatalogCategoryV1 {
            key: c.slug.clone(),
            label: c.name.clone(),
            description: c.description.clone(),
        })
        .collect();
    let collections: Vec<CloudCatalogCollectionV1> = snapshot
        .collections
        .iter()
        .map(|c| CloudCatalogCollectionV1 {
            key: c.slug.clone(),
            label: c.name.clone(),
            description: c.description.clone(),
        })
        .collect();
    let known_collection_slugs: BTreeSet<String> =
        collections.iter().map(|c| c.key.clone()).collect();

    let mut staged_files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut index_items: Vec<CloudCatalogItemV1> = Vec::new();
    let mut warnings: Vec<HubTemplateWarningDto> = Vec::new();

    for row in &snapshot.templates {
        let push_warn = |warnings: &mut Vec<HubTemplateWarningDto>, msg: String| {
            warnings.push(HubTemplateWarningDto {
                entry_id: row.entry_id,
                slug: row.slug.clone(),
                title: row.title.clone(),
                message: msg,
            });
        };

        let raw_body = row
            .values
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if raw_body.trim().is_empty() {
            push_warn(
                &mut warnings,
                "Template has empty Studio Builder document.".to_owned(),
            );
            continue;
        }
        let parsed = match parse_blocks_to_builder_document(raw_body) {
            Ok(doc) => doc,
            Err(err) => {
                push_warn(&mut warnings, format!("Unreadable Builder AST: {err}"));
                continue;
            }
        };
        let template_kind = match row
            .values
            .get("template_kind")
            .and_then(Value::as_str)
            .map(str::trim)
        {
            Some("section") => CloudTemplateKind::Section,
            _ => CloudTemplateKind::Page,
        };
        let (rewritten_doc, extracted_media) = match extract_cloud_media_ids_and_rewrite(
            &parsed.document,
            template_kind,
            Some(&block_catalog),
        ) {
            Ok(v) => v,
            Err(err) => {
                push_warn(
                    &mut warnings,
                    format!("Non-portable blocks or media: {err}"),
                );
                continue;
            }
        };

        let category = row
            .category_slug
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "general".to_owned());
        if !categories.iter().any(|c| c.key == category) {
            categories.push(CloudCatalogCategoryV1 {
                key: category.clone(),
                label: if category == "general" {
                    "General".to_owned()
                } else {
                    category.clone()
                },
                description: None,
            });
        }
        let collection = row
            .collection_slug
            .clone()
            .filter(|s| known_collection_slugs.contains(s));
        let tags = parse_tags_csv(row.values.get("tags_csv").and_then(Value::as_str));
        let description = row
            .values
            .get("excerpt")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(500).collect::<String>());
        let min_cms_version = row
            .values
            .get("min_cms_version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| Some(env!("CARGO_PKG_VERSION").to_owned()));

        let mut total_asset_bytes = 0usize;
        let mut package_assets = Vec::with_capacity(extracted_media.len());
        let mut asset_blobs: Vec<(String, Vec<u8>)> = Vec::with_capacity(extracted_media.len());
        let mut asset_failed = false;

        for (asset_key, media_id) in extracted_media {
            match read_active_image_bytes(state, &media_id).await {
                Ok((mime, bytes, ext)) => {
                    total_asset_bytes = total_asset_bytes.saturating_add(bytes.len());
                    if total_asset_bytes > MAX_CLOUD_TOTAL_ASSETS_BYTES {
                        push_warn(
                            &mut warnings,
                            "Template assets exceed 48 MiB budget.".to_owned(),
                        );
                        asset_failed = true;
                        break;
                    }
                    let sha256 = format!("{:x}", Sha256::digest(&bytes));
                    let rel_url = format!("assets/{sha256}.{ext}");
                    package_assets.push(CloudTemplateAssetV1 {
                        key: asset_key,
                        url: rel_url.clone(),
                        sha256,
                        mime_type: mime,
                        filename: Some(format!("{}-{}.{ext}", row.slug, asset_blobs.len() + 1)),
                        title: None,
                        alt: None,
                    });
                    asset_blobs.push((rel_url, bytes));
                }
                Err(err) => {
                    push_warn(&mut warnings, format!("Asset '{media_id}': {}", err.1));
                    asset_failed = true;
                    break;
                }
            }
        }
        if asset_failed {
            continue;
        }

        let mut preview_url = None;
        if let Some(feat_id) = row
            .values
            .get("featured_image")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            match read_active_image_bytes(state, feat_id).await {
                Ok((_mime, bytes, ext)) => {
                    let rel = format!("previews/{}.{ext}", row.slug);
                    asset_blobs.push((rel.clone(), bytes));
                    preview_url = Some(rel);
                }
                Err(err) => {
                    push_warn(&mut warnings, format!("Featured preview image: {}", err.1));
                    continue;
                }
            }
        }

        let mut mobile_preview_url = None;
        if let Some(mob_id) = row
            .values
            .get("mobile_preview")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            match read_active_image_bytes(state, mob_id).await {
                Ok((_mime, bytes, ext)) => {
                    let rel = format!("previews/{}-mobile.{ext}", row.slug);
                    asset_blobs.push((rel.clone(), bytes));
                    mobile_preview_url = Some(rel);
                }
                Err(err) => {
                    push_warn(&mut warnings, format!("Mobile preview image: {}", err.1));
                    continue;
                }
            }
        }

        let meta = CloudExportMetaInput {
            slug: row.slug.clone(),
            title: row.title.clone(),
            kind: template_kind,
            category: category.clone(),
            collection: collection.clone(),
            tags: tags.clone(),
            description: description.clone(),
            min_cms_version: min_cms_version.clone(),
        };
        let package = match build_verified_export_package(
            meta,
            rewritten_doc,
            package_assets,
            Some(&block_catalog),
        ) {
            Ok(pkg) => pkg,
            Err(err) => {
                push_warn(&mut warnings, format!("Package validation failed: {err}"));
                continue;
            }
        };
        let mut pkg_bytes = serde_json::to_vec_pretty(&package)?;
        pkg_bytes.push(b'\n');
        if pkg_bytes.len() > MAX_CLOUD_ITEM_BYTES {
            push_warn(
                &mut warnings,
                "Serialized item JSON exceeds 2 MiB.".to_owned(),
            );
            continue;
        }
        let item_sha = format!("{:x}", Sha256::digest(&pkg_bytes));
        let item_rel = format!("items/{}.json", row.slug);

        let mut block_count = 0u16;
        let mut required_blocks = BTreeSet::new();
        collect_block_stats_recursive(
            &package.document.blocks,
            &mut block_count,
            &mut required_blocks,
        );

        index_items.push(CloudCatalogItemV1 {
            slug: row.slug.clone(),
            title: package.title.clone(),
            kind: template_kind,
            category,
            collection,
            tags,
            description,
            preview_url,
            mobile_preview_url,
            item_url: item_rel.clone(),
            block_count,
            required_blocks: required_blocks.into_iter().collect(),
            min_cms_version,
            content_sha256: item_sha,
            updated_at: Some(row.updated_at.clone()),
        });
        staged_files.push((item_rel, pkg_bytes));
        staged_files.extend(asset_blobs);
    }

    let generated_at = now_utc_rfc3339_secs();
    let index = CloudCatalogIndexV1 {
        schema_version: opendash_core::cloud_library::CLOUD_LIBRARY_SCHEMA_VERSION,
        generated_at: generated_at.clone(),
        categories: categories.clone(),
        collections: collections.clone(),
        items: index_items,
    };
    validate_catalog_index(&index)
        .map_err(|err| ApiError::unprocessable(format!("Cloud catalog validation error: {err}")))?;

    let mut index_bytes = serde_json::to_vec_pretty(&index)?;
    index_bytes.push(b'\n');
    if index_bytes.len() > MAX_CLOUD_INDEX_BYTES {
        return Err(ApiError::unprocessable(
            "Cloud catalog index.json exceeds 2 MiB.",
        ));
    }
    let mut cats_bytes = serde_json::to_vec_pretty(&categories)?;
    cats_bytes.push(b'\n');
    let mut cols_bytes = serde_json::to_vec_pretty(&collections)?;
    cols_bytes.push(b'\n');

    let mut canonical_index = index.clone();
    canonical_index.generated_at.clear();
    let mut content_hasher = Sha256::new();
    content_hasher.update(serde_json::to_vec(&canonical_index)?);
    for (rel, bytes) in &staged_files {
        content_hasher.update(rel.as_bytes());
        content_hasher.update(b"\0");
        content_hasher.update(Sha256::digest(bytes));
    }
    let feed_content_sha = format!("{:x}", content_hasher.finalize());

    staged_files.push(("index.json".to_owned(), index_bytes));
    staged_files.push(("categories.json".to_owned(), cats_bytes));
    staged_files.push(("collections.json".to_owned(), cols_bytes));
    staged_files.push((
        ".feed-content-sha256".to_owned(),
        format!("{feed_content_sha}\n").into_bytes(),
    ));

    let gen_id = new_cloud_generation_id()?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let feed_dir = cloud_feed_base_dir(&site_root);
    let releases_dir = feed_dir.join(HUB_RELEASES_DIR);
    let stage_dir = releases_dir.join(format!(".staging-{}", random_hex_id(6)?));
    let final_gen_dir = releases_dir.join(&gen_id);
    let site_root_stage = site_root.clone();
    let releases_dir_stage = releases_dir.clone();
    let feed_dir_stage = feed_dir.clone();
    let stage_dir_worker = stage_dir.clone();
    let stage_cleanup = stage_dir;

    let stage_write_res = tokio::task::spawn_blocking(move || -> ApiResult<PathBuf> {
        ensure_safe_dir_tree(&site_root_stage, &stage_dir_worker)?;
        if let Some(cloud_root) = feed_dir_stage.parent() {
            set_dir_permissions_public(cloud_root)?;
        }
        set_dir_permissions_public(&feed_dir_stage)?;
        set_dir_permissions_public(&releases_dir_stage)?;
        set_dir_permissions_public(&stage_dir_worker)?;
        let mut seen = BTreeSet::new();
        for (rel, bytes) in staged_files {
            if seen.insert(rel.clone()) {
                write_stage_file(&stage_dir_worker, &rel, &bytes)?;
            }
        }
        sync_directory_chain(&stage_dir_worker, &releases_dir_stage)?;
        Ok(stage_dir_worker)
    })
    .await
    .map_err(|_| ApiError::internal("Cloud feed staging failed."))?;

    if let Err(err) = stage_write_res {
        let _ = fs::remove_dir_all(&stage_cleanup);
        return Err(err);
    }

    let publish_res = async {
        let _lease = state.coordinator.admit_mutation()?;
        let _hub_guard = state.coordinator.lock_hub().await;

        if let Some(cur_id) = read_pointer_file(&feed_dir, HUB_CURRENT_POINTER_FILE) {
            let cur_hash_path = feed_dir
                .join(HUB_RELEASES_DIR)
                .join(&cur_id)
                .join(".feed-content-sha256");
            if let Ok(existing_hash) = fs::read_to_string(&cur_hash_path)
                && existing_hash.trim() == feed_content_sha
            {
                let _ = fs::remove_dir_all(&stage_cleanup);
                state.hooks.mark_cloud_feed_synced_up_to(dirty_seq);
                return Ok(HubCloudSyncReport {
                    generation: cur_id,
                    published_count: index.items.len(),
                    skipped_warnings: warnings,
                });
            }
        }

        rename(&stage_cleanup, &final_gen_dir).map_err(io_error)?;
        set_dir_permissions_public(&final_gen_dir)?;
        swap_feed_generation_pointers(&site_root, &feed_dir, &gen_id)?;

        // Prune older cloud generations besides CURRENT & PREV
        let prev = read_pointer_file(&feed_dir, HUB_PREV_POINTER_FILE);
        if let Ok(entries) = fs::read_dir(feed_dir.join(HUB_RELEASES_DIR)) {
            for entry in entries.flatten() {
                let file_name = entry.file_name();
                if let Some(name) = file_name.to_str()
                    && valid_hub_generation_id(name)
                    && name != gen_id
                    && prev.as_deref() != Some(name)
                {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }

        let mut pub_state = load_hub_publisher_state(&state.db).await?;
        pub_state.last_cloud_sync_at = Some(generated_at);
        pub_state.last_cloud_warnings = warnings.clone();
        save_hub_publisher_state(&state.db, &pub_state).await?;
        state.hooks.mark_cloud_feed_synced_up_to(dirty_seq);

        Ok(HubCloudSyncReport {
            generation: gen_id,
            published_count: index.items.len(),
            skipped_warnings: warnings,
        })
    }
    .await;

    if publish_res.is_err() {
        let _ = fs::remove_dir_all(&stage_cleanup);
    }
    publish_res
}
