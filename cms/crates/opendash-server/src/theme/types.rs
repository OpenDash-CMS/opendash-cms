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
    theme::{
        TemplateCandidateKind, TemplateDiagnostic, ThemeManifest, ThemePatternFile,
        resolve_effective_manifest, valid_theme_asset_path,
    },
};

pub(super) use serde::{Deserialize, Serialize};

pub(super) use crate::package::{
    V2_MAX_RASTER_BYTES, V2_MAX_TEXT_BYTES, V2_MAX_THEME_DECODED_BYTES, V2_MAX_THEME_FILES,
    V2_MAX_ZIP_BYTES, V2ZipError, read_v2_zip_entries_with_options, validate_theme_relative_path,
};

pub const MAX_ZIP_BYTES: usize = 64 * 1024;

/// Parsed, validated Theme Format V1 package.
#[derive(Debug, Clone)]
pub struct ThemePackage {
    pub manifest: ThemeManifest,
    pub manifest_json: String,
    pub files: BTreeMap<String, Vec<u8>>,
    pub loader_templates: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

// Active V1 JS/MJS/SVG asset cap is 512 KiB; retain shared text caps.
pub(super) const MAX_ACTIVE_ASSET_BYTES: usize = 512 * 1024;

pub(crate) const MAX_THEME_LOCALE_FILES: usize = 32;

/// Revalidate direct storage callers with the same manifest, path and
/// composition guarantees as the bounded ZIP parser.
pub(crate) fn validate_theme_files(
    files: BTreeMap<String, Vec<u8>>,
) -> Result<ThemePackage, V2ZipError> {
    validate_theme_files_detailed(files).map_err(ThemeValidationError::into_v2_zip_error)
}

pub(crate) fn validate_theme_files_detailed(
    files: BTreeMap<String, Vec<u8>>,
) -> Result<ThemePackage, ThemeValidationError> {
    run_on_parser_stack(|| validate_theme_files_detailed_inner(files)).unwrap_or_else(|msg| {
        Err(ThemeValidationError::from_summary(
            msg.clone(),
            V2ZipError::SourceDiagnostic(msg),
        ))
    })
}

fn validate_theme_files_detailed_inner(
    files: BTreeMap<String, Vec<u8>>,
) -> Result<ThemePackage, ThemeValidationError> {
    if files.len() > V2_MAX_THEME_FILES {
        return Err(ThemeValidationError::from_summary(
            "Theme v1 vượt quá giới hạn file.",
            V2ZipError::PayloadTooLarge("Theme v1 vượt quá giới hạn file."),
        ));
    }
    let mut decoded_total = 0usize;
    for (path, data) in &files {
        validate_theme_relative_path(path)
            .map_err(|msg| bad_request_err(path, "invalid_path", msg))?;
        let cap = theme_entry_cap_and_allowlist(path)
            .map_err(|msg| bad_request_err(path, "disallowed_file", msg))?;
        decoded_total = decoded_total.saturating_add(data.len());
        if data.len() > cap || decoded_total > V2_MAX_THEME_DECODED_BYTES {
            return Err(ThemeValidationError::from_diag(
                "Theme v1 vượt quá giới hạn kích thước file.",
                TemplateDiagnostic::new(
                    path,
                    "file_too_large",
                    "Theme v1 vượt quá giới hạn kích thước file.",
                ),
                V2ZipError::PayloadTooLarge("Theme v1 vượt quá giới hạn kích thước file."),
            ));
        }
    }
    let manifest_json = required_theme_utf8(&files, "theme.json")
        .map_err(|e| match e {
            V2ZipError::BadRequest(msg) | V2ZipError::PayloadTooLarge(msg) => {
                bad_request_err("theme.json", "missing_manifest", msg)
            }
            V2ZipError::SourceDiagnostic(msg) => ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new("theme.json", "missing_manifest", msg.clone()),
                V2ZipError::SourceDiagnostic(msg),
            ),
        })?
        .to_owned();
    let raw_manifest: ThemeManifest = serde_json::from_str(&manifest_json).map_err(|err| {
        ThemeValidationError::from_diag(
            "theme.json không đúng schema theme v1.",
            diag_from_json_error("theme.json", manifest_json.as_bytes(), &err),
            V2ZipError::BadRequest("theme.json không đúng schema theme v1."),
        )
    })?;
    raw_manifest
        .validate_structural()
        .map_err(|msg| bad_request_err("theme.json", "invalid_manifest", msg))?;

    if raw_manifest
        .assets
        .iter()
        .any(|asset| !files.contains_key(asset))
    {
        return Err(bad_request_err(
            "theme.json",
            "missing_declared_asset",
            "Theme v1 khai báo asset không tồn tại trong gói.",
        ));
    }

    let explicit_pattern_files: BTreeSet<&str> = raw_manifest
        .patterns
        .iter()
        .map(|p| p.file.as_str())
        .collect();
    let (pattern_meta, mut parsed_patterns) =
        collect_pattern_files(&files, &explicit_pattern_files)?;
    let file_paths: BTreeSet<String> = files.keys().cloned().collect();
    let manifest = resolve_effective_manifest(&raw_manifest, &file_paths, &pattern_meta)
        .map_err(|msg| bad_request_err("theme.json", "manifest_resolution_error", msg))?;

    let option_schema = crate::storage::settings::parse_theme_options_schema(&manifest_json)
        .map_err(|msg| bad_request_err("theme.json", "invalid_options_schema", msg))?;
    if let Some(raw_sample) = manifest.sample.as_ref() {
        let sample: crate::storage::import::ThemeSampleManifest =
            serde_json::from_value(raw_sample.clone()).map_err(|_| {
                bad_request_err(
                    "theme.json",
                    "invalid_sample",
                    "Theme sample có cấu trúc không hợp lệ.",
                )
            })?;
        crate::storage::import::validate_sample_option_values(&sample, &option_schema)
            .map_err(|msg| bad_request_err("theme.json", "invalid_sample", msg))?;
    }
    let declarations = parse_theme_declarations(&manifest_json)
        .map_err(|msg| bad_request_err("theme.json", "invalid_declarations", msg))?;
    let block_policy = build_theme_block_url_policy(
        &manifest_json,
        &manifest.assets,
        &manifest.theme_id,
        &declarations,
    )
    .map_err(|msg| bad_request_err("theme.json", "invalid_url_policy", msg))?;
    let blocks =
        collect_package_blocks_detailed(&files, &manifest.theme_id, Some(&block_policy))?;
    let base_url_policy =
        crate::storage::settings::theme_url_policy_with_assets(&manifest_json, &manifest.assets)
            .map_err(|msg| bad_request_err("theme.json", "invalid_url_policy", msg))?;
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
            .map_err(|msg| bad_request_err("theme.json", "invalid_admin_extensions", msg))?;
    }

    let has_functions_file = files.contains_key("functions.js");
    if manifest.functions.is_some() != has_functions_file {
        return Err(bad_request_err(
            "theme.json",
            "functions_mismatch",
            "Theme v1 phải khai báo 'functions' trong theme.json tương ứng với file functions.js ở root.",
        ));
    }
    if let Some(func_bytes) = files.get("functions.js") {
        let src = std::str::from_utf8(func_bytes).map_err(|_| {
            bad_request_err(
                "functions.js",
                "invalid_utf8",
                "File functions.js phải là UTF-8 hợp lệ.",
            )
        })?;
        if let Err(err) = crate::plugin::js_runtime::validate_js_module_syntax(src) {
            return Err(ThemeValidationError::from_diag(
                "File functions.js có lỗi cú pháp JavaScript.",
                diag_from_js_error("functions.js", src, &err),
                V2ZipError::BadRequest("File functions.js có lỗi cú pháp JavaScript."),
            ));
        }
    }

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
    validate_block_catalog_templates(&block_catalog)
        .map_err(|msg| bad_request_err("blocks", "invalid_block_catalog", msg))?;
    let mut parts = BTreeMap::new();
    for (key, path) in &manifest.parts {
        let source = required_theme_utf8(&files, path).map_err(|e| match e {
            V2ZipError::BadRequest(msg) | V2ZipError::PayloadTooLarge(msg) => {
                bad_request_err(path, "invalid_part", msg)
            }
            V2ZipError::SourceDiagnostic(msg) => ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new(path, "invalid_part", msg.clone()),
                V2ZipError::SourceDiagnostic(msg),
            ),
        })?;
        declared.insert(path.clone());
        parts.insert(key.clone(), source.to_owned());
    }
    let mut templates = BTreeMap::new();
    for declaration in &manifest.templates {
        let source = required_theme_utf8(&files, &declaration.file).map_err(|e| match e {
            V2ZipError::BadRequest(msg) | V2ZipError::PayloadTooLarge(msg) => {
                bad_request_err(&declaration.file, "invalid_template", msg)
            }
            V2ZipError::SourceDiagnostic(msg) => ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new(&declaration.file, "invalid_template", msg.clone()),
                V2ZipError::SourceDiagnostic(msg),
            ),
        })?;
        declared.insert(declaration.file.clone());
        templates.insert(
            declaration
                .canonical_key()
                .map_err(|msg| bad_request_err(&declaration.file, "invalid_template_key", msg))?,
            source.to_owned(),
        );
    }
    let mut layouts = BTreeMap::new();
    for layout in &manifest.page_layouts {
        let source = required_theme_utf8(&files, &layout.file).map_err(|e| match e {
            V2ZipError::BadRequest(msg) | V2ZipError::PayloadTooLarge(msg) => {
                bad_request_err(&layout.file, "invalid_layout", msg)
            }
            V2ZipError::SourceDiagnostic(msg) => ThemeValidationError::from_diag(
                msg.clone(),
                TemplateDiagnostic::new(&layout.file, "invalid_layout", msg.clone()),
                V2ZipError::SourceDiagnostic(msg),
            ),
        })?;
        declared.insert(layout.file.clone());
        layouts.insert(layout.key.clone(), source.to_owned());
    }
    let loader_templates = collect_loader_templates(&files)?;
    for path in loader_templates.keys() {
        declared.insert(path.clone());
    }
    validate_theme_source_maps_detailed_with_loader(
        &manifest,
        &templates,
        &parts,
        &layouts,
        &loader_templates,
        &blocks,
        &url_policy,
        &declarations,
    )?;

    let mut lang_files_count = 0usize;
    let mut seen_lower_lang_paths = BTreeSet::new();
    for (path, raw) in &files {
        if path.starts_with("locales/") {
            return Err(bad_request_err(
                path,
                "unsupported_locales_dir",
                "Theme v1 không hỗ trợ locales/*.json; hãy dùng languages/*.{pot,po,mo}.",
            ));
        }
        if path.starts_with("languages/") {
            if !seen_lower_lang_paths.insert(path.to_ascii_lowercase()) {
                return Err(bad_request_err(
                    path,
                    "duplicate_l10n_path",
                    "Theme v1 có file languages/ trùng tên hoa/thường.",
                ));
            }
            if lang_files_count >= MAX_THEME_LOCALE_FILES {
                return Err(bad_request_err(
                    path,
                    "too_many_l10n_files",
                    "Theme v1 vượt quá giới hạn 32 file languages/.",
                ));
            }
            if path.ends_with(".mo") {
                opendash_core::l10n::parse_mo(raw).map_err(|_| {
                    bad_request_err(
                        path,
                        "invalid_mo",
                        "File .mo trong languages/ không hợp lệ.",
                    )
                })?;
            } else if path.ends_with(".po") {
                let text = std::str::from_utf8(raw).map_err(|_| {
                    bad_request_err(
                        path,
                        "invalid_utf8",
                        "File .po trong languages/ phải là UTF-8.",
                    )
                })?;
                opendash_core::l10n::compile_po_to_mo(text).map_err(|_| {
                    bad_request_err(
                        path,
                        "invalid_po",
                        "File .po trong languages/ không hợp lệ.",
                    )
                })?;
            } else if path.ends_with(".pot") {
                let text = std::str::from_utf8(raw).map_err(|_| {
                    bad_request_err(
                        path,
                        "invalid_utf8",
                        "File .pot trong languages/ phải là UTF-8.",
                    )
                })?;
                opendash_core::l10n::PotDocument::parse(text).map_err(|_| {
                    bad_request_err(
                        path,
                        "invalid_pot",
                        "File .pot trong languages/ không hợp lệ.",
                    )
                })?;
            } else {
                return Err(bad_request_err(
                    path,
                    "invalid_l10n_ext",
                    "File trong languages/ của theme v1 phải có đuôi .pot, .po hoặc .mo.",
                ));
            }
            lang_files_count += 1;
            declared.insert(path.clone());
        }
    }
    let effective_asset_set: BTreeSet<&str> = manifest.assets.iter().map(String::as_str).collect();
    for pattern in &manifest.patterns {
        let source = required_theme_utf8(&files, &pattern.file).map_err(|_| {
            bad_request_err(
                &pattern.file,
                "missing_pattern",
                "Theme Pattern JSON không hợp lệ.",
            )
        })?;
        declared.insert(pattern.file.clone());
        let document = if let Some(doc) = parsed_patterns.remove(&pattern.file) {
            doc
        } else {
            ThemePatternFile::from_json(source.as_bytes())
                .map(|(_, doc)| doc)
                .map_err(|_| {
                    bad_request_err(
                        &pattern.file,
                        "invalid_pattern",
                        "Theme Pattern JSON không hợp lệ.",
                    )
                })?
        };
        document
            .validate_for_save(&block_catalog, &BuilderContextTarget::ThemePattern, None)
            .map_err(|_| {
                bad_request_err(
                    &pattern.file,
                    "invalid_pattern_ast",
                    "Theme Pattern Builder AST không hợp lệ.",
                )
            })?;
        if let Some(path) = &pattern.preview_asset {
            let is_raster = [".png", ".jpg", ".jpeg", ".webp", ".gif"]
                .iter()
                .any(|ext| path.ends_with(ext));
            if !is_raster
                || !effective_asset_set.contains(path.as_str())
                || !files.contains_key(path)
            {
                return Err(bad_request_err(
                    path,
                    "invalid_pattern_preview",
                    "Theme Pattern preview_asset phải là ảnh raster đã khai báo và tồn tại.",
                ));
            }
            declared.insert(path.clone());
        }
    }
    for s in &manifest.styles {
        if !effective_asset_set.contains(s.src.as_str()) {
            return Err(bad_request_err(
                &s.src,
                "missing_style_asset",
                "Style enqueue trỏ tới asset không tồn tại trong gói.",
            ));
        }
    }
    for s in &manifest.scripts {
        if !effective_asset_set.contains(s.src.as_str()) {
            return Err(bad_request_err(
                &s.src,
                "missing_script_asset",
                "Script enqueue trỏ tới asset không tồn tại trong gói.",
            ));
        }
    }
    let mut icon_count = 0usize;
    let mut warnings = Vec::new();
    for (path, raw) in &files {
        if path.starts_with("assets/") {
            if path.ends_with(".css") {
                let css = std::str::from_utf8(raw).map_err(|_| {
                    bad_request_err(path, "invalid_utf8", "Theme v1 CSS phải là UTF-8 hợp lệ.")
                })?;
                if let Err(msg) = crate::template_sec::validate_safe_css_for_path(css, Some(path)) {
                    return Err(ThemeValidationError::from_diag(
                        msg,
                        diag_from_css_error(path, css, msg),
                        V2ZipError::BadRequest(msg),
                    ));
                }
            } else if path.ends_with(".js") || path.ends_with(".mjs") || path.ends_with(".svg") {
                std::str::from_utf8(raw).map_err(|_| {
                    bad_request_err(
                        path,
                        "invalid_utf8",
                        "Theme v1 JS/SVG phải là UTF-8 hợp lệ.",
                    )
                })?;
            }
        } else if let Some(icon_file) = path.strip_prefix("icons/") {
            icon_count += 1;
            if icon_count > opendash_core::icons::MAX_CUSTOM_THEME_ICONS {
                return Err(bad_request_err(
                    path,
                    "too_many_icons",
                    "Theme v1 vượt quá giới hạn 256 custom icons.",
                ));
            }
            let icon_name = icon_file.strip_suffix(".svg").unwrap_or("");
            let raw_svg = std::str::from_utf8(raw).map_err(|_| {
                bad_request_err(
                    path,
                    "invalid_utf8",
                    "Custom SVG icon phải là UTF-8 hợp lệ.",
                )
            })?;
            opendash_core::icons::sanitize_custom_svg_icon(icon_name, raw_svg)
                .map_err(|msg| bad_request_err(path, "invalid_svg_icon", msg))?;
        } else if path.ends_with(".html")
            && matches!(
                path.split('/').next().unwrap_or(""),
                "partials" | "layouts" | "macros" | "template-part"
            )
        {
            std::str::from_utf8(raw).map_err(|_| {
                bad_request_err(path, "invalid_utf8", "Template HTML phải là UTF-8 hợp lệ.")
            })?;
        } else if !path.contains('/') && path.ends_with(".html") && !declared.contains(path) {
            std::str::from_utf8(raw).map_err(|_| {
                bad_request_err(path, "invalid_utf8", "Template HTML phải là UTF-8 hợp lệ.")
            })?;
            if matches!(path.as_str(), "header.html" | "footer.html") {
                warnings.push(format!(
                    "Root file '{path}' was ignored at runtime; move reusable parts into template-part/{path}."
                ));
            } else {
                warnings.push(format!(
                    "Unrecognized root HTML file '{path}' was ignored at runtime."
                ));
            }
        } else if !declared.contains(path) {
            return Err(bad_request_err(
                path,
                "undeclared_file",
                "Gói theme v1 có file chưa được khai báo trong theme.json.",
            ));
        }
    }

    Ok(ThemePackage {
        manifest,
        manifest_json,
        files,
        loader_templates,
        warnings,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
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
