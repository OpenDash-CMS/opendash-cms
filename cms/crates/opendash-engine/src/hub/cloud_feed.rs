use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read as _,
    path::{Path, PathBuf},
};

use opendash_core::{
    builder::{BlockNode, BuilderDocument},
    builder_blocks::parse_blocks_to_builder_document,
    cloud_library::{
        CloudCatalogCategoryV1, CloudCatalogCollectionV1, CloudCatalogIndexV1, CloudCatalogItemV1,
        CloudExportMetaInput, CloudTemplateAssetV1, CloudTemplateKind, CloudTemplatePackageRawV1,
        MAX_CLOUD_INDEX_BYTES, MAX_CLOUD_ITEM_BYTES, MAX_CLOUD_TOTAL_ASSETS_BYTES,
        build_verified_export_package, extract_cloud_media_ids_and_rewrite, parse_template_package,
        rewrite_document_media_placeholders, sanitize_cloud_export_slug, validate_catalog_index,
        validate_template_package_assets,
    },
    hub::{
        HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR, HubCloudSyncReport, HubTemplateImportResult,
        HubTemplateWarningDto, valid_hub_generation_id, valid_sha256_lower,
    },
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{
    cloud_feed_base_dir, new_cloud_generation_id, now_utc_rfc3339_secs, random_hex_id,
    read_pointer_file, set_dir_permissions_public, set_file_permissions_public,
    swap_feed_generation_pointers,
};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    media::{MAX_MEDIA_BYTES, upload_image_bytes_for_host},
    package_fs::{ensure_safe_parent_dirs, io_error, rename, sync_directory_chain, write_file_atomic},
    state::AppState,
    storage::hub::{
        HubTemplateImportDraftInput, find_active_image_by_id, find_active_image_by_sha256,
        load_hub_publisher_state, load_published_cloud_templates_for_feed, save_hub_publisher_state,
        upsert_imported_cloud_template_draft,
    },
};

const MAX_CLOUD_IMPORT_ZIP_BYTES: usize = 52 * 1024 * 1024;
const MAX_CLOUD_IMPORT_ZIP_ENTRIES: usize = 256;

fn ext_for_image_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "image/webp" => Some("webp"),
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        _ => None,
    }
}

fn mime_for_image_ext(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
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
            push_warn(&mut warnings, "Template has empty Studio Builder document.".to_owned());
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
                push_warn(&mut warnings, format!("Non-portable blocks or media: {err}"));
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
            push_warn(&mut warnings, "Serialized item JSON exceeds 2 MiB.".to_owned());
            continue;
        }
        let item_sha = format!("{:x}", Sha256::digest(&pkg_bytes));
        let item_rel = format!("items/{}.json", row.slug);

        let mut block_count = 0u16;
        let mut required_blocks = BTreeSet::new();
        collect_block_stats_recursive(&package.document.blocks, &mut block_count, &mut required_blocks);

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

    staged_files.push(("index.json".to_owned(), index_bytes));
    staged_files.push(("categories.json".to_owned(), cats_bytes));
    staged_files.push(("collections.json".to_owned(), cols_bytes));

    let gen_id = new_cloud_generation_id()?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let feed_dir = cloud_feed_base_dir(&site_root);
    let releases_dir = feed_dir.join(HUB_RELEASES_DIR);
    let stage_dir = releases_dir.join(format!(".staging-{}", random_hex_id(6)?));
    let final_gen_dir = releases_dir.join(&gen_id);
    let releases_dir_stage = releases_dir.clone();
    let feed_dir_stage = feed_dir.clone();
    let stage_dir_worker = stage_dir.clone();
    let stage_cleanup = stage_dir;

    let stage_write_res = tokio::task::spawn_blocking(move || -> ApiResult<PathBuf> {
        ensure_safe_parent_dirs(&releases_dir_stage, &stage_dir_worker)?;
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

        rename(&stage_cleanup, &final_gen_dir).map_err(io_error)?;
        set_dir_permissions_public(&final_gen_dir)?;
        swap_feed_generation_pointers(&feed_dir, &gen_id)?;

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

struct ParsedImportCloudZip {
    meta: CloudExportMetaInput,
    tags: Vec<String>,
    raw_doc: BuilderDocument,
    assets: Vec<(CloudTemplateAssetV1, Vec<u8>)>,
    featured_preview: Option<(String, Vec<u8>)>,
    mobile_preview: Option<(String, Vec<u8>)>,
}

fn parse_cloud_import_zip(raw_zip: &[u8]) -> ApiResult<ParsedImportCloudZip> {
    if raw_zip.is_empty() || raw_zip.len() > MAX_CLOUD_IMPORT_ZIP_BYTES {
        return Err(ApiError::bad_request(
            "Cloud ZIP is empty or exceeds 52 MiB limit.",
        ));
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(raw_zip))
        .map_err(|_| ApiError::bad_request("Invalid Cloud ZIP archive."))?;
    if archive.is_empty() || archive.len() > MAX_CLOUD_IMPORT_ZIP_ENTRIES {
        return Err(ApiError::bad_request("Cloud ZIP entry count out of bounds."));
    }

    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut total_uncompressed = 0usize;
    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|_| ApiError::bad_request("Corrupt entry in Cloud ZIP."))?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|_| ApiError::bad_request("Cloud ZIP contains non-UTF-8 entry name."))?;
        let raw_name = entry_name.strip_prefix("./").unwrap_or(&entry_name).to_owned();
        if raw_name.is_empty()
            || raw_name.starts_with('/')
            || raw_name.contains('\\')
            || raw_name.contains('\0')
            || raw_name.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(ApiError::bad_request("Unsafe path in Cloud ZIP."));
        }
        if entry.unix_mode().is_some_and(|m| (m & 0o170000) == 0o120000) {
            return Err(ApiError::bad_request("Symlinks forbidden in Cloud ZIP."));
        }
        let cap = if raw_name.ends_with(".json") {
            MAX_CLOUD_ITEM_BYTES
        } else {
            MAX_MEDIA_BYTES
        };
        let mut limited = (&mut entry).take((cap + 1) as u64);
        let mut buf = Vec::new();
        limited.read_to_end(&mut buf).map_err(io_error)?;
        if buf.len() > cap {
            return Err(ApiError::bad_request(format!(
                "ZIP entry '{raw_name}' exceeds size limit."
            )));
        }
        total_uncompressed = total_uncompressed
            .checked_add(buf.len())
            .filter(|&sum| sum <= MAX_CLOUD_IMPORT_ZIP_BYTES)
            .ok_or_else(|| ApiError::bad_request("Cloud ZIP decompressed total exceeds limit."))?;
        files.insert(raw_name, buf);
    }

    let item_meta: Option<CloudCatalogItemV1> = files
        .get("item.json")
        .map(|b| serde_json::from_slice(b))
        .transpose()
        .map_err(|e| ApiError::bad_request(format!("Malformed item.json: {e}")))?;

    let package_entry_name = if files.contains_key("package.json") {
        Some("package.json".to_owned())
    } else {
        files
            .keys()
            .find(|k| k.starts_with("items/") && k.ends_with(".json"))
            .cloned()
    }
    .ok_or_else(|| ApiError::bad_request("Cloud ZIP missing items/<slug>.json or package.json."))?;

    let pkg_raw: CloudTemplatePackageRawV1 = serde_json::from_slice(&files[&package_entry_name])
        .map_err(|e| ApiError::bad_request(format!("Invalid template JSON: {e}")))?;
    let pkg = parse_template_package(pkg_raw, env!("CARGO_PKG_VERSION"))
        .map_err(|e| ApiError::unprocessable(e.to_string()))?;
    validate_template_package_assets(&pkg, None)
        .map_err(|e| ApiError::unprocessable(e.to_string()))?;

    let mut total_asset_bytes = 0usize;
    let mut assets = Vec::with_capacity(pkg.assets.len());
    for asset in &pkg.assets {
        let rel = asset.url.strip_prefix("./").unwrap_or(&asset.url);
        let bytes = files
            .get(rel)
            .ok_or_else(|| ApiError::unprocessable(format!("Missing asset bytes for '{}'.", asset.url)))?
            .clone();
        if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
            return Err(ApiError::unprocessable("Asset file exceeds 8 MiB limit."));
        }
        total_asset_bytes = total_asset_bytes
            .checked_add(bytes.len())
            .filter(|&s| s <= MAX_CLOUD_TOTAL_ASSETS_BYTES)
            .ok_or_else(|| ApiError::unprocessable("Total assets exceed 48 MiB."))?;
        let sha = format!("{:x}", Sha256::digest(&bytes));
        if sha != asset.sha256 {
            return Err(ApiError::unprocessable(format!(
                "SHA-256 mismatch on Cloud ZIP asset '{}'.",
                asset.url
            )));
        }
        assets.push((asset.clone(), bytes));
    }

    let find_preview = |prefix_url: Option<&str>, suffix: &str| -> Option<(String, Vec<u8>)> {
        if let Some(rel) = prefix_url
            && let Some(bytes) = files.get(rel)
        {
            return Some((rel.clone_to_string_key(), bytes.clone()));
        }
        for ext in ["webp", "png", "jpg", "jpeg"] {
            let candidate = format!("previews/{}{}.{ext}", pkg.slug, suffix);
            if let Some(bytes) = files.get(&candidate) {
                return Some((candidate, bytes.clone()));
            }
        }
        None
    };
    let _ = find_preview;

    let featured_preview = item_meta
        .as_ref()
        .and_then(|m| m.preview_url.as_deref())
        .and_then(|rel| files.get(rel).map(|b| (rel.to_owned(), b.clone())))
        .or_else(|| {
            ["webp", "png", "jpg", "jpeg"].into_iter().find_map(|ext| {
                let path = format!("previews/{}.{ext}", pkg.slug);
                files.get(&path).map(|b| (path, b.clone()))
            })
        });
    let mobile_preview = item_meta
        .as_ref()
        .and_then(|m| m.mobile_preview_url.as_deref())
        .and_then(|rel| files.get(rel).map(|b| (rel.to_owned(), b.clone())))
        .or_else(|| {
            ["webp", "png", "jpg", "jpeg"].into_iter().find_map(|ext| {
                let path = format!("previews/{}-mobile.{ext}", pkg.slug);
                files.get(&path).map(|b| (path, b.clone()))
            })
        });

    let tags = item_meta
        .as_ref()
        .map(|m| m.tags.clone())
        .unwrap_or_default();

    Ok(ParsedImportCloudZip {
        meta: CloudExportMetaInput {
            slug: pkg.slug,
            title: pkg.title,
            kind: pkg.kind,
            category: pkg.category,
            collection: pkg.collection,
            tags: tags.clone(),
            description: pkg.description,
            min_cms_version: pkg.min_cms_version,
        },
        tags,
        raw_doc: pkg.document,
        assets,
        featured_preview,
        mobile_preview,
    })
}

trait CloneToStringKey {
    fn clone_to_string_key(&self) -> String;
}
impl CloneToStringKey for str {
    fn clone_to_string_key(&self) -> String {
        self.to_owned()
    }
}

async fn sideload_or_reuse_image(
    state: &AppState,
    bytes: Vec<u8>,
    declared_mime: &str,
    hint: &str,
    title: Option<&str>,
    alt: Option<&str>,
) -> ApiResult<(String, bool)> {
    let sha = format!("{:x}", Sha256::digest(&bytes));
    if !valid_sha256_lower(&sha) {
        return Err(ApiError::unprocessable("Invalid media SHA-256."));
    }
    if let Some(existing_id) = find_active_image_by_sha256(&state.db, &sha).await? {
        return Ok((existing_id, true));
    }
    let uploaded = upload_image_bytes_for_host(
        &state.db,
        &state.media_store,
        &state.coordinator,
        bytes,
        declared_mime,
        hint,
        title,
        alt,
        false,
    )
    .await?;
    Ok((uploaded.id, false))
}

pub async fn import_cloud_template_zip(
    state: &AppState,
    actor: &SessionContext,
    raw_zip: Vec<u8>,
) -> ApiResult<HubTemplateImportResult> {
    let _permit = state
        .coordinator
        .hub_upload_sem()
        .acquire()
        .await
        .map_err(|_| ApiError::service_unavailable("Hub import queue closed."))?;

    let parsed = tokio::task::spawn_blocking(move || parse_cloud_import_zip(&raw_zip))
        .await
        .map_err(|_| ApiError::internal("Cloud ZIP parser panicked."))??;

    // Require cloud_template CPT before sideloading any images.
    let _ = crate::storage::hub::require_hub_cpt_declared(&state.db, "cloud_template").await?;

    let mut media_map = BTreeMap::new();
    let mut imported_assets = 0usize;
    let mut reused_assets = 0usize;

    for (asset, bytes) in parsed.assets {
        let hint = asset
            .filename
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&asset.url);
        let (id, reused) = sideload_or_reuse_image(
            state,
            bytes,
            &asset.mime_type,
            hint,
            asset.title.as_deref(),
            asset.alt.as_deref(),
        )
        .await?;
        if reused {
            reused_assets += 1;
        } else {
            imported_assets += 1;
        }
        media_map.insert(asset.key, id);
    }

    let featured_image_id = if let Some((path, bytes)) = parsed.featured_preview {
        let mime = mime_for_image_ext(&path);
        let (id, reused) =
            sideload_or_reuse_image(state, bytes, mime, &path, Some(&parsed.meta.title), None)
                .await?;
        if reused {
            reused_assets += 1;
        } else {
            imported_assets += 1;
        }
        Some(id)
    } else {
        None
    };

    let mobile_preview_id = if let Some((path, bytes)) = parsed.mobile_preview {
        let mime = mime_for_image_ext(&path);
        let (id, reused) =
            sideload_or_reuse_image(state, bytes, mime, &path, Some(&parsed.meta.title), None)
                .await?;
        if reused {
            reused_assets += 1;
        } else {
            imported_assets += 1;
        }
        Some(id)
    } else {
        None
    };

    let rewritten_doc = rewrite_document_media_placeholders(&parsed.raw_doc, &media_map)
        .map_err(|e| ApiError::unprocessable(e.to_string()))?;

    let (entry_id, slug, title, created) = upsert_imported_cloud_template_draft(
        &state.db,
        actor,
        &state.hooks,
        HubTemplateImportDraftInput {
            slug: parsed.meta.slug,
            title: parsed.meta.title,
            kind: parsed.meta.kind,
            category: parsed.meta.category,
            collection: parsed.meta.collection,
            tags: parsed.tags,
            description: parsed.meta.description,
            min_cms_version: parsed.meta.min_cms_version,
            featured_image_id,
            mobile_preview_id,
            document: rewritten_doc,
        },
    )
    .await?;

    let _ = crate::storage::hub::record_hub_activity(
        &state.db,
        actor,
        "hub_template_import_zip",
        Some("cloud_template"),
        Some(&slug),
        Some(&title),
        None,
    )
    .await;

    Ok(HubTemplateImportResult {
        entry_id,
        slug,
        title,
        created,
        imported_assets,
        reused_assets,
    })
}
