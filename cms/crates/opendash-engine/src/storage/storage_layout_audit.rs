//! Read-only legacy URL inventory. Never executes or rewrites opaque user text.
use crate::{
    error::{ApiError, ApiResult},
    storage_migration::LegacyPathAudit,
};
use sqlx::{Row, SqlitePool};
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

pub async fn legacy_url_inventory(db: &SqlitePool) -> ApiResult<Vec<LegacyPathAudit>> {
    let tables: Vec<String> = sqlx::query_scalar("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '_sqlx_%' ORDER BY name").fetch_all(db).await?;
    let mut found = Vec::new();
    for table in tables {
        if table.starts_with("entry_search_fts") {
            continue;
        }
        let columns = sqlx::query(sqlx::AssertSqlSafe(format!(
            "PRAGMA table_info({})",
            quoted(&table)
        )))
        .fetch_all(db)
        .await?;
        for column in columns {
            if !column.get::<String, _>("type").eq_ignore_ascii_case("TEXT") {
                continue;
            }
            let column: String = column.get("name");
            let sql = format!(
                "SELECT {0} FROM {1} WHERE typeof({0})='text' AND ({0} LIKE '%/uploads/%' OR {0} LIKE '%/theme/%' OR {0} LIKE '%\\/uploads\\/%' OR {0} LIKE '%\\/theme\\/%') LIMIT 10001",
                quoted(&column),
                quoted(&table)
            );
            let rows: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .fetch_all(db)
                .await?;
            if rows.len() > 10000 {
                return Err(ApiError::conflict("Embedded URL audit exceeds bound"));
            }
            for text in rows {
                if text.len() > 2 * 1024 * 1024 {
                    return Err(ApiError::conflict("Embedded URL value exceeds bound"));
                }
                audit_text(&format!("{table}.{column}"), &text, &mut found)?;
            }
        }
    }
    Ok(found)
}

pub fn audit_text(location: &str, text: &str, out: &mut Vec<LegacyPathAudit>) -> ApiResult<()> {
    let text = text.replace("\\/", "/");
    for prefix in ["/uploads/", "/theme/"] {
        let mut rest = text.as_str();
        while let Some(start) = rest.find(prefix) {
            rest = &rest[start..];
            let end = rest
                .find(|c: char| {
                    c.is_whitespace()
                        || matches!(c, '\'' | '"' | '<' | '>' | '\\' | ')' | ']' | '}')
                })
                .unwrap_or(rest.len());
            let url = &rest[..end];
            if url.len() > 4096 || out.len() >= 10000 {
                return Err(ApiError::conflict("Embedded URL audit exceeds bound"));
            }
            let item = LegacyPathAudit {
                location: location.into(),
                url: url.into(),
            };
            if !out.iter().any(|x| x == &item) {
                out.push(item);
            }
            rest = &rest[end..];
        }
    }
    Ok(())
}

/// Paths owned by legacy database rows, rather than merely found under an old prefix.
pub async fn legacy_owned_paths(
    db: &SqlitePool,
    files: &[crate::storage_migration::FileEntry],
) -> ApiResult<Vec<String>> {
    let mut paths = std::collections::BTreeSet::new();
    let themes: Vec<(String, String)> =
        sqlx::query_as("SELECT revision_digest,file_digests_json FROM theme_revisions")
            .fetch_all(db)
            .await?;
    for (digest, hashes) in themes {
        if !opendash_core::backup::is_valid_sha256_hex(&digest) {
            continue;
        }
        let hashes: std::collections::BTreeMap<String, String> = serde_json::from_str(&hashes)?;
        for path in hashes.keys().map(String::as_str).chain(Some(".complete")) {
            paths.insert(format!("themes/revisions/{digest}/{path}"));
        }
    }
    let plugins: Vec<(String, String)> =
        sqlx::query_as("SELECT revision_digest,manifest_json FROM plugin_revisions")
            .fetch_all(db)
            .await?;
    for (digest, manifest) in plugins {
        if !opendash_core::backup::is_valid_sha256_hex(&digest) {
            continue;
        }
        let manifest: serde_json::Value = serde_json::from_str(&manifest)?;
        let root = format!("plugins/revisions/{digest}/");
        for name in [
            "manifest.json",
            "blocks.json",
            "admin-extensions.json",
            ".complete",
            manifest
                .get("entrypoint")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        ] {
            if !name.is_empty() {
                paths.insert(format!("{root}{name}"));
            }
        }
        for file in files {
            if let Some(name) = file.key.strip_prefix(&root) {
                if name.starts_with("languages/")
                    && (name.ends_with(".po") || name.ends_with(".mo") || name.ends_with(".pot"))
                {
                    paths.insert(file.key.clone());
                }
            }
        }
    }
    let media: Vec<(String, String, String)> =
        sqlx::query_as("SELECT id,extension,kind FROM media_assets")
            .fetch_all(db)
            .await?;
    for (id, ext, kind) in media {
        if !opendash_core::backup::is_valid_sha256_hex(&id) {
            return Err(ApiError::conflict("Invalid legacy media identity"));
        }
        paths.insert(format!("uploads/media/{}/{}.{}", &id[..2], id, ext));
        if kind == "image" {
            paths.insert(format!("uploads/media/{}/{}.thumb.png", &id[..2], id));
        }
    }
    let variants: Vec<String> = sqlx::query_scalar("SELECT relative_path FROM media_variants")
        .fetch_all(db)
        .await?;
    paths.extend(variants.into_iter().map(|p| format!("uploads/{p}")));
    Ok(paths.into_iter().collect())
}
