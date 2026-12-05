//! Studio `template_overrides` shadowing visibility helpers for Theme DX.

use std::collections::{BTreeMap, BTreeSet};

use opendash_core::theme::{
    TemplateCandidate, TemplateCandidateKind, ThemeManifest, resolve_effective_manifest,
};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::ApiResult;

#[derive(Debug, Clone, Serialize)]
pub struct ActiveStudioOverride {
    pub target_kind: String,
    pub canonical_target_key: String,
    pub version: i64,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadowed_file: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ThemeOverrideMap {
    pub active_overrides: Vec<ActiveStudioOverride>,
    /// Maps normalized theme relative path -> `canonical_target_key`.
    pub shadowed_files: BTreeMap<String, String>,
}

fn manifest_override_key_to_path(
    files: &BTreeMap<String, Vec<u8>>,
) -> BTreeMap<String, (String, bool)> {
    let mut out = BTreeMap::new();
    let Some(manifest_bytes) = files.get("theme.json") else {
        return out;
    };
    let Ok(raw_manifest) = serde_json::from_slice::<ThemeManifest>(manifest_bytes) else {
        return out;
    };
    let file_paths: BTreeSet<String> = files.keys().cloned().collect();
    let Ok(manifest) = resolve_effective_manifest(&raw_manifest, &file_paths, &BTreeMap::new())
    else {
        return out;
    };
    for (part_key, rel_path) in &manifest.parts {
        let mut cand = TemplateCandidate::new(TemplateCandidateKind::Part);
        cand.part_key = Some(part_key.clone());
        if let Ok(key) = cand.canonical_key() {
            out.insert(key, (rel_path.clone(), false));
        }
    }
    for decl in &manifest.templates {
        if let Ok(key) = decl.canonical_key() {
            out.insert(key, (decl.file.clone(), true));
        }
    }
    for layout in &manifest.page_layouts {
        let mut cand = TemplateCandidate::new(TemplateCandidateKind::PageLayout);
        cand.layout_key = Some(layout.key.clone());
        if let Ok(key) = cand.canonical_key() {
            out.insert(key, (layout.file.clone(), true));
        }
    }
    out
}

pub async fn load_theme_studio_overrides(
    db: &SqlitePool,
    theme_id: &str,
    disk_files: Option<&BTreeMap<String, Vec<u8>>>,
) -> ApiResult<ThemeOverrideMap> {
    let rows: Vec<(String, String, i64, String)> = sqlx::query_as(
        "SELECT target_kind, canonical_target_key, version, updated_at
           FROM template_overrides
          WHERE base_theme_scope = ?
          ORDER BY canonical_target_key ASC",
    )
    .bind(theme_id)
    .fetch_all(db)
    .await?;

    if rows.is_empty() {
        return Ok(ThemeOverrideMap::default());
    }

    let key_to_path = disk_files
        .map(manifest_override_key_to_path)
        .unwrap_or_default();
    let mut active_overrides = Vec::with_capacity(rows.len());
    let mut shadowed_files = BTreeMap::new();

    for (target_kind, canonical_target_key, version, updated_at) in rows {
        let shadowed_file = if let Some((rel_path, requires_layout_region)) =
            key_to_path.get(&canonical_target_key)
        {
            let shadowed = if *requires_layout_region {
                disk_files
                    .and_then(|m| m.get(rel_path))
                    .and_then(|bytes| std::str::from_utf8(bytes).ok())
                    .is_some_and(crate::theme::template_has_layout_region)
            } else {
                disk_files.is_none_or(|m| m.contains_key(rel_path))
            };
            if shadowed {
                shadowed_files.insert(rel_path.clone(), canonical_target_key.clone());
                Some(rel_path.clone())
            } else {
                None
            }
        } else {
            None
        };
        active_overrides.push(ActiveStudioOverride {
            target_kind,
            canonical_target_key,
            version,
            updated_at,
            shadowed_file,
        });
    }

    Ok(ThemeOverrideMap {
        active_overrides,
        shadowed_files,
    })
}

pub fn override_warnings_for_written_paths<'a>(
    override_map: &ThemeOverrideMap,
    written_paths: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let mut warnings = Vec::new();
    for rel_path in written_paths {
        if let Some(target_key) = override_map.shadowed_files.get(rel_path) {
            warnings.push(format!(
                "shadowed_by_studio_override: '{rel_path}' is currently shadowed by active Studio override '{target_key}'; call overrides/reset to reveal on-disk changes."
            ));
        }
    }
    warnings
}

pub async fn load_override_warning_for_write(
    db: &SqlitePool,
    theme_id: &str,
    sim_files: &BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    new_bytes: &[u8],
) -> ApiResult<Option<String>> {
    let override_keys: Vec<String> = sqlx::query_scalar(
        "SELECT canonical_target_key FROM template_overrides WHERE base_theme_scope = ?",
    )
    .bind(theme_id)
    .fetch_all(db)
    .await?;
    if override_keys.is_empty() {
        return Ok(None);
    }
    let key_to_path = manifest_override_key_to_path(sim_files);
    for (canonical_key, (mapped_path, requires_layout_region)) in key_to_path {
        if mapped_path == rel_path && override_keys.contains(&canonical_key) {
            let shadowed = if requires_layout_region {
                std::str::from_utf8(new_bytes)
                    .ok()
                    .is_some_and(crate::theme::template_has_layout_region)
            } else {
                true
            };
            if shadowed {
                return Ok(Some(format!(
                    "shadowed_by_studio_override: '{rel_path}' is currently shadowed by active Studio override '{canonical_key}'; call overrides/reset to reveal on-disk changes."
                )));
            }
        }
    }
    Ok(None)
}
