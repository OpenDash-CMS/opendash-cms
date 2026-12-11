use std::{collections::BTreeMap, fs, path::Path};

use opendash_core::id::validate_package_id;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    error::{ApiError, ApiResult},
    package_fs::{remove_dir_all, sha256_hex},
    theme::{ThemeValidationError, theme_entry_cap_and_allowlist, validate_theme_files_detailed},
};

use super::{
    EditorAuditActor, compute_canonical_file_map_digest, get_active_selection,
    read_folder_theme_files, sync_theme_metadata_after_disk_change, valid_folder_slug,
};

#[derive(Debug, Clone, Serialize)]
pub struct CreatedOrForkedTheme {
    pub theme_id: String,
    pub folder_slug: String,
    pub version: String,
    pub files_count: usize,
    pub content_digest: String,
}

pub fn sanitize_rel_path_str(raw_path: &str) -> ApiResult<String> {
    let lower = raw_path.to_ascii_lowercase();
    if lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%00")
        || lower.contains("%2e%2e")
        || lower.contains('\\')
    {
        return Err(ApiError::bad_request("Đường dẫn file theme không hợp lệ."));
    }
    let trimmed = raw_path.trim_start_matches('/');
    opendash_core::backup::validate_safe_relative_key(trimmed).map_err(ApiError::bad_request)?;
    theme_entry_cap_and_allowlist(trimmed).map_err(ApiError::bad_request)?;
    Ok(trimmed.to_owned())
}

fn write_tree_to_dir(dir: &Path, files: &BTreeMap<String, Vec<u8>>) -> ApiResult<()> {
    fs::create_dir_all(dir).map_err(crate::package_fs::io_error)?;
    for (rel, bytes) in files {
        let target = dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(crate::package_fs::io_error)?;
        }
        fs::write(&target, bytes).map_err(crate::package_fs::io_error)?;
    }
    Ok(())
}

pub fn starter_scaffold_files(
    slug: &str,
    name: &str,
    description: &str,
) -> BTreeMap<String, Vec<u8>> {
    let manifest = serde_json::json!({
        "manifest_version": 1,
        "theme_id": slug,
        "name": name,
        "version": "0.1.0",
        "description": description,
        "author": "AI Theme Author",
        "design_tokens": {
            "colors": { "primary": "#2563eb", "surface": "#ffffff", "ink": "#18181b" },
            "fonts": { "body": "system-ui, sans-serif", "heading": "system-ui, sans-serif" },
            "radii": { "md": "0.5rem" }
        },
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" }
        ],
        "parts": {
            "header": "template-part/header.html",
            "footer": "template-part/footer.html"
        },
        "assets": ["assets/style.css"],
        "styles": [{ "handle": "main", "src": "assets/style.css" }]
    });
    let index_html = crate::theme::scaffold_root_document("index", true);
    let page_html = crate::theme::scaffold_root_document("page", true);
    let single_html = crate::theme::scaffold_root_document("single", true);
    let header_html =
        "<header class=\"od-site-header\"><a href=\"/\">{{ site.title }}</a></header>\n";
    let footer_html = "<footer class=\"od-site-footer\"><p>&copy; {{ site.title }}</p></footer>\n";
    let style_css = "body { margin: 0; font-family: var(--od-font-body, system-ui); color: var(--od-color-ink, #18181b); line-height: 1.6; }\n";

    let mut files = BTreeMap::new();
    files.insert(
        "theme.json".to_owned(),
        serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
    );
    files.insert("index.html".to_owned(), index_html.into_bytes());
    files.insert("page.html".to_owned(), page_html.into_bytes());
    files.insert("single.html".to_owned(), single_html.into_bytes());
    files.insert(
        "template-part/header.html".to_owned(),
        header_html.as_bytes().to_vec(),
    );
    files.insert(
        "template-part/footer.html".to_owned(),
        footer_html.as_bytes().to_vec(),
    );
    files.insert("assets/style.css".to_owned(), style_css.as_bytes().to_vec());
    files
}

pub async fn create_folder_theme(
    db: &SqlitePool,
    themes_root: &Path,
    slug: &str,
    name: Option<&str>,
    description: Option<&str>,
    actor: &EditorAuditActor,
) -> ApiResult<CreatedOrForkedTheme> {
    validate_package_id(slug).map_err(ApiError::bad_request)?;
    if !valid_folder_slug(slug) || crate::builtin_themes::is_builtin_theme_id(slug) {
        return Err(ApiError::bad_request(
            "Invalid theme slug or collides with a built-in theme.",
        ));
    }
    let dir = themes_root.join(slug);
    if dir.exists() {
        return Err(ApiError::conflict("The theme folder already exists."));
    }

    let display_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(slug);
    let desc = description.map(str::trim).unwrap_or("");
    let files = starter_scaffold_files(slug, display_name, desc);
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let files_count = files.len();
    let pkg = validate_theme_files_detailed(files.clone())
        .map_err(|e| ApiError::bad_request(e.summary))?;

    {
        let _guard = crate::package_fs::gate().write().await;
        if dir.exists() {
            return Err(ApiError::conflict("The theme folder already exists."));
        }
        write_tree_to_dir(&dir, &files)?;
        sync_theme_metadata_after_disk_change(
            db,
            themes_root,
            slug,
            slug,
            Some((&pkg, &file_digests, &content_digest)),
            actor,
            "theme_create",
            None,
        )
        .await?;
    }

    Ok(CreatedOrForkedTheme {
        theme_id: slug.to_owned(),
        folder_slug: slug.to_owned(),
        version: pkg.manifest.version,
        files_count,
        content_digest,
    })
}

fn rewrite_json_block_refs(
    value: &mut serde_json::Value,
    old_prefix: &str,
    new_prefix: &str,
    own_blocks: &std::collections::BTreeSet<String>,
) {
    match value {
        serde_json::Value::String(s) => {
            if let Some(suffix) = s.strip_prefix(old_prefix)
                && own_blocks.contains(suffix)
            {
                *s = format!("{new_prefix}{suffix}");
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                rewrite_json_block_refs(item, old_prefix, new_prefix, own_blocks);
            }
        }
        serde_json::Value::Object(map) => {
            for item in map.values_mut() {
                rewrite_json_block_refs(item, old_prefix, new_prefix, own_blocks);
            }
        }
        _ => {}
    }
}

fn rewrite_html_block_tags(
    src: &str,
    old_prefix: &str,
    new_prefix: &str,
    own_blocks: &[String],
) -> String {
    let mut out = src.to_owned();
    let mut slugs: Vec<&str> = own_blocks.iter().map(String::as_str).collect();
    // Longest slug first prevents prefix collisions (e.g. `post-card` vs `post-card-layout`).
    slugs.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for slug in slugs {
        let needle = format!("od:{old_prefix}{slug}");
        let replacement = format!("od:{new_prefix}{slug}");
        let mut rebuilt = String::with_capacity(out.len());
        let mut cursor = 0;
        while let Some(pos) = out[cursor..].find(&needle) {
            let start = cursor + pos;
            let end = start + needle.len();
            let prev_ok = start == 0
                || matches!(
                    out.as_bytes()[start - 1],
                    b' ' | b'\t' | b'\n' | b'\r' | b'/'
                );
            let next_ok = !matches!(
                out.as_bytes().get(end).copied(),
                Some(b) if b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
            );
            if prev_ok && next_ok {
                rebuilt.push_str(&out[cursor..start]);
                rebuilt.push_str(&replacement);
            } else {
                rebuilt.push_str(&out[cursor..end]);
            }
            cursor = end;
        }
        rebuilt.push_str(&out[cursor..]);
        out = rebuilt;
    }
    out
}

pub async fn fork_theme_to_folder(
    db: &SqlitePool,
    themes_root: &Path,
    source_slug: &str,
    new_slug: &str,
    new_name: Option<&str>,
    actor: &EditorAuditActor,
) -> Result<CreatedOrForkedTheme, Result<ThemeValidationError, ApiError>> {
    validate_package_id(source_slug).map_err(|e| Err(ApiError::bad_request(e)))?;
    validate_package_id(new_slug).map_err(|e| Err(ApiError::bad_request(e)))?;
    if !valid_folder_slug(new_slug) || crate::builtin_themes::is_builtin_theme_id(new_slug) {
        return Err(Err(ApiError::bad_request(
            "Invalid target theme slug or collides with a built-in theme.",
        )));
    }
    let dest_dir = themes_root.join(new_slug);
    if dest_dir.exists() {
        return Err(Err(ApiError::conflict(
            "The target theme folder already exists.",
        )));
    }

    let mut files = {
        let _guard = crate::package_fs::gate().read().await;
        if themes_root.join(source_slug).is_dir() {
            read_folder_theme_files(themes_root, source_slug).map_err(Err)?
        } else if let Some(files) = crate::builtin_themes::builtin_theme_files(source_slug) {
            files
        } else {
            return Err(Err(ApiError::not_found(
                "Source theme for fork was not found.",
            )));
        }
    };

    let raw_manifest = files
        .get("theme.json")
        .ok_or_else(|| Err(ApiError::bad_request("Source theme is missing theme.json.")))?;
    let mut manifest_val: serde_json::Value = serde_json::from_slice(raw_manifest)
        .map_err(|e| Err(ApiError::bad_request(format!("Invalid theme.json: {e}"))))?;
    let has_languages = files.keys().any(|k| k.starts_with("languages/"));
    let obj = manifest_val
        .as_object_mut()
        .ok_or_else(|| Err(ApiError::bad_request("theme.json must be a JSON object.")))?;
    let old_theme_id = obj
        .get("theme_id")
        .and_then(|v| v.as_str())
        .unwrap_or(source_slug)
        .to_owned();
    obj.insert("theme_id".to_owned(), serde_json::json!(new_slug));
    if !obj.contains_key("text_domain") && has_languages {
        obj.insert("text_domain".to_owned(), serde_json::json!(&old_theme_id));
    }
    if let Some(name) = new_name.map(str::trim).filter(|s| !s.is_empty()) {
        obj.insert("name".to_owned(), serde_json::json!(name));
    } else {
        let old_name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(source_slug);
        obj.insert(
            "name".to_owned(),
            serde_json::json!(format!("{old_name} (Fork)")),
        );
    }
    files.insert(
        "theme.json".to_owned(),
        serde_json::to_vec_pretty(&manifest_val).unwrap_or_default(),
    );

    let own_blocks: std::collections::BTreeSet<String> = files
        .keys()
        .filter_map(|p| p.strip_prefix("blocks/")?.strip_suffix("/block.json"))
        .filter(|slug| !slug.is_empty() && !slug.contains('/'))
        .map(str::to_owned)
        .collect();
    if !own_blocks.is_empty() && old_theme_id != new_slug {
        let old_prefix = format!("{old_theme_id}/");
        let new_prefix = format!("{new_slug}/");
        let block_list: Vec<String> = own_blocks.iter().cloned().collect();
        for (path, bytes) in &mut files {
            let is_block_or_pattern_json = (path.starts_with("blocks/")
                && path.ends_with("/block.json"))
                || (path.starts_with("patterns/") && path.ends_with(".json"));
            if is_block_or_pattern_json {
                if let Ok(mut val) = serde_json::from_slice::<serde_json::Value>(bytes) {
                    rewrite_json_block_refs(&mut val, &old_prefix, &new_prefix, &own_blocks);
                    if let Ok(pretty) = serde_json::to_vec_pretty(&val) {
                        *bytes = pretty;
                    }
                }
            } else if path.ends_with(".html")
                && let Ok(text) = std::str::from_utf8(bytes)
            {
                *bytes = rewrite_html_block_tags(text, &old_prefix, &new_prefix, &block_list)
                    .into_bytes();
            }
        }
    }

    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let files_count = files.len();
    let pkg = validate_theme_files_detailed(files.clone()).map_err(Ok)?;

    {
        let _guard = crate::package_fs::gate().write().await;
        if dest_dir.exists() {
            return Err(Err(ApiError::conflict(
                "The target theme folder already exists.",
            )));
        }
        write_tree_to_dir(&dest_dir, &files).map_err(Err)?;
        sync_theme_metadata_after_disk_change(
            db,
            themes_root,
            new_slug,
            new_slug,
            Some((&pkg, &file_digests, &content_digest)),
            actor,
            "theme_fork",
            None,
        )
        .await
        .map_err(Err)?;
    }

    Ok(CreatedOrForkedTheme {
        theme_id: new_slug.to_owned(),
        folder_slug: new_slug.to_owned(),
        version: pkg.manifest.version,
        files_count,
        content_digest,
    })
}

pub async fn delete_non_active_folder_theme(
    db: &SqlitePool,
    themes_root: &Path,
    slug: &str,
) -> ApiResult<()> {
    validate_package_id(slug).map_err(ApiError::bad_request)?;
    if slug == crate::builtin_themes::STARTER_THEME_ID {
        return Err(ApiError::forbidden("Built-in themes cannot be deleted."));
    }
    let active = get_active_selection(db).await?;
    if active.theme_id.as_deref() == Some(slug) {
        return Err(ApiError::conflict("The active theme cannot be deleted."));
    }
    if crate::storage::storage_layout::is_calendar(db).await?
        && let Some(pkg) =
            crate::storage::package_installations::find_by_folder_slug(db, "theme", slug).await?
        && pkg.availability != "removed"
    {
        if pkg.package_id == crate::builtin_themes::STARTER_THEME_ID {
            return Err(ApiError::forbidden("Built-in themes cannot be deleted."));
        }
        if active.theme_id.as_deref() == Some(pkg.package_id.as_str()) {
            return Err(ApiError::conflict("The active theme cannot be deleted."));
        }
        crate::storage::package_installations::delete(
            db,
            themes_root,
            "theme",
            &pkg.package_id,
            pkg.install_generation,
            true,
        )
        .await?;
        return Ok(());
    }
    let dir = themes_root.join(slug);
    {
        let _guard = crate::package_fs::gate().write().await;
        if !dir.is_dir() {
            return Err(ApiError::not_found("Theme folder not found."));
        }
        crate::secrets::ensure_no_reparse_or_symlink(&dir)
            .map_err(|_| ApiError::bad_request("Thư mục theme chứa symlink không hợp lệ."))?;
        remove_dir_all(&dir).map_err(crate::package_fs::io_error)?;
    }
    Ok(())
}

pub fn content_etag(bytes: &[u8]) -> String {
    format!("\"{}\"", sha256_hex(bytes))
}
