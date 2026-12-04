use super::*;

pub(super) use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read as _,
    path::Path,
};

pub(super) use opendash_core::{
    block_schema::{BlockSchema, RegisteredBlockSchema, validate_block_catalog_templates},
    builder::{BuilderContextTarget, BuilderDocument},
    id::valid_kebab_segment_with_limit,
    registry::{DeclarationState, OwnedDescriptor, ProviderStatus, RegistryCatalog, ResourceOwner},
    theme::{TemplateCandidateKind, ThemeManifest, valid_theme_asset_path},
};

pub(super) use serde::{Deserialize, Serialize};

pub(super) use crate::package::{
    V2_MAX_DECODED_BYTES, V2_MAX_FILES, V2_MAX_RASTER_BYTES, V2_MAX_TEXT_BYTES, V2_MAX_ZIP_BYTES,
    V2ZipError, read_v2_zip_entries, validate_theme_relative_path,
};

pub const MAX_ZIP_BYTES: usize = 64 * 1024;

/// Parsed, validated Theme Format V1 package.
#[derive(Debug, Clone)]
pub struct ThemePackage {
    pub manifest: ThemeManifest,
    pub manifest_json: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

// Active V1 JS/MJS/SVG asset cap is 512 KiB; retain shared text caps.
pub(super) const MAX_ACTIVE_ASSET_BYTES: usize = 512 * 1024;

pub(crate) const MAX_THEME_LOCALE_FILES: usize = 32;

/// Revalidate direct storage callers with the same manifest, path and
/// composition guarantees as the bounded ZIP parser.
pub(crate) fn validate_theme_files(
    files: BTreeMap<String, Vec<u8>>,
) -> Result<ThemePackage, V2ZipError> {
    if files.len() > V2_MAX_FILES {
        return Err(V2ZipError::PayloadTooLarge(
            "Theme v1 exceeds the file limit.",
        ));
    }
    let mut decoded_total = 0usize;
    for (path, data) in &files {
        validate_theme_relative_path(path).map_err(V2ZipError::BadRequest)?;
        let cap = theme_entry_cap_and_allowlist(path).map_err(V2ZipError::BadRequest)?;
        decoded_total = decoded_total.saturating_add(data.len());
        if data.len() > cap || decoded_total > V2_MAX_DECODED_BYTES {
            return Err(V2ZipError::PayloadTooLarge(
                "Theme v1 exceeds the file size limit.",
            ));
        }
    }
    let manifest_json = required_theme_utf8(&files, "theme.json")?.to_owned();
    let manifest: ThemeManifest = serde_json::from_str(&manifest_json)
        .map_err(|_| V2ZipError::BadRequest("theme.json does not conform to the theme v1 schema."))?;
    manifest.validate().map_err(V2ZipError::BadRequest)?;
    // Validate schema even for packages declaring no HTML templates; defaults
    // and sample option values must agree before any revision is installed.
    let option_schema = crate::storage::settings::parse_theme_options_schema(&manifest_json)
        .map_err(V2ZipError::BadRequest)?;
    if let Some(raw_sample) = manifest.sample.as_ref() {
        let sample: crate::storage::import::ThemeSampleManifest =
            serde_json::from_value(raw_sample.clone())
                .map_err(|_| V2ZipError::BadRequest("Invalid theme sample structure."))?;
        crate::storage::import::validate_sample_option_values(&sample, &option_schema)
            .map_err(V2ZipError::BadRequest)?;
    }
    let base_url_policy = crate::storage::settings::theme_url_policy(&manifest_json)
        .map_err(V2ZipError::BadRequest)?;
    let blocks =
        collect_package_blocks(&files, &manifest.theme_id).map_err(V2ZipError::BadRequest)?;
    let declarations = parse_theme_declarations(&manifest_json).map_err(V2ZipError::BadRequest)?;
    let (extra_site_opts, extra_theme_opts) =
        declared_extra_site_and_theme_options_fields(&declarations, &manifest.theme_id);
    let url_policy = base_url_policy
        .with_custom_options_pages(&declared_custom_options_pages_fields(&declarations))
        .with_extra_site_and_theme_options(&extra_site_opts, &extra_theme_opts);
    let theme_action_ids: Vec<String> = manifest
        .functions
        .as_ref()
        .map(|f| f.actions.iter().map(|a| a.id.clone()).collect())
        .unwrap_or_default();
    if let Some(extensions) = &manifest.admin_extensions {
        extensions
            .validate("theme", &theme_action_ids)
            .map_err(V2ZipError::BadRequest)?;
    }

    // Symmetry check for optional root functions.js
    let has_functions_file = files.contains_key("functions.js");
    if manifest.functions.is_some() != has_functions_file {
        return Err(V2ZipError::BadRequest(
            "Theme v1 must declare 'functions' in theme.json corresponding to the functions.js file at the root.",
        ));
    }
    if let Some(func_bytes) = files.get("functions.js") {
        let src = std::str::from_utf8(func_bytes)
            .map_err(|_| V2ZipError::BadRequest("The functions.js file must be valid UTF-8."))?;
        crate::plugin::js_runtime::validate_js_module_syntax(src)
            .map_err(|_| V2ZipError::BadRequest("The functions.js file has a JavaScript syntax error."))?;
    }

    // D01: every regular asset member must be explicitly listed in the
    // manifest, and every declared member must be present in the bounded ZIP.
    // The shared package reader has already rejected symlinks, duplicate
    // regular paths and unsafe traversal before we compare these exact sets.
    let declared_assets: BTreeSet<&str> = manifest.assets.iter().map(String::as_str).collect();
    let actual_assets: BTreeSet<&str> = files
        .keys()
        .filter(|path| path.starts_with("assets/"))
        .map(String::as_str)
        .collect();
    if declared_assets != actual_assets {
        return Err(V2ZipError::BadRequest(
            "Theme v1 declared assets do not match the actual files in the ZIP.",
        ));
    }

    // Only HTML and patterns explicitly permitted by the V1 manifest may
    // enter the package. Unreferenced executable templates are rejected.
    let mut declared = BTreeSet::from(["theme.json".to_string()]);
    if has_functions_file {
        declared.insert("functions.js".to_string());
    }
    let mut block_catalog = RegistryCatalog::<RegisteredBlockSchema>::new();
    for block in crate::storage::page::embedded_core_block_defs().values() {
        block_catalog.insert_loaded(
            block.block_id.clone(),
            OwnedDescriptor {
                owner: ResourceOwner::Core,
                status: ProviderStatus::Active,
                declaration_state: DeclarationState::Declared,
                descriptor: block.schema.clone(),
            },
        );
    }
    for (schema, _) in &blocks {
        declared.insert(format!(
            "blocks/{}/block.json",
            schema.id.split_once('/').unwrap().1
        ));
        declared.insert(format!(
            "blocks/{}/render.html",
            schema.id.split_once('/').unwrap().1
        ));
        block_catalog.insert_loaded(
            schema.id.clone(),
            OwnedDescriptor {
                owner: ResourceOwner::Theme(manifest.theme_id.clone()),
                status: ProviderStatus::Active,
                declaration_state: DeclarationState::Declared,
                descriptor: RegisteredBlockSchema {
                    schema: schema.clone(),
                },
            },
        );
    }
    validate_block_catalog_templates(&block_catalog).map_err(V2ZipError::BadRequest)?;
    let mut parts = BTreeMap::new();
    for (key, path) in &manifest.parts {
        let source = required_theme_utf8(&files, path)?;
        declared.insert(path.clone());
        parts.insert(key.clone(), source.to_owned());
    }
    let mut templates = BTreeMap::new();
    for declaration in &manifest.templates {
        let source = required_theme_utf8(&files, &declaration.file)?;
        declared.insert(declaration.file.clone());
        templates.insert(
            declaration
                .canonical_key()
                .map_err(V2ZipError::BadRequest)?,
            source.to_owned(),
        );
    }
    let mut layouts = BTreeMap::new();
    for layout in &manifest.page_layouts {
        let source = required_theme_utf8(&files, &layout.file)?;
        declared.insert(layout.file.clone());
        layouts.insert(layout.key.clone(), source.to_owned());
    }
    validate_theme_source_maps(
        &manifest,
        &templates,
        &parts,
        &layouts,
        &blocks,
        &url_policy,
        &declarations,
    )
    .map_err(V2ZipError::SourceDiagnostic)?;

    let mut lang_files_count = 0usize;
    let mut seen_lower_lang_paths = BTreeSet::new();
    for (path, raw) in &files {
        if path.starts_with("locales/") {
            return Err(V2ZipError::BadRequest(
                "Theme v1 does not support locales/*.json; use languages/*.{pot,po,mo}.",
            ));
        }
        if path.starts_with("languages/") {
            if !seen_lower_lang_paths.insert(path.to_ascii_lowercase()) {
                return Err(V2ZipError::BadRequest(
                    "Theme v1 has languages/ filenames that differ only in case.",
                ));
            }
            if lang_files_count >= MAX_THEME_LOCALE_FILES {
                return Err(V2ZipError::BadRequest(
                    "Theme v1 exceeds the limit of 32 languages/ files.",
                ));
            }
            if path.ends_with(".mo") {
                opendash_core::l10n::parse_mo(raw).map_err(|_| {
                    V2ZipError::BadRequest("Invalid .mo file in languages/.")
                })?;
            } else if path.ends_with(".po") {
                let text = std::str::from_utf8(raw).map_err(|_| {
                    V2ZipError::BadRequest("The .po file in languages/ must be UTF-8.")
                })?;
                opendash_core::l10n::compile_po_to_mo(text).map_err(|_| {
                    V2ZipError::BadRequest("Invalid .po file in languages/.")
                })?;
            } else if path.ends_with(".pot") {
                let text = std::str::from_utf8(raw).map_err(|_| {
                    V2ZipError::BadRequest("The .pot file in languages/ must be UTF-8.")
                })?;
                opendash_core::l10n::PotDocument::parse(text).map_err(|_| {
                    V2ZipError::BadRequest("Invalid .pot file in languages/.")
                })?;
            } else {
                return Err(V2ZipError::BadRequest(
                    "Files in languages/ of a v1 theme must have a .pot, .po, or .mo extension.",
                ));
            }
            lang_files_count += 1;
            declared.insert(path.clone());
        }
    }
    for pattern in &manifest.patterns {
        let source = required_theme_utf8(&files, &pattern.file)?;
        declared.insert(pattern.file.clone());
        let document = BuilderDocument::from_json(source.as_bytes())
            .map_err(|_| V2ZipError::BadRequest("Invalid Theme Pattern JSON."))?;
        document
            .validate_for_save(&block_catalog, &BuilderContextTarget::ThemePattern, None)
            .map_err(|_| V2ZipError::BadRequest("Invalid Theme Pattern Builder AST."))?;
        if let Some(path) = &pattern.preview_asset {
            let is_raster = [".png", ".jpg", ".jpeg", ".webp", ".gif"]
                .iter()
                .any(|ext| path.ends_with(ext));
            if !is_raster || !declared_assets.contains(path.as_str()) || !files.contains_key(path) {
                return Err(V2ZipError::BadRequest(
                    "Theme Pattern preview_asset must be a declared raster image that exists.",
                ));
            }
            declared.insert(path.clone());
        }
    }
    let effective_assets: Vec<String> = if manifest.assets.is_empty() {
        files
            .keys()
            .filter(|k| k.starts_with("assets/") && opendash_core::theme::valid_theme_asset_path(k))
            .cloned()
            .collect()
    } else {
        manifest.assets.clone()
    };
    let effective_asset_set: BTreeSet<&str> = effective_assets.iter().map(String::as_str).collect();
    for s in &manifest.styles {
        if !effective_asset_set.contains(s.src.as_str()) {
            return Err(V2ZipError::BadRequest(
                "Enqueued style refers to an asset that does not exist in the package.",
            ));
        }
    }
    for s in &manifest.scripts {
        if !effective_asset_set.contains(s.src.as_str()) {
            return Err(V2ZipError::BadRequest(
                "Enqueued script refers to an asset that does not exist in the package.",
            ));
        }
    }
    let mut icon_count = 0usize;
    for (path, raw) in &files {
        if path.starts_with("assets/") {
            if path.ends_with(".css") {
                let css = std::str::from_utf8(raw)
                    .map_err(|_| V2ZipError::BadRequest("Theme v1 CSS must be valid UTF-8."))?;
                crate::template_sec::validate_safe_css_for_path(css, Some(path))
                    .map_err(V2ZipError::BadRequest)?;
            } else if path.ends_with(".js") || path.ends_with(".mjs") || path.ends_with(".svg") {
                std::str::from_utf8(raw)
                    .map_err(|_| V2ZipError::BadRequest("Theme v1 JS/SVG must be valid UTF-8."))?;
            }
        } else if let Some(icon_file) = path.strip_prefix("icons/") {
            icon_count += 1;
            if icon_count > opendash_core::icons::MAX_CUSTOM_THEME_ICONS {
                return Err(V2ZipError::BadRequest(
                    "Theme v1 exceeds the limit of 256 custom icons.",
                ));
            }
            let icon_name = icon_file.strip_suffix(".svg").unwrap_or("");
            let raw_svg = std::str::from_utf8(raw)
                .map_err(|_| V2ZipError::BadRequest("Custom SVG icon must be valid UTF-8."))?;
            opendash_core::icons::sanitize_custom_svg_icon(icon_name, raw_svg)
                .map_err(V2ZipError::BadRequest)?;
        } else if path.ends_with(".html")
            && matches!(
                path.split('/').next().unwrap_or(""),
                "partials" | "layouts" | "macros" | "template-part"
            )
        {
            std::str::from_utf8(raw)
                .map_err(|_| V2ZipError::BadRequest("HTML template must be valid UTF-8."))?;
        } else if !declared.contains(path) {
            return Err(V2ZipError::BadRequest(
                "Theme v1 package contains a file not declared in theme.json.",
            ));
        }
    }

    Ok(ThemePackage {
        manifest,
        manifest_json,
        files,
    })
}

pub const MAX_THEME_DIR_DEPTH: usize = 16;

#[derive(Debug, Clone, Serialize)]
pub struct ThemeCheckSummary {
    pub ok: bool,
    pub theme_id: String,
    pub version: String,
    pub templates: Vec<String>,
    pub parts: Vec<String>,
    pub page_layouts: Vec<String>,
    pub patterns: Vec<String>,
    pub blocks: Vec<String>,
    pub assets: Vec<String>,
    pub options_count: usize,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_functions: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeDeclarations {
    #[serde(default)]
    pub content_types: Vec<ThemeContentTypeDeclaration>,
    #[serde(default)]
    pub taxonomy_eligibility: Vec<ThemeTaxonomyEligibilityDeclaration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taxonomy_definitions: Vec<opendash_core::content::TaxonomyDeclaration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field_groups: Vec<opendash_core::content::ManifestFieldGroupInput>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options_pages: Vec<opendash_core::content::CustomOptionsPageDeclaration>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeContentTypeDeclaration {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singular_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub taxonomies: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<opendash_core::content::ContentTypeSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewrite_base: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeTaxonomyEligibilityDeclaration {
    pub content_type: String,
    #[serde(default)]
    pub taxonomies: Vec<String>,
}
