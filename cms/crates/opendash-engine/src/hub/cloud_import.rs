use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read as _,
};

use opendash_core::{
    builder::BuilderDocument,
    cloud_library::{
        CloudCatalogItemV1, CloudExportMetaInput, CloudTemplateAssetV1, CloudTemplatePackageRawV1,
        MAX_CLOUD_ITEM_BYTES, MAX_CLOUD_TOTAL_ASSETS_BYTES, parse_template_package,
        rewrite_document_media_placeholders, validate_template_package_assets,
    },
    hub::{HubTemplateImportResult, valid_sha256_lower},
};
use sha2::{Digest, Sha256};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    media::{MAX_MEDIA_BYTES, upload_image_bytes_for_host},
    package_fs::io_error,
    state::AppState,
    storage::hub::{
        HubTemplateImportDraftInput, find_active_image_by_sha256, require_hub_cpt_declared,
        upsert_imported_cloud_template_draft,
    },
};

const MAX_CLOUD_IMPORT_ZIP_BYTES: usize = 52 * 1024 * 1024;
const MAX_CLOUD_IMPORT_ZIP_ENTRIES: usize = 256;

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

pub(crate) struct ParsedImportCloudZip {
    meta: CloudExportMetaInput,
    tags: Vec<String>,
    raw_doc: BuilderDocument,
    assets: Vec<(CloudTemplateAssetV1, Vec<u8>)>,
    featured_preview: Option<(String, Vec<u8>)>,
    mobile_preview: Option<(String, Vec<u8>)>,
}

fn find_preview_in_zip(
    files: &BTreeMap<String, Vec<u8>>,
    explicit_rel: Option<&str>,
    slug: &str,
    suffix: &str,
) -> Option<(String, Vec<u8>)> {
    if let Some(rel) = explicit_rel
        && let Some(bytes) = files.get(rel)
    {
        return Some((rel.to_owned(), bytes.clone()));
    }
    ["webp", "png", "jpg", "jpeg"].into_iter().find_map(|ext| {
        let candidate = format!("previews/{slug}{suffix}.{ext}");
        files.get(&candidate).map(|b| (candidate, b.clone()))
    })
}

pub(crate) fn parse_cloud_import_zip(raw_zip: &[u8]) -> ApiResult<ParsedImportCloudZip> {
    parse_cloud_import_zip_for_slug(raw_zip, None)
}

pub(crate) fn parse_cloud_import_zip_for_slug(
    raw_zip: &[u8],
    expected_slug: Option<&str>,
) -> ApiResult<ParsedImportCloudZip> {
    if raw_zip.is_empty() || raw_zip.len() > MAX_CLOUD_IMPORT_ZIP_BYTES {
        return Err(ApiError::bad_request(
            "Cloud ZIP is empty or exceeds 52 MiB limit.",
        ));
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(raw_zip))
        .map_err(|_| ApiError::bad_request("Invalid Cloud ZIP archive."))?;
    if archive.is_empty() || archive.len() > MAX_CLOUD_IMPORT_ZIP_ENTRIES {
        return Err(ApiError::bad_request(
            "Cloud ZIP entry count out of bounds.",
        ));
    }
    if archive.has_duplicate_names() {
        return Err(ApiError::bad_request("Duplicate entry path in Cloud ZIP."));
    }

    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut total_uncompressed = 0usize;
    let mut seen_lower = BTreeSet::new();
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
        let raw_name = entry_name
            .strip_prefix("./")
            .unwrap_or(&entry_name)
            .to_owned();
        if raw_name.is_empty()
            || raw_name.starts_with('/')
            || raw_name.contains('\\')
            || raw_name.contains('\0')
            || raw_name
                .split('/')
                .any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(ApiError::bad_request("Unsafe path in Cloud ZIP."));
        }
        if !seen_lower.insert(raw_name.to_ascii_lowercase()) {
            return Err(ApiError::bad_request("Duplicate entry path in Cloud ZIP."));
        }
        if entry
            .unix_mode()
            .is_some_and(|m| (m & 0o170000) == 0o120000)
        {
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

    let package_entry_name = if let Some(slug) = expected_slug {
        let target = format!("items/{slug}.json");
        if files.contains_key(&target) {
            target
        } else if files.contains_key("package.json") {
            "package.json".to_owned()
        } else {
            return Err(ApiError::bad_request(
                "Cloud ZIP missing matching items/<slug>.json or package.json.",
            ));
        }
    } else if files.contains_key("package.json") {
        "package.json".to_owned()
    } else {
        files
            .keys()
            .find(|k| k.starts_with("items/") && k.ends_with(".json"))
            .cloned()
            .ok_or_else(|| {
                ApiError::bad_request("Cloud ZIP missing items/<slug>.json or package.json.")
            })?
    };

    let raw_val: serde_json::Value = serde_json::from_slice(&files[&package_entry_name])
        .map_err(|e| ApiError::bad_request(format!("Invalid template JSON: {e}")))?;
    let pkg_raw: CloudTemplatePackageRawV1 = serde_json::from_value(raw_val.clone())
        .map_err(|e| ApiError::bad_request(format!("Invalid template JSON: {e}")))?;
    let pkg = parse_template_package(pkg_raw, env!("CARGO_PKG_VERSION"))
        .map_err(|e| ApiError::unprocessable(e.to_string()))?;
    if let Some(slug) = expected_slug
        && pkg.slug != slug
    {
        return Err(ApiError::unprocessable(
            "Cloud template slug in JSON does not match entry slug.",
        ));
    }
    validate_template_package_assets(&pkg, None)
        .map_err(|e| ApiError::unprocessable(e.to_string()))?;

    let mut total_asset_bytes = 0usize;
    let mut assets = Vec::with_capacity(pkg.assets.len());
    for asset in &pkg.assets {
        let rel = asset.url.strip_prefix("./").unwrap_or(&asset.url);
        let bytes = files
            .get(rel)
            .ok_or_else(|| {
                ApiError::unprocessable(format!("Missing asset bytes for '{}'.", asset.url))
            })?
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

    let raw_preview = raw_val
        .get("preview_url")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().strip_prefix("./").unwrap_or(s.trim()));
    let raw_mobile_preview = raw_val
        .get("mobile_preview_url")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().strip_prefix("./").unwrap_or(s.trim()));
    let raw_tags: Vec<String> = raw_val
        .get("tags")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let featured_preview = find_preview_in_zip(
        &files,
        item_meta
            .as_ref()
            .and_then(|m| m.preview_url.as_deref())
            .or(raw_preview),
        &pkg.slug,
        "",
    );
    let mobile_preview = find_preview_in_zip(
        &files,
        item_meta
            .as_ref()
            .and_then(|m| m.mobile_preview_url.as_deref())
            .or(raw_mobile_preview),
        &pkg.slug,
        "-mobile",
    );
    let tags = item_meta
        .as_ref()
        .map(|m| m.tags.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or(raw_tags);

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

pub(crate) async fn resolve_parsed_cloud_import_draft(
    state: &AppState,
    parsed: ParsedImportCloudZip,
) -> ApiResult<(HubTemplateImportDraftInput, usize, usize)> {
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

    let draft_input = HubTemplateImportDraftInput {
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
    };
    Ok((draft_input, imported_assets, reused_assets))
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

    let _ = require_hub_cpt_declared(&state.db, "cloud_template").await?;
    let (draft_input, imported_assets, reused_assets) =
        resolve_parsed_cloud_import_draft(state, parsed).await?;

    let (entry_id, slug, title, created) =
        upsert_imported_cloud_template_draft(&state.db, actor, &state.hooks, draft_input).await?;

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn duplicate_zip_entry_names_are_rejected() {
        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("a.txt", opts).unwrap();
            zip.write_all(b"first").unwrap();
            zip.start_file("b.txt", opts).unwrap();
            zip.write_all(b"second").unwrap();
            zip.finish().unwrap();
        }
        for i in 0..=buf.len().saturating_sub(5) {
            if &buf[i..i + 5] == b"b.txt" {
                buf[i] = b'a';
            }
        }
        let err = parse_cloud_import_zip(&buf)
            .err()
            .expect("duplicate ZIP entry names must be rejected");
        assert_eq!(err.1, "Duplicate entry path in Cloud ZIP.");
    }
}
