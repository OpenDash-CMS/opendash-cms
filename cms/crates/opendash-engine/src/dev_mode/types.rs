//! Local Dev Live-Edit overlay (`--dev-theme`, `--dev-plugin`) with strict safety guards.
//!
//! Reads only declared contract files from validated local directories, rejects symlinks,
//! hidden files (`.env`, etc.), and `node_modules`, disables itself immediately if runtime
//! Safe Mode activates, and bumps `SiteCacheEpoch` whenever a file fingerprint changes.

use super::*;

pub(super) use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, RwLock},
    time::UNIX_EPOCH,
};

pub(super) use opendash_core::{
    admin_extensions::AdminExtensions,
    backup::PortableRuntimeConfigV1,
    block_schema::BlockSchema,
    plugin::PluginManifest,
    theme::{ThemeManifest, valid_theme_asset_path},
};

pub(super) use sha2::{Digest, Sha256};

pub(super) use crate::{
    config::RecoveryState,
    package::{
        V2_MAX_THEME_DECODED_BYTES, V2_MAX_THEME_FILES, V2_MAX_THEME_TEMPLATE_TEXT_BYTES,
        validate_theme_relative_path,
    },
    secrets::ensure_no_reparse_or_symlink,
};

pub(super) const MAX_DEV_MANIFEST_BYTES: usize = 64 * 1024;

pub(super) const MAX_DEV_ENTRYPOINT_BYTES: usize = 2 * 1024 * 1024;

pub(super) const MAX_DEV_SCAN_DEPTH: usize = 4;

#[derive(Debug, Clone)]
pub struct DevThemeOverlay {
    pub root: PathBuf,
    pub theme_id: String,
}

#[derive(Debug, Clone)]
pub struct DevPluginOverlay {
    pub root: PathBuf,
    pub plugin_id: String,
}

#[derive(Debug, Clone)]
pub struct DevThemeSnapshot {
    pub manifest: ThemeManifest,
    pub manifest_json: String,
    pub revision_digest: String,
    pub templates: BTreeMap<String, String>,
    pub parts: BTreeMap<String, String>,
    pub page_layouts: BTreeMap<String, String>,
    pub loader_templates: BTreeMap<String, String>,
    pub l10n_catalogs: BTreeMap<String, std::sync::Arc<opendash_core::l10n::Catalog>>,
    pub l10n_files: BTreeMap<String, Vec<u8>>,
    pub blocks: Vec<(BlockSchema, String)>,
    pub functions_js: Option<Vec<u8>>,
    pub admin_extensions: Option<AdminExtensions>,
    pub effective_assets: Vec<String>,
    pub custom_icons: BTreeMap<String, opendash_core::icons::CustomThemeIcon>,
}

#[derive(Debug, Clone)]
pub struct DevPluginSnapshot {
    pub manifest: PluginManifest,
    pub manifest_json: String,
    pub admin_extensions: Option<AdminExtensions>,
    pub code_bytes: Vec<u8>,
    pub blocks: Vec<(BlockSchema, String)>,
    pub l10n_files: BTreeMap<String, Vec<u8>>,
    pub revision_digest: String,
}

pub struct DevOverlayConfig {
    pub(super) dev_theme: Option<DevThemeOverlay>,
    pub(super) dev_plugins: Vec<DevPluginOverlay>,
    pub(super) dev_enabled: bool,
    pub(super) recovery: RecoveryState,
    pub(super) last_fingerprints: Mutex<BTreeMap<String, String>>,
    pub(super) last_error: Mutex<Option<opendash_core::theme::TemplateDiagnostic>>,
}

pub(super) fn compute_dev_fingerprint(entries: &BTreeMap<String, (u64, u128)>) -> String {
    let mut hasher = Sha256::new();
    for (rel, (len, mtime_nanos)) in entries {
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(len.to_le_bytes());
        hasher.update(b"\0");
        hasher.update(mtime_nanos.to_le_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(68);
    hex.push_str("dev-");
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn read_dev_theme_package(canonical_root: &Path) -> Result<DevThemeSnapshot, String> {
    // Live reload can enter the full source compiler from a deeply nested HTTP
    // render future. Keep its bounded parsing stack separate from Tokio workers,
    // as the offline theme-check command does for the same compiler.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("opendash-dev-theme-parse".into())
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, || {
                read_dev_theme_package_on_parser_stack(canonical_root)
            })
            .map_err(|e| format!("Cannot start dev theme parser: {e}"))?
            .join()
            .map_err(|_| "Dev theme parser terminated unexpectedly.".to_owned())?
    })
}

fn scan_root_html_files(canonical_root: &Path, out: &mut BTreeSet<String>) -> Result<(), String> {
    let entries = fs::read_dir(canonical_root).map_err(|e| {
        format!(
            "Không thể đọc thư mục dev '{}': {e}",
            canonical_root.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi duyệt thư mục dev: {e}"))?;
        let fname = entry.file_name();
        let Some(name) = fname.to_str() else {
            continue;
        };
        let entry_path = entry.path();
        ensure_no_reparse_or_symlink(&entry_path)
            .map_err(|_| format!("Từ chối symlink trong thư mục dev: '{name}'."))?;
        let meta = fs::symlink_metadata(&entry_path)
            .map_err(|e| format!("Lỗi đọc metadata '{name}': {e}"))?;
        if meta.file_type().is_symlink() {
            return Err(format!("Từ chối symlink trong thư mục dev: '{name}'."));
        }
        if crate::theme::is_ignored_theme_entry(name, meta.is_dir()) {
            continue;
        }
        if meta.is_file() && name.ends_with(".html") {
            out.insert(name.to_owned());
        }
    }
    Ok(())
}

fn read_dev_theme_package_on_parser_stack(
    canonical_root: &Path,
) -> Result<DevThemeSnapshot, String> {
    let mut fp_entries: BTreeMap<String, (u64, u128)> = BTreeMap::new();
    let mut decoded_total = 0usize;
    let mut file_count = 0usize;

    let mut add_read = |rel: &str, cap: usize| -> Result<Vec<u8>, String> {
        file_count += 1;
        if file_count > V2_MAX_THEME_FILES {
            return Err("Dev theme exceeds the file count limit.".to_owned());
        }
        let (bytes, len, mtime) = read_bounded_contract_file(canonical_root, rel, cap)?;
        decoded_total = decoded_total.saturating_add(bytes.len());
        if decoded_total > V2_MAX_THEME_DECODED_BYTES {
            return Err("Dev theme exceeds the total size limit of 128 MiB.".to_owned());
        }
        fp_entries.insert(rel.to_owned(), (len, mtime));
        Ok(bytes)
    };

    let manifest_bytes = add_read("theme.json", V2_MAX_THEME_TEMPLATE_TEXT_BYTES)?;
    let manifest_json = String::from_utf8(manifest_bytes)
        .map_err(|_| "theme.json must be valid UTF-8.".to_owned())?;
    let raw_manifest: ThemeManifest = serde_json::from_str(&manifest_json)
        .map_err(|_| "theme.json v1 is not valid JSON.".to_owned())?;
    raw_manifest.validate_structural().map_err(str::to_owned)?;

    // Discover auto-registered files (root templates, parts, layouts, patterns, assets)
    let mut discovered_paths = BTreeSet::new();
    scan_root_html_files(canonical_root, &mut discovered_paths)?;
    for subdir in ["template-part", "page-layouts", "patterns", "assets"] {
        let mut sub = Vec::new();
        scan_contract_subdir_files(canonical_root, subdir, 0, &mut sub)?;
        discovered_paths.extend(sub);
    }
    if raw_manifest
        .assets
        .iter()
        .any(|asset| !discovered_paths.contains(asset))
    {
        return Err("Dev theme declares an asset missing from the directory.".to_owned());
    }

    let mut pattern_meta = BTreeMap::new();
    let mut pattern_docs = BTreeMap::new();
    let mut pattern_paths = BTreeSet::new();
    for p in &raw_manifest.patterns {
        pattern_paths.insert(p.file.clone());
    }
    for path in &discovered_paths {
        if path.starts_with("patterns/") && path.ends_with(".json") {
            pattern_paths.insert(path.clone());
        }
    }
    for path in &pattern_paths {
        validate_theme_relative_path(path).map_err(str::to_owned)?;
        let cap = crate::theme::theme_entry_cap_and_allowlist(path).map_err(str::to_owned)?;
        let bytes = add_read(path, cap)?;
        let (meta, doc) = opendash_core::theme::ThemePatternFile::from_json(&bytes)
            .map_err(|_| format!("Pattern '{path}' không đúng định dạng JSON."))?;
        if let Some(stem) = path
            .strip_prefix("patterns/")
            .and_then(|s| s.strip_suffix(".json"))
            && !stem.contains('/')
            && opendash_core::id::valid_snake_key(stem)
        {
            pattern_meta.insert(stem.to_owned(), meta);
        }
        pattern_docs.insert(path.clone(), doc);
    }

    let manifest = opendash_core::theme::resolve_effective_manifest(
        &raw_manifest,
        &discovered_paths,
        &pattern_meta,
    )
    .map_err(str::to_owned)?;
    let _ = &pattern_docs;
    let declarations =
        crate::theme::parse_theme_declarations(&manifest_json).map_err(str::to_owned)?;
    let block_policy = crate::theme::build_theme_block_url_policy(
        &manifest_json,
        &manifest.assets,
        &manifest.theme_id,
        &declarations,
    )
    .map_err(str::to_owned)?;
    let url_policy =
        crate::storage::settings::theme_url_policy_with_assets(&manifest_json, &manifest.assets)
            .map_err(str::to_owned)?;

    let theme_action_ids: Vec<String> = manifest
        .functions
        .as_ref()
        .map(|f| f.actions.iter().map(|a| a.id.clone()).collect())
        .unwrap_or_default();
    if let Some(ref ext) = manifest.admin_extensions {
        ext.validate("theme", &theme_action_ids)
            .map_err(str::to_owned)?;
    }

    // Optional functions.js symmetry
    let func_path = canonical_root.join("functions.js");
    let has_func_file = fs::symlink_metadata(&func_path).is_ok();
    if manifest.functions.is_some() != has_func_file {
        return Err(
            "Dev theme must declare 'functions' in theme.json corresponding to functions.js."
                .to_owned(),
        );
    }
    let functions_js = if has_func_file {
        let cap =
            crate::theme::theme_entry_cap_and_allowlist("functions.js").map_err(str::to_owned)?;
        let bytes = add_read("functions.js", cap)?;
        let src = std::str::from_utf8(&bytes)
            .map_err(|_| "The functions.js file must be valid UTF-8.".to_owned())?;
        crate::plugin::js_runtime::validate_js_module_syntax(src)
            .map_err(|e| format!("The functions.js file has a JavaScript syntax error: {e}"))?;
        Some(bytes)
    } else {
        None
    };

    // Parts
    let mut parts = BTreeMap::new();
    for (key, path) in &manifest.parts {
        validate_theme_relative_path(path).map_err(str::to_owned)?;
        let cap = crate::theme::theme_entry_cap_and_allowlist(path).map_err(str::to_owned)?;
        let bytes = add_read(path, cap)?;
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("Template part '{path}' is not valid UTF-8."))?;
        parts.insert(key.clone(), src);
    }

    // Templates
    let mut templates = BTreeMap::new();
    for decl in &manifest.templates {
        validate_theme_relative_path(&decl.file).map_err(str::to_owned)?;
        let cap = crate::theme::theme_entry_cap_and_allowlist(&decl.file).map_err(str::to_owned)?;
        let bytes = add_read(&decl.file, cap)?;
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("Template '{}' is not valid UTF-8.", decl.file))?;
        let key = decl.canonical_key().map_err(str::to_owned)?;
        templates.insert(key, src);
    }

    // Page layouts
    let mut page_layouts = BTreeMap::new();
    for layout in &manifest.page_layouts {
        validate_theme_relative_path(&layout.file).map_err(str::to_owned)?;
        let cap =
            crate::theme::theme_entry_cap_and_allowlist(&layout.file).map_err(str::to_owned)?;
        let bytes = add_read(&layout.file, cap)?;
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("Page layout '{}' is not valid UTF-8.", layout.file))?;
        page_layouts.insert(layout.key.clone(), src);
    }

    // Loader templates (partials/**, layouts/**, macros/**, templates/plugins/**)
    let mut loader_templates = BTreeMap::new();
    for subdir in ["partials", "layouts", "macros", "templates"] {
        let mut rel_paths = Vec::new();
        scan_contract_subdir_files(canonical_root, subdir, 0, &mut rel_paths)?;
        for rel in rel_paths {
            if !crate::theme::is_loader_template_path(&rel) {
                continue;
            }
            validate_theme_relative_path(&rel).map_err(str::to_owned)?;
            let cap = crate::theme::theme_entry_cap_and_allowlist(&rel).map_err(str::to_owned)?;
            let bytes = add_read(&rel, cap)?;
            let src = String::from_utf8(bytes)
                .map_err(|_| format!("Template '{rel}' không phải UTF-8 hợp lệ."))?;
            minijinja::machinery::parse(&src, &rel, minijinja::syntax::SyntaxConfig::default())
                .map_err(|e| format!("Template '{rel}' có lỗi cú pháp MiniJinja: {e}"))?;
            loader_templates.insert(rel, src);
        }
    }

    // Blocks under blocks/<slug>/{block.json, render.html, <helper>.html}
    let mut block_rel_paths = Vec::new();
    scan_contract_subdir_files(canonical_root, "blocks", 0, &mut block_rel_paths)?;
    let mut block_files = BTreeMap::new();
    for rel in block_rel_paths {
        validate_theme_relative_path(&rel).map_err(str::to_owned)?;
        let cap = crate::theme::theme_entry_cap_and_allowlist(&rel).map_err(str::to_owned)?;
        let bytes = add_read(&rel, cap)?;
        if crate::theme::is_block_helper_template_path(&rel) {
            let src = std::str::from_utf8(&bytes)
                .map_err(|_| format!("Template '{rel}' không phải UTF-8 hợp lệ."))?
                .to_owned();
            minijinja::machinery::parse(&src, &rel, minijinja::syntax::SyntaxConfig::default())
                .map_err(|e| format!("Template '{rel}' có lỗi cú pháp MiniJinja: {e}"))?;
            loader_templates.insert(rel.clone(), src);
        }
        block_files.insert(rel, bytes);
    }
    let block_policy = block_policy.with_block_loader_templates(
        crate::theme::filter_block_loader_templates(&loader_templates),
    );
    let theme_field_sets =
        crate::theme::resolve_theme_field_sets_for_manifest(&manifest).map_err(|e| e.summary)?;
    let blocks = crate::theme::collect_package_blocks_with_sets(
        &block_files,
        &manifest.theme_id,
        Some(&block_policy),
        Some(&theme_field_sets),
    )
    .map_err(str::to_owned)?;
    crate::theme::validate_theme_source_maps_with_loader(
        &manifest,
        &templates,
        &parts,
        &page_layouts,
        &loader_templates,
        &blocks,
        &url_policy,
        &declarations,
    )?;

    // Languages under languages/*.{pot,po,mo}
    let mut lang_rel_paths = Vec::new();
    scan_contract_subdir_files(canonical_root, "languages", 0, &mut lang_rel_paths)?;
    let mut l10n_catalogs = BTreeMap::new();
    let mut l10n_files = BTreeMap::new();
    let domain = manifest
        .text_domain
        .as_deref()
        .unwrap_or(&manifest.theme_id);
    for rel in lang_rel_paths {
        validate_theme_relative_path(&rel).map_err(str::to_owned)?;
        let cap = crate::theme::theme_entry_cap_and_allowlist(&rel).map_err(str::to_owned)?;
        let bytes = add_read(&rel, cap)?;
        l10n_files.insert(rel.clone(), bytes.clone());
        if let Some(stem) = rel
            .strip_prefix("languages/")
            .and_then(|r| r.strip_suffix(".mo"))
            && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
            && let Ok(canon) = opendash_core::l10n::canonicalize_locale_code(raw_loc)
            && let Ok(cat) = opendash_core::l10n::parse_mo(&bytes)
        {
            l10n_catalogs.insert(canon, std::sync::Arc::new(cat));
        } else if let Some(stem) = rel
            .strip_prefix("languages/")
            .and_then(|r| r.strip_suffix(".po"))
            && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
            && let Ok(canon) = opendash_core::l10n::canonicalize_locale_code(raw_loc)
            && !l10n_catalogs.contains_key(&canon)
            && let Ok(text) = std::str::from_utf8(&bytes)
            && let Ok(cat) = opendash_core::l10n::parse_po(text)
        {
            l10n_catalogs.insert(canon, std::sync::Arc::new(cat));
        }
    }

    drop(add_read);

    // Auto-discovered and explicit assets resolved by resolve_effective_manifest
    let effective_assets = manifest.assets.clone();
    for asset_path in &effective_assets {
        validate_theme_relative_path(asset_path).map_err(str::to_owned)?;
        if !valid_theme_asset_path(asset_path) {
            return Err(format!("Invalid asset path: '{asset_path}'."));
        }
        let resolved = safe_resolve_under_root(canonical_root, asset_path)?;
        let meta = fs::symlink_metadata(&resolved)
            .map_err(|e| format!("Error reading metadata for asset '{asset_path}': {e}"))?;
        let mtime_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        fp_entries.insert(asset_path.clone(), (meta.len(), mtime_nanos));
    }

    let mut icon_rel_paths = Vec::new();
    scan_contract_subdir_files(canonical_root, "icons", 0, &mut icon_rel_paths)?;
    let mut custom_icons = BTreeMap::new();
    for rel in icon_rel_paths {
        if custom_icons.len() >= opendash_core::icons::MAX_CUSTOM_THEME_ICONS {
            return Err("Dev theme exceeds the limit of 1024 custom icons.".to_owned());
        }
        let icon_name = rel
            .strip_prefix("icons/")
            .and_then(|s| s.strip_suffix(".svg"))
            .unwrap_or("");
        let (bytes, len, mtime) = read_bounded_contract_file(
            canonical_root,
            &rel,
            opendash_core::icons::MAX_CUSTOM_ICON_SVG_BYTES,
        )?;
        fp_entries.insert(rel.clone(), (len, mtime));
        let raw_svg = std::str::from_utf8(&bytes)
            .map_err(|_| format!("Custom SVG icon '{rel}' must be valid UTF-8."))?;
        let sanitized = opendash_core::icons::sanitize_custom_svg_icon(icon_name, raw_svg)
            .map_err(str::to_owned)?;
        custom_icons.insert(sanitized.name.clone(), sanitized);
    }

    if canonical_root.join("icons.json").exists() {
        let (bytes, len, mtime) = read_bounded_contract_file(
            canonical_root,
            "icons.json",
            opendash_core::icons::metadata::MAX_METADATA_BYTES,
        )?;
        fp_entries.insert("icons.json".to_owned(), (len, mtime));
        if let Err(msg) = opendash_core::icons::metadata::apply(&mut custom_icons, &bytes) {
            eprintln!("{msg}");
        }
    }
    let admin_extensions = manifest.admin_extensions.clone();
    let revision_digest = compute_dev_fingerprint(&fp_entries);

    Ok(DevThemeSnapshot {
        manifest,
        manifest_json,
        revision_digest,
        templates,
        parts,
        page_layouts,
        loader_templates,
        l10n_catalogs,
        l10n_files,
        blocks,
        functions_js,
        admin_extensions,
        effective_assets,
        custom_icons,
    })
}

pub(super) fn read_dev_plugin_templates_from_root(
    root: &Path,
) -> Result<BTreeMap<String, String>, String> {
    if !root.join("templates").is_dir() {
        return Ok(BTreeMap::new());
    }
    let mut rels = Vec::new();
    scan_contract_subdir_files(root, "templates", 0, &mut rels)?;
    let mut out = BTreeMap::new();
    for rel in rels {
        let Some(sub) = rel.strip_prefix("templates/") else {
            continue;
        };
        if !rel.ends_with(".html") {
            continue;
        }
        let (bytes, _, _) =
            read_bounded_contract_file(root, &rel, crate::package::V2_MAX_TEXT_BYTES)?;
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("Template '{rel}' must be valid UTF-8."))?;
        out.insert(sub.to_owned(), src);
    }
    Ok(out)
}

/// Validates startup safety guards before activating Dev Live-Edit Mode.
pub fn validate_startup_guards(
    has_dev_flags: bool,
    portable: &PortableRuntimeConfigV1,
    bind_mode: crate::config::BindMode,
    allow_dev_remote: bool,
) -> Result<(), String> {
    if !has_dev_flags {
        return Ok(());
    }
    if portable.recovery_safe_mode {
        return Err(
            "Không thể khởi chạy Dev Mode (--dev-theme/--dev-plugin) khi recovery_safe_mode đang bật."
                .to_owned(),
        );
    }
    if (portable.trusted_public_origin.is_some()
        || bind_mode == crate::config::BindMode::ContainerProxy)
        && !allow_dev_remote
    {
        return Err(
            "Từ chối khởi chạy Dev Mode khi trusted_public_origin hoặc bind container đã được cấu hình; chỉ dùng cục bộ hoặc truyền thêm --allow-dev-remote."
                .to_owned(),
        );
    }
    Ok(())
}
