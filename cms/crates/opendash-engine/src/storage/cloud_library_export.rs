//! Storage-owned Studio-to-Cloud Template exporter (`Pattern` and Builder `Page`)
//! with active image bundling, portability validation, ZIP creation, and directory export.

use std::{
    io::{Cursor, Write as _},
    path::Path,
};

use opendash_core::{
    builder::BuilderDocument,
    builder_blocks::parse_blocks_to_builder_document,
    cloud_library::{
        CloudCatalogCategoryV1, CloudCatalogCollectionV1, CloudExportMetaInput, CloudLibraryError,
        CloudTemplateAssetV1, CloudTemplateKind, CloudTemplatePackageV1,
        MAX_CLOUD_TOTAL_ASSETS_BYTES, build_verified_export_package,
        extract_cloud_media_ids_and_rewrite, sanitize_cloud_export_slug,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{SqliteConnection, SqlitePool};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    error::{ApiError, ApiResult},
    media::{MAX_MEDIA_BYTES, MediaStore},
    package_fs::{ensure_safe_parent_dirs, io_error, write_file_atomic},
    secrets::ensure_no_reparse_or_symlink,
    storage::media::MediaAsset,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudExportSourceKind {
    Pattern,
    Page,
}

impl CloudExportSourceKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pattern" => Some(Self::Pattern),
            "page" => Some(Self::Page),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pattern => "pattern",
            Self::Page => "page",
        }
    }

    pub fn default_template_kind(self) -> CloudTemplateKind {
        match self {
            Self::Pattern => CloudTemplateKind::Section,
            Self::Page => CloudTemplateKind::Page,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct CloudExportMetaOverrides {
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub min_cms_version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExportedCloudBundle {
    pub slug: String,
    pub package_json: String,
    pub assets: Vec<(String, Vec<u8>)>,
    pub package: CloudTemplatePackageV1,
}

impl ExportedCloudBundle {
    /// Serializes `items/<slug>.json` and `assets/<slug>-<idx>.<ext>` into an in-memory ZIP archive.
    pub fn to_zip_bytes(&self) -> ApiResult<Vec<u8>> {
        let mut zip_bytes = Vec::new();
        {
            let mut writer = ZipWriter::new(Cursor::new(&mut zip_bytes));
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let item_entry = format!("items/{}.json", self.slug);
            writer.start_file(&item_entry, opts).map_err(io_error)?;
            writer
                .write_all(self.package_json.as_bytes())
                .map_err(io_error)?;
            for (rel_path, data) in &self.assets {
                writer.start_file(rel_path, opts).map_err(io_error)?;
                writer.write_all(data).map_err(io_error)?;
            }
            writer.finish().map_err(io_error)?;
        }
        Ok(zip_bytes)
    }

    /// Writes `items/<slug>.json`, `assets/*`, and updates `categories.json`/`collections.json`
    /// so `out_dir` is directly valid for `cms/scripts/build-cloud-library.py`.
    pub fn write_to_directory(&self, out_dir: &Path) -> ApiResult<()> {
        if out_dir.exists() {
            ensure_no_reparse_or_symlink(out_dir)?;
            if !out_dir.is_dir() {
                return Err(io_error(
                    "Export output target exists and is not a directory.",
                ));
            }
        } else {
            std::fs::create_dir_all(out_dir).map_err(io_error)?;
        }

        let item_path = out_dir.join("items").join(format!("{}.json", self.slug));
        ensure_safe_parent_dirs(out_dir, &item_path)?;
        write_file_atomic(&item_path, self.package_json.as_bytes())?;

        for (rel_path, bytes) in &self.assets {
            let asset_path = out_dir.join(rel_path);
            ensure_safe_parent_dirs(out_dir, &asset_path)?;
            write_file_atomic(&asset_path, bytes)?;
        }

        ensure_category_catalog_file(out_dir, &self.package.category)?;
        ensure_collection_catalog_file(out_dir, self.package.collection.as_deref())?;
        Ok(())
    }
}

fn title_from_slug(key: &str) -> String {
    key.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn ensure_category_catalog_file(out_dir: &Path, category_key: &str) -> ApiResult<()> {
    let path = out_dir.join("categories.json");
    let mut entries: Vec<CloudCatalogCategoryV1> = if path.exists() {
        ensure_no_reparse_or_symlink(&path)?;
        let raw = std::fs::read(&path).map_err(io_error)?;
        serde_json::from_slice(&raw)?
    } else {
        Vec::new()
    };
    if !entries.iter().any(|c| c.key == category_key) {
        entries.push(CloudCatalogCategoryV1 {
            key: category_key.to_owned(),
            label: title_from_slug(category_key),
            description: None,
        });
        let mut json = serde_json::to_string_pretty(&entries)?;
        json.push('\n');
        ensure_safe_parent_dirs(out_dir, &path)?;
        write_file_atomic(&path, json.as_bytes())?;
    }
    Ok(())
}

fn ensure_collection_catalog_file(out_dir: &Path, collection_key: Option<&str>) -> ApiResult<()> {
    let path = out_dir.join("collections.json");
    let mut entries: Vec<CloudCatalogCollectionV1> = if path.exists() {
        ensure_no_reparse_or_symlink(&path)?;
        let raw = std::fs::read(&path).map_err(io_error)?;
        serde_json::from_slice(&raw)?
    } else {
        Vec::new()
    };
    let mut changed = !path.exists();
    if let Some(key) = collection_key
        && !entries.iter().any(|c| c.key == key)
    {
        entries.push(CloudCatalogCollectionV1 {
            key: key.to_owned(),
            label: title_from_slug(key),
            description: None,
        });
        changed = true;
    }
    if changed {
        let mut json = serde_json::to_string_pretty(&entries)?;
        json.push('\n');
        ensure_safe_parent_dirs(out_dir, &path)?;
        write_file_atomic(&path, json.as_bytes())?;
    }
    Ok(())
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn map_cloud_export_error(err: CloudLibraryError) -> ApiError {
    match err {
        CloudLibraryError::InvalidSlug => ApiError::bad_request("Cloud template slug is invalid."),
        CloudLibraryError::InvalidTitle => {
            ApiError::bad_request("Title must be between 1 and 200 characters.")
        }
        CloudLibraryError::InvalidCategory
        | CloudLibraryError::TooManyTags
        | CloudLibraryError::InvalidDescription
        | CloudLibraryError::InvalidSemver
        | CloudLibraryError::InvalidBlockId(_)
        | CloudLibraryError::ForbiddenBlock(_)
        | CloudLibraryError::EmptyDocument
        | CloudLibraryError::InvalidDocumentAst(_)
        | CloudLibraryError::RequiresNewerCms(_) => ApiError::unprocessable(
            "This cloud template contains blocks or schema fields not supported by this site.",
        ),
        CloudLibraryError::TooManyAssets
        | CloudLibraryError::InvalidAssetKey(_)
        | CloudLibraryError::DuplicateAssetKey(_)
        | CloudLibraryError::InvalidAssetMimeType(_)
        | CloudLibraryError::InvalidSha256
        | CloudLibraryError::MissingReferencedAsset(_)
        | CloudLibraryError::LeakedLocalMediaId(_)
        | CloudLibraryError::UnresolvedMediaPlaceholder(_)
        | CloudLibraryError::UnsafeAssetUrl => {
            ApiError::unprocessable("Cloud template contains invalid or unmapped media assets.")
        }
        CloudLibraryError::InvalidSchemaVersion(_)
        | CloudLibraryError::TooManyItems
        | CloudLibraryError::DuplicateSlug(_) => ApiError::unprocessable(
            "This cloud template contains blocks or schema fields not supported by this site.",
        ),
    }
}

struct LoadedSourceEntry {
    slug: String,
    title: String,
    document: BuilderDocument,
}

fn parse_positive_entry_id(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        trimmed.parse::<i64>().ok().filter(|&id| id > 0)
    } else {
        None
    }
}

async fn load_pattern_entry_in_conn(
    conn: &mut SqliteConnection,
    id_or_slug: &str,
) -> ApiResult<LoadedSourceEntry> {
    let trimmed = id_or_slug.trim();
    if trimmed.is_empty() {
        return Err(ApiError::bad_request("Cloud template slug is invalid."));
    }
    type PatternSourceRow = (String, String, String, Option<String>);
    let row: Option<PatternSourceRow> = if let Some(id) = parse_positive_entry_id(trimmed) {
        sqlx::query_as(
            "SELECT e.title, e.slug, e.content_mode, d.document_json
               FROM content_entries e
               LEFT JOIN entry_builder_documents d ON d.entry_id = e.id
              WHERE e.id = ?
                AND e.content_type_key = 'pattern'
                AND e.publication_status = 'draft'
                AND e.trashed_at IS NULL
              LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
    } else {
        sqlx::query_as(
            "SELECT e.title, e.slug, e.content_mode, d.document_json
               FROM content_entries e
               LEFT JOIN entry_builder_documents d ON d.entry_id = e.id
              WHERE e.slug = ?
                AND e.content_type_key = 'pattern'
                AND e.publication_status = 'draft'
                AND e.trashed_at IS NULL
              LIMIT 1",
        )
        .bind(trimmed)
        .fetch_optional(&mut *conn)
        .await?
    };

    let (title, slug, content_mode, doc_json) =
        row.ok_or_else(|| ApiError::not_found("Pattern không tồn tại."))?;
    if content_mode != "builder" {
        return Err(ApiError::unprocessable("Content Builder is not enabled."));
    }
    let raw_doc =
        doc_json.ok_or_else(|| ApiError::unprocessable("No saved Content Builder document."))?;
    let document = BuilderDocument::from_json(raw_doc.as_bytes())
        .map_err(|_| ApiError::unprocessable("Stored entry Builder document is not readable."))?;
    Ok(LoadedSourceEntry {
        slug,
        title,
        document,
    })
}

async fn load_page_entry_in_conn(
    conn: &mut SqliteConnection,
    id_or_slug: &str,
) -> ApiResult<LoadedSourceEntry> {
    let trimmed = id_or_slug.trim();
    if trimmed.is_empty() {
        return Err(ApiError::bad_request("Cloud template slug is invalid."));
    }
    type PageSourceRow = (String, String, String, String);
    let row: Option<PageSourceRow> = if let Some(id) = parse_positive_entry_id(trimmed) {
        sqlx::query_as(
            "SELECT title, slug, content_mode, values_json
               FROM content_entries
              WHERE id = ?
                AND content_type_key = 'page'
                AND trashed_at IS NULL
              LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
    } else {
        let default_locale =
            crate::storage::settings::get_default_locale_code_in_conn(&mut *conn).await?;
        sqlx::query_as(
            "SELECT title, slug, content_mode, values_json
               FROM content_entries
              WHERE slug = ?
                AND content_type_key = 'page'
                AND trashed_at IS NULL
              ORDER BY CASE WHEN locale = ? THEN 0 ELSE 1 END, id DESC
              LIMIT 1",
        )
        .bind(trimmed)
        .bind(&default_locale)
        .fetch_optional(&mut *conn)
        .await?
    };

    let (title, slug, content_mode, values_json) =
        row.ok_or_else(|| ApiError::not_found("Content entry not found."))?;
    if content_mode != "builder" {
        return Err(ApiError::unprocessable("Content Builder is not enabled."));
    }
    let values: serde_json::Map<String, Value> = serde_json::from_str(&values_json)
        .map_err(|_| ApiError::unprocessable("Stored entry Builder document is not readable."))?;
    let raw_body = values.get("body").and_then(Value::as_str).unwrap_or("");
    if raw_body.trim().is_empty() {
        return Err(ApiError::unprocessable(
            "No saved Content Builder document.",
        ));
    }
    let parsed = parse_blocks_to_builder_document(raw_body)
        .map_err(|_| ApiError::unprocessable("Stored entry Builder document is not readable."))?;
    Ok(LoadedSourceEntry {
        slug,
        title,
        document: parsed.document,
    })
}

async fn find_active_image_in_conn(
    conn: &mut SqliteConnection,
    media_id: &str,
) -> ApiResult<MediaAsset> {
    sqlx::query_as::<_, MediaAsset>(
        "SELECT *, id, COALESCE(content_sha256, id) AS content_sha256, kind, filename, title, alt_text, metadata_version, mime_type,
                extension, byte_size, width, height, thumb_width, thumb_height, duration_ms,
                video_codec, audio_codec, lifecycle_state, generation, version,
                variants_ready_version, created_at, COALESCE(updated_at, created_at) AS updated_at
           FROM media_assets
          WHERE id = ? AND lifecycle_state = 'active' AND kind = 'image'
          LIMIT 1",
    )
    .bind(media_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::unprocessable("Cloud template contains invalid or unmapped media assets."))
}

fn export_extension_for_mime(mime_type: &str) -> ApiResult<&'static str> {
    match mime_type {
        "image/webp" => Ok("webp"),
        "image/png" => Ok("png"),
        "image/jpeg" => Ok("jpg"),
        _ => Err(ApiError::unprocessable(
            "Cloud template contains invalid or unmapped media assets.",
        )),
    }
}

/// Loads a Pattern or Builder Page, rewrites local media IDs to `$media:<key>`, bundles
/// active image originals, validates the portable `CloudTemplatePackageV1`, and returns the export bundle.
pub async fn export_cloud_package_bundle(
    db: &SqlitePool,
    media_store: &MediaStore,
    source_kind: CloudExportSourceKind,
    id_or_slug: &str,
    overrides: CloudExportMetaOverrides,
) -> ApiResult<ExportedCloudBundle> {
    let mut conn = db.acquire().await?;
    let entry = match source_kind {
        CloudExportSourceKind::Pattern => load_pattern_entry_in_conn(&mut conn, id_or_slug).await?,
        CloudExportSourceKind::Page => load_page_entry_in_conn(&mut conn, id_or_slug).await?,
    };
    let block_catalog = crate::storage::page::load_unified_block_catalog_in_conn(&mut conn).await?;

    let template_kind = source_kind.default_template_kind();
    let (rewritten_doc, extracted_media) =
        extract_cloud_media_ids_and_rewrite(&entry.document, template_kind, Some(&block_catalog))
            .map_err(map_cloud_export_error)?;

    let mut media_rows = Vec::with_capacity(extracted_media.len());
    for (asset_key, media_id) in extracted_media {
        let asset = find_active_image_in_conn(&mut conn, &media_id).await?;
        let ext = export_extension_for_mime(&asset.mime_type)?;
        media_rows.push((asset_key, asset, ext));
    }
    drop(conn);

    let slug = clean_opt(overrides.slug).unwrap_or_else(|| sanitize_cloud_export_slug(&entry.slug));
    let title = clean_opt(overrides.title).unwrap_or_else(|| {
        let trimmed = entry.title.trim();
        if trimmed.is_empty() {
            slug.clone()
        } else {
            trimmed.to_owned()
        }
    });
    let category = clean_opt(overrides.category).unwrap_or_else(|| "general".to_owned());
    let collection = clean_opt(overrides.collection);
    let tags = overrides.tags.unwrap_or_default();
    let description = clean_opt(overrides.description);
    let min_cms_version =
        clean_opt(overrides.min_cms_version).or_else(|| Some(env!("CARGO_PKG_VERSION").to_owned()));

    let mut package_assets = Vec::with_capacity(media_rows.len());
    let mut bundle_assets = Vec::with_capacity(media_rows.len());
    let mut total_bytes = 0usize;

    for (idx, (asset_key, asset, ext)) in media_rows.into_iter().enumerate() {
        let lease = media_store.acquire_read_lease(&asset.id).await?;
        let located = media_store.for_asset(&asset)?;
        let bytes = located
            .read_with_lease(&lease, &asset.id, &asset.extension, false)
            .await?;
        drop(lease);

        if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
            return Err(ApiError::unprocessable(
                "Cloud template contains invalid or unmapped media assets.",
            ));
        }
        total_bytes = total_bytes
            .checked_add(bytes.len())
            .filter(|&sum| sum <= MAX_CLOUD_TOTAL_ASSETS_BYTES)
            .ok_or_else(|| {
                ApiError::unprocessable("Cloud template contains invalid or unmapped media assets.")
            })?;

        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        let rel_url = format!("assets/{slug}-{}.{ext}", idx + 1);
        let filename = Some(asset.filename.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| Some(format!("{slug}-{}.{ext}", idx + 1)));
        let asset_title = Some(asset.title.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let alt = Some(asset.alt_text.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        package_assets.push(CloudTemplateAssetV1 {
            key: asset_key,
            url: rel_url.clone(),
            sha256,
            mime_type: asset.mime_type,
            filename,
            title: asset_title,
            alt,
        });
        bundle_assets.push((rel_url, bytes));
    }

    let meta = CloudExportMetaInput {
        slug: slug.clone(),
        title,
        kind: template_kind,
        category,
        collection,
        tags,
        description,
        min_cms_version,
    };
    let package =
        build_verified_export_package(meta, rewritten_doc, package_assets, Some(&block_catalog))
            .map_err(map_cloud_export_error)?;
    let mut package_json = serde_json::to_string_pretty(&package)?;
    package_json.push('\n');

    Ok(ExportedCloudBundle {
        slug,
        package_json,
        assets: bundle_assets,
        package,
    })
}
