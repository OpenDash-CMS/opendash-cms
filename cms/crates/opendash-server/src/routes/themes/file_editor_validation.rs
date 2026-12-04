//! Pre-save validation, allowlist checks, and 422 diagnostic builders for the Theme Code Editor.

use std::collections::{BTreeMap, BTreeSet};

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use opendash_core::{
    block_schema::{BlockCategory, BlockSchema},
    builder::BuilderContextTarget,
    id::{valid_kebab_segment_with_limit, valid_package_id},
    l10n::{PotDocument, compile_po_to_mo},
    package_storage::readable_theme_asset_url,
    registry::{DeclarationState, OwnedDescriptor, ProviderStatus, RegistryCatalog, ResourceOwner},
    theme::{TemplateDiagnostic, ThemeManifest, ThemePatternFile, resolve_effective_manifest},
};

use crate::{
    error::{ApiError, ApiResult},
    package::{V2_MAX_THEME_ASSET_TEXT_BYTES, V2_MAX_THEME_DECODED_BYTES, V2_MAX_THEME_FILES, V2ZipError},
    theme::{
        ThemeValidationError, diag_from_css_error, diag_from_js_error, diag_from_json_error,
        diag_from_template_message, theme_entry_cap_and_allowlist,
        validate_theme_source_maps_detailed_with_loader,
    },
};

#[derive(Debug, Clone)]
pub(super) struct FileClassification {
    pub kind: &'static str,
    pub editable: bool,
    pub binary: bool,
}

pub(super) struct PutValidationOutcome {
    pub warnings: Vec<String>,
    pub synced_block: bool,
}

pub(super) fn reject_encoded_traversal(uri_path: &str) -> ApiResult<()> {
    let lower = uri_path.to_ascii_lowercase();
    if lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%00")
        || lower.contains("%2e%2e")
        || lower.contains('\\')
    {
        return Err(ApiError::bad_request("Đường dẫn file theme không hợp lệ."));
    }
    Ok(())
}

pub(super) fn sanitize_rel_path(uri_path: &str, raw_path: &str) -> ApiResult<String> {
    reject_encoded_traversal(uri_path)?;
    let trimmed = raw_path.trim_start_matches('/');
    opendash_core::backup::validate_safe_relative_key(trimmed).map_err(ApiError::bad_request)?;
    theme_entry_cap_and_allowlist(trimmed).map_err(ApiError::bad_request)?;
    Ok(trimmed.to_owned())
}

pub(super) fn classify_file(rel: &str) -> FileClassification {
    if rel == "theme.json" {
        return FileClassification { kind: "manifest", editable: true, binary: false };
    }
    if rel == "functions.js" {
        return FileClassification { kind: "functions", editable: true, binary: false };
    }
    if !rel.contains('/') && rel.ends_with(".html") {
        let editable = !matches!(rel, "header.html" | "footer.html");
        return FileClassification { kind: "template", editable, binary: false };
    }
    if !rel.contains('/') && rel.ends_with(".md") {
        return FileClassification { kind: "docs", editable: false, binary: false };
    }
    if rel.starts_with("template-part/") && rel.ends_with(".html") {
        return FileClassification { kind: "template_part", editable: true, binary: false };
    }
    if rel.starts_with("page-layouts/") && rel.ends_with(".html") {
        return FileClassification { kind: "page_layout", editable: true, binary: false };
    }
    if crate::theme::is_loader_template_path(rel) {
        return FileClassification { kind: "loader_template", editable: true, binary: false };
    }
    if rel.starts_with("patterns/") && rel.ends_with(".json") {
        return FileClassification { kind: "pattern", editable: true, binary: false };
    }
    if rel.starts_with("blocks/") && (rel.ends_with("/block.json") || rel.ends_with("/render.html")) {
        return FileClassification { kind: "block", editable: true, binary: false };
    }
    if rel.starts_with("icons/") && rel.ends_with(".svg") {
        return FileClassification { kind: "icon", editable: true, binary: false };
    }
    if rel.starts_with("languages/") {
        let binary = rel.ends_with(".mo");
        let editable = rel.ends_with(".po") || rel.ends_with(".pot");
        return FileClassification { kind: "l10n", editable, binary };
    }
    if rel.starts_with("assets/") {
        let ext = rel.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let text_editable = matches!(
            ext.as_str(),
            "css" | "js" | "mjs" | "json" | "svg" | "txt" | "webmanifest" | "map"
        );
        return FileClassification { kind: "asset", editable: text_editable, binary: !text_editable };
    }
    FileClassification { kind: "other", editable: false, binary: true }
}

pub(super) fn preview_url_for(slug: Option<&str>, rel: &str, binary: bool) -> Option<String> {
    if !binary || !rel.starts_with("assets/") {
        return None;
    }
    slug.and_then(|s| readable_theme_asset_url(s, rel))
}

pub(super) fn validation_error_response(err: ThemeValidationError) -> Response {
    let mut diagnostics = err.diagnostics;
    if diagnostics.is_empty() {
        diagnostics.push(TemplateDiagnostic::new(
            "theme",
            "theme_validation_error",
            err.summary.clone(),
        ));
    }
    let mut resp = (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(serde_json::json!({
            "code": "theme_validation_error",
            "error": err.summary,
            "diagnostics": diagnostics,
        })),
    )
        .into_response();
    resp.extensions_mut()
        .insert(crate::i18n::PrelocalizedErrorResponse);
    resp
}

fn diag_err(file: &str, code: &str, msg: impl Into<String>) -> ThemeValidationError {
    let m = msg.into();
    ThemeValidationError::from_diag(
        m.clone(),
        TemplateDiagnostic::new(file, code, m.clone()),
        V2ZipError::SourceDiagnostic(m),
    )
}

fn complete_blocks_from_map(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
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
    crate::theme::collect_package_blocks_detailed(&subset, owner_id)
}

fn validate_theme_sources_for_sim(
    sim_files: &BTreeMap<String, Vec<u8>>,
    expected_theme_id: &str,
) -> Result<(), ThemeValidationError> {
    let manifest_bytes = sim_files
        .get("theme.json")
        .ok_or_else(|| diag_err("theme.json", "missing_manifest", "Thiếu tệp theme.json."))?;
    let manifest_json = std::str::from_utf8(manifest_bytes)
        .map_err(|_| diag_err("theme.json", "invalid_utf8", "theme.json phải là UTF-8."))?;
    let raw_manifest: ThemeManifest = serde_json::from_slice(manifest_bytes).map_err(|err| {
        ThemeValidationError::from_diag(
            "theme.json không đúng schema theme v1.",
            diag_from_json_error("theme.json", manifest_bytes, &err),
            V2ZipError::BadRequest("theme.json không đúng schema theme v1."),
        )
    })?;
    raw_manifest
        .validate_structural()
        .map_err(|msg| diag_err("theme.json", "invalid_manifest", msg))?;
    if raw_manifest.theme_id != expected_theme_id {
        return Err(diag_err(
            "theme.json",
            "theme_id_immutable",
            "Không được thay đổi theme_id khi chỉnh sửa trực tiếp.",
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
    let blocks = complete_blocks_from_map(sim_files, &manifest.theme_id)?;
    let declarations = crate::theme::parse_theme_declarations(manifest_json)
        .map_err(|msg| diag_err("theme.json", "invalid_declarations", msg))?;
    let url_policy =
        crate::storage::settings::theme_url_policy_with_assets(manifest_json, &manifest.assets)
            .map_err(|msg| diag_err("theme.json", "invalid_url_policy", msg))?;

    let read_str = |rel: &str| -> Result<String, ThemeValidationError> {
        let bytes = sim_files
            .get(rel)
            .ok_or_else(|| diag_err(rel, "missing_file", format!("Thiếu tệp '{rel}'.")))?;
        String::from_utf8(bytes.clone())
            .map_err(|_| diag_err(rel, "invalid_utf8", format!("Tệp '{rel}' phải là UTF-8.")))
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
    let mut loader_templates = BTreeMap::new();
    for path in sim_files.keys() {
        if crate::theme::is_loader_template_path(path) {
            loader_templates.insert(path.clone(), read_str(path)?);
        }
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

pub(super) fn validate_put_candidate(
    mut sim_files: BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    bytes: &[u8],
    expected_theme_id: &str,
) -> Result<PutValidationOutcome, ThemeValidationError> {
    let class = classify_file(rel_path);
    if !class.editable {
        return Err(diag_err(rel_path, "readonly_file", "Tệp này chỉ đọc trong Code Editor."));
    }
    let cap = theme_entry_cap_and_allowlist(rel_path)
        .map_err(|msg| diag_err(rel_path, "disallowed_path", msg))?
        .min(V2_MAX_THEME_ASSET_TEXT_BYTES);
    if bytes.len() > cap {
        return Err(diag_err(
            rel_path,
            "file_too_large",
            format!("Kích thước tệp vượt giới hạn {cap} bytes."),
        ));
    }
    let src = std::str::from_utf8(bytes)
        .map_err(|_| diag_err(rel_path, "invalid_utf8", "Nội dung tệp phải là UTF-8 hợp lệ."))?;
    sim_files.insert(rel_path.to_owned(), bytes.to_vec());
    if sim_files.len() > V2_MAX_THEME_FILES {
        return Err(diag_err(rel_path, "too_many_files", "Theme vượt quá giới hạn 1024 tệp."));
    }
    let total: usize = sim_files.values().map(Vec::len).sum();
    if total > V2_MAX_THEME_DECODED_BYTES {
        return Err(diag_err(rel_path, "theme_too_large", "Tổng dung lượng theme vượt giới hạn 64 MiB."));
    }

    let mut warnings = Vec::new();
    let mut synced_block = true;

    match class.kind {
        "manifest" => {
            let raw_manifest: ThemeManifest = serde_json::from_slice(bytes).map_err(|err| {
                ThemeValidationError::from_diag(
                    "theme.json không đúng schema theme v1.",
                    diag_from_json_error("theme.json", bytes, &err),
                    V2ZipError::BadRequest("theme.json không đúng schema theme v1."),
                )
            })?;
            raw_manifest
                .validate_structural()
                .map_err(|msg| diag_err("theme.json", "invalid_manifest", msg))?;
            if raw_manifest.theme_id != expected_theme_id {
                return Err(diag_err(
                    "theme.json",
                    "theme_id_immutable",
                    "Không được thay đổi theme_id trong theme.json.",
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
                    "Đã khai báo 'functions' trong theme.json nhưng chưa có file functions.js.",
                ));
            }
            validate_theme_sources_for_sim(&sim_files, expected_theme_id)?;
        }
        "functions" => {
            if let Err(err) = crate::plugin::js_runtime::validate_js_module_syntax(src) {
                return Err(ThemeValidationError::from_diag(
                    "functions.js có lỗi cú pháp JavaScript.",
                    diag_from_js_error("functions.js", src, &err),
                    V2ZipError::BadRequest("functions.js có lỗi cú pháp JavaScript."),
                ));
            }
            let declared = sim_files
                .get("theme.json")
                .and_then(|b| serde_json::from_slice::<ThemeManifest>(b).ok())
                .is_some_and(|m| m.functions.is_some());
            if !declared {
                warnings.push("Theme chưa khai báo 'functions' trong theme.json; thêm 'functions' để kích hoạt runtime.".to_owned());
            }
        }
        "block" => {
            let Some((bslug, _leaf)) = rel_path.strip_prefix("blocks/").and_then(|r| r.split_once('/'))
            else {
                return Err(diag_err(rel_path, "invalid_block_path", "Đường dẫn block không hợp lệ."));
            };
            if !valid_kebab_segment_with_limit(bslug, 32) || !valid_package_id(expected_theme_id) {
                return Err(diag_err(rel_path, "invalid_block_slug", "Slug block hoặc theme_id không hợp lệ."));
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
                    schema.validate(expected_theme_id).map_err(|m| diag_err(&json_path, "invalid_block_schema", m))?;
                    if schema.id != format!("{expected_theme_id}/{bslug}") {
                        return Err(diag_err(&json_path, "block_id_mismatch", "ID block không khớp thư mục blocks/<slug>."));
                    }
                    let html = std::str::from_utf8(hb).map_err(|_| diag_err(&html_path, "invalid_utf8", "render.html phải là UTF-8."))?;
                    crate::template_sec::validate_block_template_csec(&schema.id, html, &schema).map_err(|msg| {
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
                    schema.validate(expected_theme_id).map_err(|m| diag_err(&json_path, "invalid_block_schema", m))?;
                    if schema.id != format!("{expected_theme_id}/{bslug}") {
                        return Err(diag_err(&json_path, "block_id_mismatch", "ID block không khớp thư mục blocks/<slug>."));
                    }
                    warnings.push(format!("Block '{bslug}' chưa đồng bộ runtime cho đến khi tạo {html_path}."));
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
                    crate::template_sec::validate_block_template_csec_with_children(&dummy.id, src, &dummy, true).map_err(|msg| {
                        ThemeValidationError::from_diag(
                            format!("{rel_path}: {msg}"),
                            diag_from_template_message(rel_path, src, msg),
                            V2ZipError::BadRequest(msg),
                        )
                    })?;
                    warnings.push(format!("Block '{bslug}' chưa đồng bộ runtime cho đến khi tạo {json_path}."));
                }
                (None, None) => unreachable!(),
            }
        }
        "pattern" => {
            let (_, doc) = ThemePatternFile::from_json(bytes).map_err(|e| {
                diag_err(rel_path, "invalid_pattern", e.to_string())
            })?;
            let blocks = complete_blocks_from_map(&sim_files, expected_theme_id)?;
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
            doc.validate_for_save(&catalog, &BuilderContextTarget::ThemePattern, None)
                .map_err(|e| diag_err(rel_path, "invalid_pattern_ast", e.to_string()))?;
        }
        "template" | "template_part" | "page_layout" | "loader_template" => {
            validate_theme_sources_for_sim(&sim_files, expected_theme_id)?;
        }
        "asset" => {
            if rel_path.ends_with(".css") {
                if let Err(msg) = crate::template_sec::validate_safe_css_for_path(src, Some(rel_path)) {
                    return Err(ThemeValidationError::from_diag(
                        msg,
                        diag_from_css_error(rel_path, src, msg),
                        V2ZipError::BadRequest(msg),
                    ));
                }
            } else if rel_path.ends_with(".json") || rel_path.ends_with(".webmanifest") || rel_path.ends_with(".map") {
                serde_json::from_slice::<serde_json::Value>(bytes).map_err(|err| {
                    ThemeValidationError::from_diag(
                        "Tệp JSON không hợp lệ.",
                        diag_from_json_error(rel_path, bytes, &err),
                        V2ZipError::BadRequest("Tệp JSON không hợp lệ."),
                    )
                })?;
            }
        }
        "icon" => {
            let name = rel_path.strip_prefix("icons/").and_then(|s| s.strip_suffix(".svg")).unwrap_or("");
            opendash_core::icons::sanitize_custom_svg_icon(name, src)
                .map_err(|msg| diag_err(rel_path, "invalid_icon", msg))?;
        }
        "l10n" => {
            if rel_path.ends_with(".pot") {
                PotDocument::parse(src).map_err(|e| diag_err(rel_path, "invalid_pot", e.message))?;
            } else if rel_path.ends_with(".po") {
                compile_po_to_mo(src).map_err(|e| diag_err(rel_path, "invalid_po", e.message))?;
            }
        }
        _ => return Err(diag_err(rel_path, "unsupported_file", "Loại tệp không được hỗ trợ.")),
    }

    Ok(PutValidationOutcome { warnings, synced_block })
}

pub(super) fn validate_delete_candidate(
    sim_files: &BTreeMap<String, Vec<u8>>,
    rel_path: &str,
    expected_theme_id: &str,
) -> Result<(), ThemeValidationError> {
    if let Some(manifest_bytes) = sim_files.get("theme.json")
        && let Ok(raw_manifest) = serde_json::from_slice::<ThemeManifest>(manifest_bytes)
    {
        if rel_path == "functions.js" && raw_manifest.functions.is_some() {
            return Err(diag_err(
                rel_path,
                "functions_referenced",
                "Không thể xóa functions.js khi theme.json vẫn khai báo 'functions'; hãy sửa theme.json trước.",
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
                "Không thể xóa tệp đang được tham chiếu trong theme.json; hãy gỡ khai báo trước.",
            ));
        }
    }
    let class = classify_file(rel_path);
    if matches!(class.kind, "template_part" | "loader_template") {
        let mut after = sim_files.clone();
        after.remove(rel_path);
        validate_theme_sources_for_sim(&after, expected_theme_id)?;
    }
    Ok(())
}
