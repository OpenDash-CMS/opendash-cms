//! Pre-save validation, allowlist checks, and 422 diagnostic builders for the Theme Code Editor.

use std::collections::{BTreeMap, BTreeSet};

use opendash_core::{
    block_schema::{BlockCategory, BlockSchema},
    builder::BuilderContextTarget,
    id::{valid_kebab_segment_with_limit, valid_package_id},
    l10n::{PotDocument, compile_po_to_mo},
    registry::{DeclarationState, OwnedDescriptor, ProviderStatus, RegistryCatalog, ResourceOwner},
    theme::{ThemeManifest, ThemePatternFile, resolve_effective_manifest},
};

use super::file_editor_fs::{classify_file, diag_err};
use crate::{
    package::{
        V2_MAX_THEME_ASSET_TEXT_BYTES, V2_MAX_THEME_DECODED_BYTES, V2_MAX_THEME_FILES, V2ZipError,
    },
    theme::{
        ThemeValidationError, diag_from_css_error, diag_from_js_error, diag_from_json_error,
        diag_from_template_message, theme_entry_cap_and_allowlist,
        validate_theme_source_maps_detailed_with_loader,
    },
};

pub(crate) struct PutValidationOutcome {
    pub warnings: Vec<String>,
    pub synced_block: bool,
}

fn complete_blocks_from_map(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
) -> Result<Vec<(BlockSchema, String)>, ThemeValidationError> {
    let mut slugs = BTreeSet::new();
    for path in files.keys().filter(|p| p.starts_with("blocks/")) {
        if let Some((slug, _)) = path.strip_prefix("blocks/").and_then(|r| r.split_once('/'))
            && files.contains_key(&format!("blocks/{slug}/block.json"))
            && files.contains_key(&format!("blocks/{slug}/render.html"))
        {
            slugs.insert(slug.to_owned());
        }
    }
    let mut subset = BTreeMap::new();
    for slug in slugs {
        for leaf in ["block.json", "render.html"] {
            let key = format!("blocks/{slug}/{leaf}");
            if let Some(val) = files.get(&key) {
                subset.insert(key, val.clone());
            }
        }
    }
    crate::theme::collect_package_blocks_detailed(&subset, owner_id, theme_policy)
}

fn collect_sim_loader_templates(
    sim_files: &BTreeMap<String, Vec<u8>>,
    extra_loader: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, ThemeValidationError> {
    let mut loader_templates = extra_loader.clone();
    for (path, bytes) in sim_files {
        if crate::theme::is_loader_template_path(path) {
            let src = std::str::from_utf8(bytes)
                .map_err(|_| diag_err(path, "invalid_utf8", format!("File '{path}' must be UTF-8.")))?
                .to_owned();
            loader_templates.insert(path.clone(), src.clone());
            if let Some((_, rel)) = crate::theme::parse_theme_plugin_template_path(path) {
                loader_templates.insert(rel.to_owned(), src);
            }
        }
    }
    Ok(loader_templates)
}

fn theme_block_policy_from_sim(
    sim_files: &BTreeMap<String, Vec<u8>>,
    expected_theme_id: &str,
    extra_loader: &BTreeMap<String, String>,
) -> Result<Option<crate::template_sec::ThemeUrlPolicy>, ThemeValidationError> {
    let Some(bytes) = sim_files.get("theme.json") else {
        return Ok(None);
    };
    let manifest_json = std::str::from_utf8(bytes)
        .map_err(|_| diag_err("theme.json", "invalid_utf8", "theme.json phải là UTF-8."))?;
    let raw_manifest: ThemeManifest = serde_json::from_slice(bytes).map_err(|_| {
        diag_err(
            "theme.json",
            "invalid_manifest",
            "theme.json không đúng schema theme v1.",
        )
    })?;
    let file_paths: BTreeSet<String> = sim_files.keys().cloned().collect();
    let manifest = resolve_effective_manifest(&raw_manifest, &file_paths, &BTreeMap::new())
        .map_err(|msg| diag_err("theme.json", "manifest_resolution_error", msg))?;
    let decls = crate::theme::parse_theme_declarations(manifest_json)
        .map_err(|msg| diag_err("theme.json", "invalid_declarations", msg))?;
    let loader_templates = collect_sim_loader_templates(sim_files, extra_loader)?;
    let policy = crate::theme::build_theme_block_url_policy(
        manifest_json,
        &manifest.assets,
        expected_theme_id,
        &decls,
    )
    .map_err(|msg| diag_err("theme.json", "invalid_url_policy", msg))?
    .with_block_loader_templates(crate::theme::filter_block_loader_templates(
        &loader_templates,
    ));
    Ok(Some(policy))
}

fn validate_theme_sources_for_sim_with_extra(
    sim_files: &BTreeMap<String, Vec<u8>>,
    expected_theme_id: &str,
    extra_loader: &BTreeMap<String, String>,
) -> Result<(), ThemeValidationError> {
    let manifest_bytes = sim_files.get("theme.json").ok_or_else(|| {
        diag_err(
            "theme.json",
            "missing_manifest",
            "The theme.json file is missing.",
        )
    })?;
    let manifest_json = std::str::from_utf8(manifest_bytes)
        .map_err(|_| diag_err("theme.json", "invalid_utf8", "theme.json must be UTF-8."))?;
    let raw_manifest: ThemeManifest = serde_json::from_slice(manifest_bytes).map_err(|err| {
        ThemeValidationError::from_diag(
            "theme.json does not conform to the theme v1 schema.",
            diag_from_json_error("theme.json", manifest_bytes, &err),
            V2ZipError::BadRequest("theme.json does not conform to the theme v1 schema."),
        )
    })?;
    raw_manifest
        .validate_structural()
        .map_err(|msg| diag_err("theme.json", "invalid_manifest", msg))?;
    if raw_manifest.theme_id != expected_theme_id {
        return Err(diag_err(
            "theme.json",
            "theme_id_immutable",
            "The theme_id cannot be changed during live editing.",
        ));
    }
    let mut pattern_meta = BTreeMap::new();
    for (path, bytes) in sim_files {
        if path.starts_with("patterns/")
            && path.ends_with(".json")
            && let Ok((meta, _)) = ThemePatternFile::from_json(bytes)
        {
            pattern_meta.insert(path.clone(), meta);
        }
    }
    let file_paths: BTreeSet<String> = sim_files.keys().cloned().collect();
    let manifest = resolve_effective_manifest(&raw_manifest, &file_paths, &pattern_meta)
        .map_err(|msg| diag_err("theme.json", "manifest_resolution_error", msg))?;
    let declarations = crate::theme::parse_theme_declarations(manifest_json)
        .map_err(|msg| diag_err("theme.json", "invalid_declarations", msg))?;
    let loader_templates = collect_sim_loader_templates(sim_files, extra_loader)?;
    let block_policy = crate::theme::build_theme_block_url_policy(
        manifest_json,
        &manifest.assets,
        &manifest.theme_id,
        &declarations,
    )
    .map_err(|msg| diag_err("theme.json", "invalid_url_policy", msg))?
    .with_block_loader_templates(crate::theme::filter_block_loader_templates(
        &loader_templates,
    ));
    let blocks = complete_blocks_from_map(sim_files, &manifest.theme_id, Some(&block_policy))?;
    let url_policy =
        crate::storage::settings::theme_url_policy_with_assets(manifest_json, &manifest.assets)
            .map_err(|msg| diag_err("theme.json", "invalid_url_policy", msg))?;

    let read_str = |rel: &str| -> Result<String, ThemeValidationError> {
        let bytes = sim_files
            .get(rel)
            .ok_or_else(|| diag_err(rel, "missing_file", format!("File '{rel}' is missing.")))?;
        String::from_utf8(bytes.clone())
            .map_err(|_| diag_err(rel, "invalid_utf8", format!("File '{rel}' must be UTF-8.")))
    };
    let mut templates = BTreeMap::new();
    for decl in &manifest.templates {
        let key = decl
            .canonical_key()
            .map_err(|msg| diag_err(&decl.file, "invalid_template_key", msg))?;
        templates.insert(key, read_str(&decl.file)?);
    }
    let mut parts = BTreeMap::new();
    for (k, f) in &manifest.parts {
        parts.insert(k.clone(), read_str(f)?);
    }
    let mut layouts = BTreeMap::new();
    for l in &manifest.page_layouts {
        layouts.insert(l.key.clone(), read_str(&l.file)?);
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
    )
}

pub(crate) fn validate_put_candidate(
    sim_files: BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    bytes: &[u8],
    expected_theme_id: &str,
) -> Result<PutValidationOutcome, ThemeValidationError> {
    validate_put_candidate_with_extra_loader(
        sim_files,
        rel_path,
        bytes,
        expected_theme_id,
        &BTreeMap::new(),
    )
}

pub(crate) fn validate_put_candidate_with_extra_loader(
    mut sim_files: BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    bytes: &[u8],
    expected_theme_id: &str,
    extra_loader: &BTreeMap<String, String>,
) -> Result<PutValidationOutcome, ThemeValidationError> {
    let class = classify_file(rel_path);
    if !class.editable {
        return Err(diag_err(
            rel_path,
            "readonly_file",
            "This file is read-only in the Code Editor.",
        ));
    }
    let cap = theme_entry_cap_and_allowlist(rel_path)
        .map_err(|msg| diag_err(rel_path, "disallowed_path", msg))?
        .min(V2_MAX_THEME_ASSET_TEXT_BYTES);
    if bytes.len() > cap {
        return Err(diag_err(
            rel_path,
            "file_too_large",
            format!("The file size exceeds the limit of {cap} bytes."),
        ));
    }
    let src = std::str::from_utf8(bytes).map_err(|_| {
        diag_err(
            rel_path,
            "invalid_utf8",
            "File content must be valid UTF-8.",
        )
    })?;
    sim_files.insert(rel_path.to_owned(), bytes.to_vec());
    if sim_files.len() > V2_MAX_THEME_FILES {
        return Err(diag_err(
            rel_path,
            "too_many_files",
            "The theme exceeds the limit of 1024 files.",
        ));
    }
    let total: usize = sim_files.values().map(Vec::len).sum();
    if total > V2_MAX_THEME_DECODED_BYTES {
        return Err(diag_err(
            rel_path,
            "theme_too_large",
            "The total theme size exceeds 64 MiB.",
        ));
    }

    let mut warnings = Vec::new();
    let mut synced_block = true;

    match class.kind {
        "manifest" => {
            let raw_manifest: ThemeManifest = serde_json::from_slice(bytes).map_err(|err| {
                ThemeValidationError::from_diag(
                    "theme.json does not conform to the theme v1 schema.",
                    diag_from_json_error("theme.json", bytes, &err),
                    V2ZipError::BadRequest("theme.json does not conform to the theme v1 schema."),
                )
            })?;
            raw_manifest
                .validate_structural()
                .map_err(|msg| diag_err("theme.json", "invalid_manifest", msg))?;
            if raw_manifest.theme_id != expected_theme_id {
                return Err(diag_err(
                    "theme.json",
                    "theme_id_immutable",
                    "The theme_id in theme.json cannot be changed.",
                ));
            }
            crate::theme::parse_theme_declarations(src)
                .map_err(|msg| diag_err("theme.json", "invalid_declarations", msg))?;
            crate::storage::settings::parse_theme_options_schema(src)
                .map_err(|msg| diag_err("theme.json", "invalid_options_schema", msg))?;
            if raw_manifest.functions.is_some() && !sim_files.contains_key("functions.js") {
                return Err(diag_err(
                    "theme.json",
                    "functions_missing",
                    "The manifest declares 'functions' but functions.js is missing.",
                ));
            }
            validate_theme_sources_for_sim_with_extra(&sim_files, expected_theme_id, extra_loader)?;
        }
        "functions" => {
            if let Err(err) = crate::plugin::js_runtime::validate_js_module_syntax(src) {
                return Err(ThemeValidationError::from_diag(
                    "functions.js has a JavaScript syntax error.",
                    diag_from_js_error("functions.js", src, &err),
                    V2ZipError::BadRequest("functions.js has a JavaScript syntax error."),
                ));
            }
            let declared = sim_files
                .get("theme.json")
                .and_then(|b| serde_json::from_slice::<ThemeManifest>(b).ok())
                .is_some_and(|m| m.functions.is_some());
            if !declared {
                warnings.push("The theme does not declare 'functions' in theme.json; add 'functions' to enable the runtime.".to_owned());
            }
        }
        "block" => {
            let Some((bslug, _leaf)) = rel_path
                .strip_prefix("blocks/")
                .and_then(|r| r.split_once('/'))
            else {
                return Err(diag_err(
                    rel_path,
                    "invalid_block_path",
                    "Invalid block path.",
                ));
            };
            if !valid_kebab_segment_with_limit(bslug, 32) || !valid_package_id(expected_theme_id) {
                return Err(diag_err(
                    rel_path,
                    "invalid_block_slug",
                    "Invalid block slug or theme_id.",
                ));
            }
            let json_path = format!("blocks/{bslug}/block.json");
            let html_path = format!("blocks/{bslug}/render.html");
            match (sim_files.get(&json_path), sim_files.get(&html_path)) {
                (Some(jb), Some(hb)) => {
                    let schema: BlockSchema = serde_json::from_slice(jb).map_err(|err| {
                        ThemeValidationError::from_diag(
                            "block.json không đúng schema v1.",
                            diag_from_json_error(&json_path, jb, &err),
                            V2ZipError::BadRequest("block.json không đúng schema v1."),
                        )
                    })?;
                    schema
                        .validate(expected_theme_id)
                        .map_err(|m| diag_err(&json_path, "invalid_block_schema", m))?;
                    if schema.id != format!("{expected_theme_id}/{bslug}") {
                        return Err(diag_err(
                            &json_path,
                            "block_id_mismatch",
                            "ID block không khớp thư mục blocks/<slug>.",
                        ));
                    }
                    let html = std::str::from_utf8(hb).map_err(|_| {
                        diag_err(&html_path, "invalid_utf8", "render.html must be UTF-8.")
                    })?;
                    let block_policy = theme_block_policy_from_sim(&sim_files, expected_theme_id, extra_loader)?;
                    crate::template_sec::validate_block_template_trusted_with_policy(
                        &schema.id,
                        html,
                        &schema,
                        schema.supports_children,
                        block_policy.as_ref(),
                    )
                    .map_err(|msg| {
                        ThemeValidationError::from_diag(
                            format!("{html_path}: {msg}"),
                            diag_from_template_message(&html_path, html, msg),
                            V2ZipError::BadRequest(msg),
                        )
                    })?;
                }
                (Some(jb), None) => {
                    synced_block = false;
                    let schema: BlockSchema = serde_json::from_slice(jb).map_err(|err| {
                        ThemeValidationError::from_diag(
                            "block.json không đúng schema v1.",
                            diag_from_json_error(&json_path, jb, &err),
                            V2ZipError::BadRequest("block.json không đúng schema v1."),
                        )
                    })?;
                    schema
                        .validate(expected_theme_id)
                        .map_err(|m| diag_err(&json_path, "invalid_block_schema", m))?;
                    if schema.id != format!("{expected_theme_id}/{bslug}") {
                        return Err(diag_err(
                            &json_path,
                            "block_id_mismatch",
                            "ID block không khớp thư mục blocks/<slug>.",
                        ));
                    }
                    warnings.push(format!(
                        "Block '{bslug}' will not sync to the runtime until {html_path} is created."
                    ));
                }
                (None, Some(_)) => {
                    synced_block = false;
                    let dummy = BlockSchema {
                        schema_version: opendash_core::block_schema::BLOCK_SCHEMA_VERSION,
                        id: format!("{expected_theme_id}/{bslug}"),
                        title: bslug.to_owned(),
                        category: BlockCategory::Content,
                        icon: None,
                        render: "template".to_owned(),
                        supports_children: true,
                        allowed_parents: None,
                        allowed_children: None,
                        allowed_contexts: None,
                        default_children: vec![],
                        presets: vec![],
                        fields: vec![],
                    };
                    let block_policy = theme_block_policy_from_sim(&sim_files, expected_theme_id, extra_loader)?;
                    crate::template_sec::validate_block_template_trusted_with_policy(
                        &dummy.id,
                        src,
                        &dummy,
                        true,
                        block_policy.as_ref(),
                    )
                    .map_err(|msg| {
                        ThemeValidationError::from_diag(
                            format!("{rel_path}: {msg}"),
                            diag_from_template_message(rel_path, src, msg),
                            V2ZipError::BadRequest(msg),
                        )
                    })?;
                    warnings.push(format!(
                        "Block '{bslug}' will not sync to the runtime until {json_path} is created."
                    ));
                }
                (None, None) => unreachable!(),
            }
        }
        "pattern" => {
            let (_, doc) = ThemePatternFile::from_json(bytes)
                .map_err(|e| diag_err(rel_path, "invalid_pattern", e.to_string()))?;
            let block_policy = theme_block_policy_from_sim(&sim_files, expected_theme_id, extra_loader)?;
            let blocks =
                complete_blocks_from_map(&sim_files, expected_theme_id, block_policy.as_ref())?;
            let mut catalog = RegistryCatalog::new();
            for b in crate::storage::page::embedded_core_block_defs().values() {
                catalog.insert_loaded(
                    b.block_id.clone(),
                    OwnedDescriptor {
                        owner: ResourceOwner::Core,
                        status: ProviderStatus::Active,
                        declaration_state: DeclarationState::Declared,
                        descriptor: b.schema.clone(),
                    },
                );
            }
            for (schema, _) in blocks {
                catalog.insert_loaded(
                    schema.id.clone(),
                    OwnedDescriptor {
                        owner: ResourceOwner::Theme(expected_theme_id.to_owned()),
                        status: ProviderStatus::Active,
                        declaration_state: DeclarationState::Declared,
                        descriptor: opendash_core::block_schema::RegisteredBlockSchema { schema },
                    },
                );
            }
            doc.validate_for_save_with_html_policy(
                &catalog,
                &BuilderContextTarget::ThemePattern,
                None,
                true,
            )
            .map_err(|e| diag_err(rel_path, "invalid_pattern_ast", e.to_string()))?;
        }
        "template" | "template_part" | "page_layout" | "loader_template" => {
            validate_theme_sources_for_sim_with_extra(&sim_files, expected_theme_id, extra_loader)?;
        }
        "asset" => {
            if rel_path.ends_with(".css") {
                if let Err(msg) = crate::template_sec::validate_trusted_css_breakout_only(src) {
                    return Err(ThemeValidationError::from_diag(
                        msg,
                        diag_from_css_error(rel_path, src, msg),
                        V2ZipError::BadRequest(msg),
                    ));
                }
            } else if rel_path.ends_with(".json")
                || rel_path.ends_with(".webmanifest")
                || rel_path.ends_with(".map")
            {
                serde_json::from_slice::<serde_json::Value>(bytes).map_err(|err| {
                    ThemeValidationError::from_diag(
                        "Invalid JSON file.",
                        diag_from_json_error(rel_path, bytes, &err),
                        V2ZipError::BadRequest("Invalid JSON file."),
                    )
                })?;
            }
        }
        "icon" => {
            let name = rel_path
                .strip_prefix("icons/")
                .and_then(|s| s.strip_suffix(".svg"))
                .unwrap_or("");
            opendash_core::icons::sanitize_custom_svg_icon(name, src)
                .map_err(|msg| diag_err(rel_path, "invalid_icon", msg))?;
        }
        "l10n" => {
            if rel_path.ends_with(".pot") {
                PotDocument::parse(src)
                    .map_err(|e| diag_err(rel_path, "invalid_pot", e.message))?;
            } else if rel_path.ends_with(".po") {
                compile_po_to_mo(src).map_err(|e| diag_err(rel_path, "invalid_po", e.message))?;
            }
        }
        _ => {
            return Err(diag_err(
                rel_path,
                "unsupported_file",
                "Unsupported file type.",
            ));
        }
    }

    Ok(PutValidationOutcome {
        warnings,
        synced_block,
    })
}

pub(crate) fn validate_delete_candidate(
    sim_files: &BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    expected_theme_id: &str,
) -> Result<(), ThemeValidationError> {
    validate_delete_candidate_with_extra_loader(
        sim_files,
        rel_path,
        expected_theme_id,
        &BTreeMap::new(),
    )
}

pub(crate) fn validate_delete_candidate_with_extra_loader(
    sim_files: &BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    expected_theme_id: &str,
    extra_loader: &BTreeMap<String, String>,
) -> Result<(), ThemeValidationError> {
    if let Some(manifest_bytes) = sim_files.get("theme.json")
        && let Ok(raw_manifest) = serde_json::from_slice::<ThemeManifest>(manifest_bytes)
    {
        if rel_path == "functions.js" && raw_manifest.functions.is_some() {
            return Err(diag_err(
                rel_path,
                "functions_referenced",
                "Cannot delete functions.js while theme.json declares 'functions'; edit theme.json first.",
            ));
        }
        let referenced = raw_manifest.templates.iter().any(|t| t.file == rel_path)
            || raw_manifest.parts.values().any(|f| f == rel_path)
            || raw_manifest.page_layouts.iter().any(|l| l.file == rel_path)
            || raw_manifest.patterns.iter().any(|p| p.file == rel_path)
            || raw_manifest.styles.iter().any(|s| s.src == rel_path)
            || raw_manifest.scripts.iter().any(|s| s.src == rel_path)
            || raw_manifest.screenshot.as_deref() == Some(rel_path);
        if referenced {
            return Err(diag_err(
                rel_path,
                "file_referenced_in_manifest",
                "Cannot delete a file referenced in theme.json; remove the declaration first.",
            ));
        }
    }
    let class = classify_file(rel_path);
    if matches!(class.kind, "template_part" | "loader_template") {
        let mut after = sim_files.clone();
        after.remove(rel_path);
        validate_theme_sources_for_sim_with_extra(&after, expected_theme_id, extra_loader)?;
    }
    Ok(())
}
