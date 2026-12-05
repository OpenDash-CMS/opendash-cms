use super::*;

pub(crate) fn theme_entry_cap_and_allowlist(rel_path: &str) -> Result<usize, &'static str> {
    if rel_path == "theme.json" {
        return Ok(V2_MAX_TEXT_BYTES);
    }
    if rel_path == "functions.js" {
        return Ok(crate::plugin::package::MAX_WASM_BYTES);
    }

    let (parent, name) = match rel_path.rsplit_once('/') {
        Some((parent, name)) => (parent, name),
        None => ("", rel_path),
    };
    if let Some(rest) = rel_path.strip_prefix("blocks/") {
        if let Some((slug, leaf)) = rest.split_once('/')
            && valid_kebab_segment_with_limit(slug, 32)
            && matches!(leaf, "block.json" | "render.html")
        {
            return Ok(V2_MAX_TEXT_BYTES);
        }
        return Err("Đường dẫn blocks/<slug>/ của theme v1 không hợp lệ.");
    }
    if rel_path.starts_with("assets/") {
        if !valid_theme_asset_path(rel_path) {
            return Err("Đường dẫn assets theme v1 không đúng schema D01.");
        }
        let ext = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();
        return match ext.as_str() {
            "css" | "js" | "mjs" | "json" | "map" => {
                Ok(crate::package::V2_MAX_THEME_ASSET_TEXT_BYTES)
            }
            "txt" => Ok(V2_MAX_TEXT_BYTES),
            "svg" | "webmanifest" => Ok(MAX_ACTIVE_ASSET_BYTES),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "ico" | "woff2" | "woff" | "ttf"
            | "otf" => Ok(V2_MAX_RASTER_BYTES),
            "mp4" | "webm" => Ok(V2_MAX_RASTER_BYTES * 2),
            _ => Err("Định dạng assets theme v1 không được cho phép."),
        };
    }
    if !parent.is_empty()
        && parent.split('/').any(|segment| {
            segment.is_empty()
                || segment.starts_with('.')
                || !segment.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')
                })
        })
    {
        return Err("Tên thư mục theme v1 không hợp lệ.");
    }
    let is_html = name.ends_with(".html");
    let is_json = name.ends_with(".json");
    let is_l10n = name.ends_with(".pot") || name.ends_with(".po") || name.ends_with(".mo");
    let safe_file_name = name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.'));
    if !safe_file_name || name.starts_with('.') || name.contains("..") {
        return Err("Tên file theme v1 không hợp lệ.");
    }
    if parent == "icons" && name.ends_with(".svg") {
        let stem = name.strip_suffix(".svg").unwrap_or("");
        if opendash_core::icons::valid_custom_icon_name(stem) {
            return Ok(opendash_core::icons::MAX_CUSTOM_ICON_SVG_BYTES);
        }
        return Err("Invalid SVG icon filename.");
    }
    let top_dir = parent.split('/').next().unwrap_or("");
    match parent {
        "" | "template-part" | "page-layouts" if is_html => Ok(V2_MAX_TEXT_BYTES),
        "commerce" | "templates/commerce" if is_html => Ok(V2_MAX_TEXT_BYTES),
        _ if parse_theme_plugin_template_path(rel_path).is_some() => Ok(V2_MAX_TEXT_BYTES),
        _ if matches!(top_dir, "partials" | "layouts" | "macros" | "template-part") && is_html => {
            Ok(V2_MAX_TEXT_BYTES)
        }
        "patterns" if is_json => Ok(V2_MAX_TEXT_BYTES),
        "languages" if is_l10n => Ok(1024 * 1024),
        _ => Err("Theme v1 package contains a file outside the root or allowed directories."),
    }
}

pub(crate) fn build_theme_block_url_policy(
    manifest_json: &str,
    assets: &[String],
    theme_id: &str,
    declarations: &ThemeDeclarations,
) -> Result<crate::template_sec::ThemeUrlPolicy, &'static str> {
    let base = crate::storage::settings::theme_url_policy_with_assets(manifest_json, assets)?;
    let (ex_site, ex_theme) = declared_extra_site_and_theme_options_fields(declarations, theme_id);
    let mut cpt_keys: BTreeSet<String> =
        ["post".to_owned(), "page".to_owned()].into_iter().collect();
    for ct in &declarations.content_types {
        cpt_keys.insert(ct.key.clone());
    }
    let vis = opendash_core::field_schema::HydrationVisibility::ContentPublic {
        max_view_role: opendash_core::content::FieldRole::Editor,
    };
    let mut merged: BTreeMap<String, Option<opendash_core::field_schema::FieldSpec>> =
        BTreeMap::new();
    for cpt in cpt_keys {
        for spec in declared_fields_for_cpt(declarations, &cpt) {
            if crate::content_render::is_entry_content_field(&spec.key, spec.field_type)
                || spec.field_type == opendash_core::field_schema::FieldType::Richtext
            {
                continue;
            }
            let node =
                crate::template_sec::field_template_node_from_spec_with_visibility(&spec, vis);
            match merged.get_mut(&spec.key) {
                None => {
                    merged.insert(spec.key.clone(), node.map(|_| spec));
                }
                Some(slot) => {
                    let prev_node = slot.as_ref().and_then(|s| {
                        crate::template_sec::field_template_node_from_spec_with_visibility(s, vis)
                    });
                    if prev_node != node {
                        *slot = None;
                    }
                }
            }
        }
    }
    let cpt_specs: Vec<_> = merged.into_values().flatten().collect();
    Ok(base
        .with_custom_options_pages(&declared_custom_options_pages_fields(declarations))
        .with_extra_site_and_theme_options(&ex_site, &ex_theme)
        .with_cpt_entry_fields(&cpt_specs))
}

/// Decode strict, paired declarative blocks from a validated package file map.
/// This is shared by theme and plugin ingestion, and by theme activation after
/// checking the immutable revision's on-disk file digests.
pub(crate) fn collect_package_blocks(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
) -> Result<Vec<(BlockSchema, String)>, &'static str> {
    let mut slugs = BTreeSet::new();
    for path in files.keys().filter(|path| path.starts_with("blocks/")) {
        let Some(rest) = path.strip_prefix("blocks/") else {
            unreachable!()
        };
        let Some((slug, leaf)) = rest.split_once('/') else {
            return Err("Đường dẫn block trong gói không hợp lệ.");
        };
        if !valid_kebab_segment_with_limit(slug, 32)
            || !matches!(leaf, "block.json" | "render.html")
        {
            return Err("Gói chứa đường dẫn block ngoài hợp đồng.");
        }
        slugs.insert(slug.to_owned());
    }
    if slugs.len() > 32 {
        return Err("Mỗi gói chỉ được khai báo tối đa 32 blocks.");
    }
    if !slugs.is_empty() && !valid_kebab_segment_with_limit(owner_id, 32) {
        return Err("Package ID khai báo block phải là kebab-case tối đa 32 ký tự.");
    }

    let mut blocks = Vec::with_capacity(slugs.len());
    for slug in slugs {
        let schema_path = format!("blocks/{slug}/block.json");
        let template_path = format!("blocks/{slug}/render.html");
        let raw_schema =
            std::str::from_utf8(files.get(&schema_path).ok_or("Block thiếu block.json.")?)
                .map_err(|_| "block.json phải là UTF-8 hợp lệ.")?;
        let template = std::str::from_utf8(
            files
                .get(&template_path)
                .ok_or("Block thiếu render.html.")?,
        )
        .map_err(|_| "render.html phải là UTF-8 hợp lệ.")?;
        let schema: BlockSchema =
            serde_json::from_str(raw_schema).map_err(|_| "block.json không đúng schema v1.")?;
        schema.validate(owner_id)?;
        if schema.id != format!("{owner_id}/{slug}") {
            return Err("ID block không khớp thư mục blocks/<slug>.");
        }
        crate::template_sec::validate_block_template_csec_with_policy(
            &schema.id,
            template,
            &schema,
            schema.supports_children,
            theme_policy,
        )?;
        blocks.push((schema, template.to_owned()));
    }
    Ok(blocks)
}

pub(crate) fn collect_package_blocks_detailed(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
) -> Result<Vec<(BlockSchema, String)>, ThemeValidationError> {
    let mut slugs = BTreeSet::new();
    for path in files.keys().filter(|path| path.starts_with("blocks/")) {
        let Some(rest) = path.strip_prefix("blocks/") else {
            unreachable!()
        };
        let Some((slug, leaf)) = rest.split_once('/') else {
            return Err(bad_request_err(
                path,
                "invalid_block_path",
                "Đường dẫn block trong gói không hợp lệ.",
            ));
        };
        if !valid_kebab_segment_with_limit(slug, 32)
            || !matches!(leaf, "block.json" | "render.html")
        {
            return Err(bad_request_err(
                path,
                "disallowed_block_path",
                "Gói chứa đường dẫn block ngoài hợp đồng.",
            ));
        }
        slugs.insert(slug.to_owned());
    }
    if slugs.len() > 32 {
        return Err(bad_request_err(
            "blocks",
            "too_many_blocks",
            "Mỗi gói chỉ được khai báo tối đa 32 blocks.",
        ));
    }
    if !slugs.is_empty() && !valid_kebab_segment_with_limit(owner_id, 32) {
        return Err(bad_request_err(
            "theme.json",
            "invalid_block_owner",
            "Package ID khai báo block phải là kebab-case tối đa 32 ký tự.",
        ));
    }

    let mut blocks = Vec::with_capacity(slugs.len());
    for slug in slugs {
        let schema_path = format!("blocks/{slug}/block.json");
        let template_path = format!("blocks/{slug}/render.html");
        let schema_bytes = files.get(&schema_path).ok_or_else(|| {
            bad_request_err(
                &schema_path,
                "missing_block_json",
                "Block thiếu block.json.",
            )
        })?;
        let raw_schema = std::str::from_utf8(schema_bytes).map_err(|_| {
            bad_request_err(
                &schema_path,
                "invalid_utf8",
                "block.json phải là UTF-8 hợp lệ.",
            )
        })?;
        let template_bytes = files.get(&template_path).ok_or_else(|| {
            bad_request_err(
                &template_path,
                "missing_block_template",
                "Block thiếu render.html.",
            )
        })?;
        let template = std::str::from_utf8(template_bytes).map_err(|_| {
            bad_request_err(
                &template_path,
                "invalid_utf8",
                "render.html phải là UTF-8 hợp lệ.",
            )
        })?;
        let schema: BlockSchema = serde_json::from_str(raw_schema).map_err(|err| {
            ThemeValidationError::from_diag(
                "block.json không đúng schema v1.",
                diag_from_json_error(&schema_path, schema_bytes, &err),
                V2ZipError::BadRequest("block.json không đúng schema v1."),
            )
        })?;
        schema
            .validate(owner_id)
            .map_err(|msg| bad_request_err(&schema_path, "invalid_block_schema", msg))?;
        if schema.id != format!("{owner_id}/{slug}") {
            return Err(bad_request_err(
                &schema_path,
                "block_id_mismatch",
                "ID block không khớp thư mục blocks/<slug>.",
            ));
        }
        if let Err(msg) = crate::template_sec::validate_block_template_csec_with_policy(
            &schema.id,
            template,
            &schema,
            schema.supports_children,
            theme_policy,
        ) {
            return Err(ThemeValidationError::from_diag(
                format!("{template_path}: {msg}"),
                diag_from_template_message(&template_path, template, msg),
                V2ZipError::BadRequest(msg),
            ));
        }
        blocks.push((schema, template.to_owned()));
    }
    Ok(blocks)
}

/// Read a theme V1 ZIP through the shared bounded, symlink-safe package reader,
/// ignoring developer artifacts and then validating manifest paths, AST, and C-SEC.
pub fn parse_theme_zip(bytes: &[u8]) -> Result<ThemePackage, V2ZipError> {
    parse_theme_zip_detailed(bytes).map_err(ThemeValidationError::into_v2_zip_error)
}

pub fn parse_theme_zip_detailed(bytes: &[u8]) -> Result<ThemePackage, ThemeValidationError> {
    let files = read_v2_zip_entries_with_options(
        bytes,
        theme_entry_cap_and_allowlist,
        V2_MAX_ZIP_BYTES,
        V2_MAX_THEME_FILES,
        V2_MAX_THEME_DECODED_BYTES,
        is_ignored_theme_entry,
    )
    .map_err(|e| ThemeValidationError::from_summary(zip_err_msg(e.clone()), e))?;
    validate_theme_files_detailed(files)
}

pub(super) fn zip_err_msg(err: V2ZipError) -> String {
    match err {
        V2ZipError::PayloadTooLarge(msg) | V2ZipError::BadRequest(msg) => msg.to_owned(),
        V2ZipError::SourceDiagnostic(msg) => msg,
    }
}

pub(super) fn walk_theme_dir(
    dir: &Path,
    rel_prefix: &str,
    depth: usize,
    files: &mut BTreeMap<String, Vec<u8>>,
    seen_lower: &mut BTreeSet<String>,
    decoded_total: &mut usize,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("Không thể đọc thư mục '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc mục thư mục theme: {e}"))?;
        let file_name = entry.file_name();
        let name = file_name
            .to_str()
            .ok_or_else(|| "Theme file or directory name is not valid UTF-8.".to_owned())?;
        let rel_path = if rel_prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{rel_prefix}/{name}")
        };
        let entry_path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&entry_path)
            .map_err(|_| format!("Không cho phép symlink bên trong theme: {rel_path}"))?;
        let meta = std::fs::symlink_metadata(&entry_path)
            .map_err(|e| format!("Không thể kiểm tra metadata '{rel_path}': {e}"))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            return Err(format!(
                "Không cho phép symlink bên trong theme: {rel_path}"
            ));
        }
        // Check symlink safety BEFORE skipping ignored developer files/directories.
        if is_ignored_theme_entry(&rel_path, ft.is_dir()) {
            continue;
        }
        if name.starts_with('.') {
            return Err(format!("Không cho phép entry ẩn trong theme: {name}"));
        }
        if ft.is_dir() {
            if depth >= MAX_THEME_DIR_DEPTH {
                return Err(format!(
                    "Thư mục theme vượt quá giới hạn độ sâu tối đa ({MAX_THEME_DIR_DEPTH}): {rel_path}"
                ));
            }
            if !seen_lower.insert(rel_path.to_ascii_lowercase()) {
                return Err(format!(
                    "Đường dẫn theme bị trùng lặp không phân biệt hoa thường: {rel_path}"
                ));
            }
            walk_theme_dir(
                &entry_path,
                &rel_path,
                depth + 1,
                files,
                seen_lower,
                decoded_total,
            )?;
        } else if ft.is_file() {
            if files.len() >= V2_MAX_THEME_FILES {
                return Err("Theme v1 vượt quá giới hạn số lượng file.".to_owned());
            }
            if !seen_lower.insert(rel_path.to_ascii_lowercase()) {
                return Err(format!(
                    "Đường dẫn theme bị trùng lặp không phân biệt hoa thường: {rel_path}"
                ));
            }
            validate_theme_relative_path(&rel_path).map_err(str::to_owned)?;
            let cap = theme_entry_cap_and_allowlist(&rel_path).map_err(str::to_owned)?;
            if meta.len() > cap as u64 {
                return Err(format!(
                    "File '{rel_path}' vượt quá giới hạn kích thước ({cap} bytes)."
                ));
            }
            let file = std::fs::File::open(&entry_path)
                .map_err(|e| format!("Không thể mở file '{rel_path}': {e}"))?;
            let mut data = Vec::with_capacity((meta.len() as usize).min(cap));
            file.take((cap + 1) as u64)
                .read_to_end(&mut data)
                .map_err(|e| format!("Không thể đọc file '{rel_path}': {e}"))?;
            if data.len() > cap {
                return Err(format!(
                    "File '{rel_path}' vượt quá giới hạn kích thước ({cap} bytes)."
                ));
            }
            *decoded_total = decoded_total.saturating_add(data.len());
            if *decoded_total > V2_MAX_THEME_DECODED_BYTES {
                return Err("Theme v1 exceeds the total decoded size limit of 64 MiB.".to_owned());
            }
            files.insert(rel_path, data);
        } else {
            return Err(format!(
                "Không cho phép entry không phải file thường trong theme: {rel_path}"
            ));
        }
    }
    Ok(())
}

pub(super) fn build_theme_check_summary(pkg: &ThemePackage) -> Result<ThemeCheckSummary, String> {
    let mut templates: Vec<String> = pkg
        .manifest
        .templates
        .iter()
        .map(|t| t.canonical_key().unwrap_or_else(|_| t.file.clone()))
        .collect();
    templates.sort();

    let parts: Vec<String> = pkg.manifest.parts.keys().cloned().collect();

    let mut page_layouts: Vec<String> = pkg
        .manifest
        .page_layouts
        .iter()
        .map(|l| l.key.clone())
        .collect();
    page_layouts.sort();

    let mut patterns: Vec<String> = pkg
        .manifest
        .patterns
        .iter()
        .map(|p| p.key.clone())
        .collect();
    patterns.sort();

    let declarations = parse_theme_declarations(&pkg.manifest_json)?;
    let block_policy = build_theme_block_url_policy(
        &pkg.manifest_json,
        &pkg.manifest.assets,
        &pkg.manifest.theme_id,
        &declarations,
    )?;
    let mut blocks: Vec<String> =
        collect_package_blocks(&pkg.files, &pkg.manifest.theme_id, Some(&block_policy))
            .map_err(str::to_owned)?
            .into_iter()
            .map(|(schema, _)| schema.id)
            .collect();
    blocks.sort();

    let mut assets = pkg.manifest.assets.clone();
    assets.sort();

    let options_count = crate::storage::settings::parse_theme_options_schema(&pkg.manifest_json)
        .map_err(str::to_owned)?
        .into_iter()
        .filter(|spec| !spec.is_ui_only())
        .count();

    Ok(ThemeCheckSummary {
        ok: true,
        theme_id: pkg.manifest.theme_id.clone(),
        version: pkg.manifest.version.clone(),
        templates,
        parts,
        page_layouts,
        patterns,
        blocks,
        assets,
        options_count,
        has_functions: pkg.manifest.functions.is_some(),
        warnings: pkg.warnings.clone(),
    })
}

pub fn check_theme_path_detailed(path: &Path) -> Result<ThemeCheckSummary, ThemeValidationError> {
    let meta = std::fs::metadata(path).map_err(|e| {
        let msg = format!("Could not access theme path '{}': {e}", path.display());
        ThemeValidationError::from_summary(msg.clone(), V2ZipError::SourceDiagnostic(msg))
    })?;
    let pkg = if meta.is_file() {
        if meta.len() > V2_MAX_ZIP_BYTES as u64 {
            return Err(ThemeValidationError::from_summary(
                format!("File ZIP theme vượt quá giới hạn {V2_MAX_ZIP_BYTES} bytes."),
                V2ZipError::PayloadTooLarge("Gói theme ZIP vượt quá giới hạn 8 MiB."),
            ));
        }
        let file = std::fs::File::open(path).map_err(|e| {
            let msg = format!("Không thể mở file ZIP '{}': {e}", path.display());
            ThemeValidationError::from_summary(msg.clone(), V2ZipError::SourceDiagnostic(msg))
        })?;
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take((V2_MAX_ZIP_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|e| {
                let msg = format!("Không thể đọc file ZIP '{}': {e}", path.display());
                ThemeValidationError::from_summary(msg.clone(), V2ZipError::SourceDiagnostic(msg))
            })?;
        if bytes.len() > V2_MAX_ZIP_BYTES {
            return Err(ThemeValidationError::from_summary(
                format!("File ZIP theme vượt quá giới hạn {V2_MAX_ZIP_BYTES} bytes."),
                V2ZipError::PayloadTooLarge("Gói theme ZIP vượt quá giới hạn 8 MiB."),
            ));
        }
        parse_theme_zip_detailed(&bytes)?
    } else if meta.is_dir() {
        let files = load_theme_files_from_dir(path).map_err(|msg| {
            ThemeValidationError::from_diag(
                msg.clone(),
                opendash_core::theme::TemplateDiagnostic::new(
                    path.file_name().and_then(|s| s.to_str()).unwrap_or("theme"),
                    "dir_scan_error",
                    msg.clone(),
                ),
                V2ZipError::SourceDiagnostic(msg),
            )
        })?;
        validate_theme_files_detailed(files)?
    } else {
        let msg = format!(
            "Đường dẫn '{}' không phải file hoặc thư mục hợp lệ.",
            path.display()
        );
        return Err(ThemeValidationError::from_summary(
            msg.clone(),
            V2ZipError::SourceDiagnostic(msg),
        ));
    };
    build_theme_check_summary(&pkg).map_err(|msg| {
        ThemeValidationError::from_summary(msg.clone(), V2ZipError::SourceDiagnostic(msg))
    })
}

pub fn check_theme_path(path: &Path) -> Result<ThemeCheckSummary, String> {
    check_theme_path_detailed(path).map_err(|e| e.summary)
}
