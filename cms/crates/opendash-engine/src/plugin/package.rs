use opendash_core::block_schema::BlockSchema;
use opendash_core::registry::ResourceOwner;

use std::{
    collections::{BTreeMap, HashSet},
    io::Read as _,
    path::Path,
};

use wasmi::{Engine, ExternType, Module, ValType};

use crate::package::{
    V2_MAX_EXPANSION_RATIO, open_bounded_zip, read_bounded_entry, validate_theme_relative_path,
};

use super::manifest::PluginManifest;

pub const MAX_PLUGIN_ZIP_BYTES: usize = 5 * 1024 * 1024;

pub const MAX_UNCOMPRESSED_TOTAL_BYTES: usize = 10 * 1024 * 1024;

pub const MAX_WASM_BYTES: usize = 2 * 1024 * 1024;

pub const MAX_MANIFEST_BYTES: usize = 64 * 1024; // 64 KB

pub const MAX_PLUGIN_FILES: usize = 104;

pub const MAX_PLUGIN_DIR_DEPTH: usize = 4;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct PluginCheckSummary {
    pub ok: bool,
    pub plugin_id: String,
    pub version: String,
    pub manifest_schema: u32,
    pub hooks: Vec<String>,
    pub filters: Vec<String>,
    pub actions: Vec<String>,
    pub blocks: Vec<String>,
    pub settings_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub public_assets: Vec<String>,
}

pub(crate) fn is_schema_four_manifest(json: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|manifest| manifest["manifest_schema"].as_u64())
        == Some(4)
}

pub fn public_asset_max_bytes(name: &str) -> Option<usize> {
    let mime = opendash_core::plugin::public_asset_mime(name)?;
    Some(if mime.starts_with("text/") {
        crate::package::V2_MAX_THEME_ASSET_TEXT_BYTES
    } else {
        crate::package::V2_MAX_RASTER_BYTES
    })
}

pub(crate) fn plugin_entry_max_bytes(name: &str) -> Option<usize> {
    if name == "manifest.json" {
        Some(MAX_MANIFEST_BYTES)
    } else if name == "plugin.wasm" || name == "plugin.js" {
        Some(MAX_WASM_BYTES)
    } else if name == "README.md" {
        Some(MAX_UNCOMPRESSED_TOTAL_BYTES)
    } else if name.starts_with("blocks/") {
        Some(crate::package::V2_MAX_TEXT_BYTES)
    } else if name.starts_with("templates/") && name.ends_with(".html") {
        Some(crate::package::V2_MAX_TEXT_BYTES)
    } else if name.starts_with("languages/")
        && (name.ends_with(".pot") || name.ends_with(".po") || name.ends_with(".mo"))
    {
        Some(256 * 1024)
    } else {
        public_asset_max_bytes(name)
    }
}

pub fn validate_wasm_module_bytes(engine: &Engine, wasm_bytes: &[u8]) -> Result<(), &'static str> {
    let module = Module::new(engine, wasm_bytes)
        .map_err(|_| "Module WebAssembly không hợp lệ hoặc cấu trúc bị lỗi.")?;

    let run_export = module.exports().find(|e| e.name() == "opendash_run");
    let Some(run_export) = run_export else {
        return Err("Module WebAssembly phải export 'opendash_run'.");
    };
    match run_export.ty() {
        ExternType::Func(func_ty) => {
            if !func_ty.params().is_empty() || func_ty.results() != [ValType::I32] {
                return Err("Hàm export 'opendash_run' phải có signature () -> i32.");
            }
        }
        _ => return Err("Export 'opendash_run' phải là function."),
    }

    let memory_export = module.exports().find(|e| e.name() == "memory");
    let Some(memory_export) = memory_export else {
        return Err("Module WebAssembly phải export 'memory'.");
    };
    if !matches!(memory_export.ty(), ExternType::Memory(_)) {
        return Err("Export 'memory' phải là linear memory.");
    }

    for import in module.imports() {
        let (expected_params, expected_results, non_func_err, bad_sig_err): (
            &[ValType],
            &[ValType],
            &'static str,
            &'static str,
        ) = match (import.module(), import.name()) {
            ("opendash_v1", "host_get_input_len") => (
                &[],
                &[ValType::I32],
                "Import 'opendash_v1:host_get_input_len' must be a function.",
                "Import 'opendash_v1:host_get_input_len' has an invalid function signature.",
            ),
            ("opendash_v1", "host_read_input") => (
                &[ValType::I32, ValType::I32],
                &[ValType::I32],
                "Import 'opendash_v1:host_read_input' must be a function.",
                "Import 'opendash_v1:host_read_input' has an invalid function signature.",
            ),
            ("opendash_v1", "host_write_output") => (
                &[ValType::I32, ValType::I32],
                &[ValType::I32],
                "Import 'opendash_v1:host_write_output' must be a function.",
                "Import 'opendash_v1:host_write_output' has an invalid function signature.",
            ),
            ("opendash_v1", "host_call") => (
                &[ValType::I32, ValType::I32, ValType::I32, ValType::I32],
                &[ValType::I32],
                "Import 'opendash_v1:host_call' must be a function.",
                "Import 'opendash_v1:host_call' has an invalid function signature.",
            ),
            ("opendash_v1", "host_last_resp_len") => (
                &[],
                &[ValType::I32],
                "Import 'opendash_v1:host_last_resp_len' must be a function.",
                "Import 'opendash_v1:host_last_resp_len' has an invalid function signature.",
            ),
            ("opendash_v1", "host_read_last_resp") => (
                &[ValType::I32, ValType::I32],
                &[ValType::I32],
                "Import 'opendash_v1:host_read_last_resp' must be a function.",
                "Import 'opendash_v1:host_read_last_resp' has an invalid function signature.",
            ),
            ("env", "abort") => (
                &[ValType::I32, ValType::I32, ValType::I32, ValType::I32],
                &[],
                "Import 'env:abort' must be a function.",
                "Import 'env:abort' has an invalid function signature.",
            ),
            _ => {
                return Err(
                    "Module WebAssembly chứa import không được phép (từ chối WASI/unknown env).",
                );
            }
        };

        let ExternType::Func(func_ty) = import.ty() else {
            return Err(non_func_err);
        };
        if func_ty.params() != expected_params || func_ty.results() != expected_results {
            return Err(bad_sig_err);
        }
    }
    Ok(())
}

fn consistent_package_paths<'a>(paths: impl IntoIterator<Item = &'a str>) -> bool {
    let mut entries = BTreeMap::new();
    for path in paths {
        for prefix in path
            .match_indices('/')
            .map(|(end, _)| &path[..end])
            .chain(std::iter::once(path))
        {
            let entry = (prefix, prefix == path);
            match entries.entry(prefix.to_ascii_lowercase()) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(entry);
                }
                std::collections::btree_map::Entry::Occupied(slot) if *slot.get() != entry => {
                    return false;
                }
                _ => {}
            }
        }
    }
    true
}

#[derive(Debug)]
pub struct PluginPackage {
    pub manifest: PluginManifest,
    pub admin_extensions: Option<opendash_core::admin_extensions::AdminExtensions>,
    pub wasm_bytes: Vec<u8>,
    pub blocks: Vec<(BlockSchema, String)>,
    pub l10n_files: BTreeMap<String, Vec<u8>>,
    pub template_files: BTreeMap<String, Vec<u8>>,
    pub public_assets: Vec<String>,
    pub(crate) accepted_files: Option<BTreeMap<String, Vec<u8>>>,
}

impl PluginPackage {
    pub fn from_zip_default_engine(bytes: &[u8]) -> Result<Self, &'static str> {
        let engine = Engine::default();
        Self::from_zip(bytes, &engine)
    }

    pub fn from_dir_default_engine(root: &Path) -> Result<Self, String> {
        let engine = Engine::default();
        Self::from_dir(root, &engine)
    }

    pub fn from_zip(bytes: &[u8], engine: &Engine) -> Result<Self, &'static str> {
        let mut archive = open_bounded_zip(
            bytes,
            MAX_PLUGIN_ZIP_BYTES,
            "Kích thước file ZIP vượt quá giới hạn 5 MB.",
            "Invalid ZIP.",
        )?;
        if archive.len() > 256 {
            return Err("ZIP chứa quá nhiều entry (tối đa 256).");
        }

        let mut total_actual_uncompressed: usize = 0;
        let mut seen_lower = HashSet::new();
        let mut files = BTreeMap::new();
        let mut regular_files = 0usize;

        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|_| "Không thể đọc mục trong ZIP.")?;
            if let Some(mode) = file.unix_mode()
                && (mode & 0o170000) == 0o120000
            {
                return Err("ZIP chứa symlink bị cấm.");
            }
            let name = file
                .name()
                .map_err(|_| "ZIP chứa đường dẫn UTF-8 không hợp lệ.")?
                .to_string();
            if file.is_dir() {
                let trimmed = name.trim_end_matches('/');
                if !trimmed.is_empty() {
                    validate_theme_relative_path(trimmed)?;
                }
                if file.size() != 0 {
                    return Err("Thư mục trong ZIP phải rỗng.");
                }
                continue;
            }
            let name = validate_theme_relative_path(&name)?;
            regular_files += 1;
            if regular_files > MAX_PLUGIN_FILES {
                return Err("ZIP contains too many files (maximum 104 files).");
            }
            if !seen_lower.insert(name.to_ascii_lowercase()) {
                return Err("ZIP chứa mục trùng lặp hoặc xung đột chữ hoa/thường.");
            }

            // Only contract-supported files allowed
            let max_file_limit = plugin_entry_max_bytes(&name)
                .ok_or("ZIP chứa file không được hỗ trợ trong hợp đồng ABI v1.")?;
            if name.starts_with("assets/")
                && file
                    .unix_mode()
                    .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000))
            {
                return Err("Plugin assets must be regular files.");
            }

            let remaining_total =
                MAX_UNCOMPRESSED_TOTAL_BYTES.saturating_sub(total_actual_uncompressed);
            let read_cap = std::cmp::min(max_file_limit, remaining_total);
            if file.size() > read_cap as u64 {
                return Err("File plugin vượt quá giới hạn giải nén.");
            }
            let compressed_size = file.compressed_size();

            let buffer =
                read_bounded_entry(&mut file, read_cap, "Error reading file contents in ZIP.")?;
            if (compressed_size == 0 && !buffer.is_empty())
                || (compressed_size > 0
                    && (buffer.len() as u64)
                        > compressed_size.saturating_mul(V2_MAX_EXPANSION_RATIO))
            {
                return Err("ZIP chứa tỷ lệ giải nén bất thường.");
            }

            if buffer.len() > max_file_limit {
                return Err(oversized_plugin_entry_err(&name));
            }

            total_actual_uncompressed = total_actual_uncompressed
                .checked_add(buffer.len())
                .ok_or("Dung lượng giải nén vượt quá giới hạn.")?;

            if total_actual_uncompressed > MAX_UNCOMPRESSED_TOTAL_BYTES {
                return Err("Tổng dung lượng giải nén thực tế vượt quá giới hạn 10 MB.");
            }

            files.insert(name, buffer);
        }

        Self::finish_from_file_map(files, engine)
    }

    pub fn from_dir(root: &Path, engine: &Engine) -> Result<Self, String> {
        crate::secrets::ensure_no_reparse_or_symlink(root).map_err(|e| e.1.into_owned())?;
        let meta = std::fs::symlink_metadata(root).map_err(|e| {
            format!(
                "Could not access plugin directory '{}': {e}",
                root.display()
            )
        })?;
        if !meta.is_dir() {
            return Err(format!(
                "Đường dẫn '{}' không phải thư mục plugin hợp lệ.",
                root.display()
            ));
        }

        let mut files = BTreeMap::new();
        super::package_stored::walk_plugin_dir(
            root,
            "",
            0,
            &mut 0,
            &mut HashSet::new(),
            &mut files,
        )?;
        Self::finish_from_file_map(files, engine).map_err(str::to_owned)
    }

    pub fn from_path(path: &Path, engine: &Engine) -> Result<Self, String> {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Could not access plugin path '{}': {e}", path.display()))?;
        if meta.is_file() {
            if meta.len() > MAX_PLUGIN_ZIP_BYTES as u64 {
                return Err("Kích thước file ZIP vượt quá giới hạn 5 MB.".to_owned());
            }
            let file = std::fs::File::open(path)
                .map_err(|e| format!("Không thể mở file ZIP '{}': {e}", path.display()))?;
            let mut bytes = Vec::with_capacity(meta.len() as usize);
            file.take((MAX_PLUGIN_ZIP_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Không thể đọc file ZIP '{}': {e}", path.display()))?;
            Self::from_zip(&bytes, engine).map_err(str::to_owned)
        } else if meta.is_dir() {
            Self::from_dir(path, engine)
        } else {
            Err(format!(
                "Đường dẫn '{}' không phải file hoặc thư mục hợp lệ.",
                path.display()
            ))
        }
    }

    pub(crate) fn finish_from_file_map(
        files: BTreeMap<String, Vec<u8>>,
        engine: &Engine,
    ) -> Result<Self, &'static str> {
        let manifest_text = std::str::from_utf8(
            files
                .get("manifest.json")
                .ok_or("Plugin package is missing manifest.json.")?,
        )
        .map_err(|_| "manifest.json không phải UTF-8 hợp lệ.")?
        .to_owned();
        let extra_files = files
            .iter()
            .filter(|(path, _)| {
                !matches!(
                    path.as_str(),
                    "manifest.json" | "README.md" | "plugin.wasm" | "plugin.js"
                ) && !path.starts_with("assets/")
            })
            .map(|(path, bytes)| (path.clone(), bytes.clone()))
            .collect();
        let (manifest_text, extra_files) =
            super::package_stored::expand_local_metadata(manifest_text, extra_files)?;
        let (manifest, public_assets) =
            PluginManifest::from_json_with_package_assets(&manifest_text)?;
        if manifest.manifest_schema == 4 {
            if files.iter().any(|(path, bytes)| {
                matches!(path.as_str(), "blocks.json" | "admin-extensions.json")
                    || opendash_core::backup::validate_safe_relative_key(path).is_err()
                    || bytes.len() > crate::package::V2_MAX_RASTER_BYTES
            }) {
                return Err("Schema 4 plugin package contains an invalid file.");
            }
            for (path, bytes) in &files {
                if path.starts_with("assets/") {
                    super::package_asset_sec::validate_plugin_asset_entry(path, bytes)?;
                }
            }
            if !consistent_package_paths(files.keys().map(String::as_str)) {
                return Err("Schema 4 plugin package contains conflicting paths.");
            }
            if public_assets.iter().any(|path| !files.contains_key(path)) {
                return Err("Plugin package is missing a file declared in public_assets.");
            }
        } else if files.keys().any(|path| path.starts_with("assets/")) {
            return Err("Plugin assets require manifest_schema 4.");
        }
        let wasm_content = files.get("plugin.wasm").cloned();
        let js_content = files.get("plugin.js").cloned();
        let accepted_files = (manifest.manifest_schema == 4).then_some(files);
        if wasm_content.is_some() && js_content.is_some() {
            return Err("Plugin package must not contain both plugin.wasm and plugin.js.");
        }
        let mut block_files = BTreeMap::new();
        let mut raw_l10n = BTreeMap::new();
        let mut template_files = BTreeMap::new();
        for (rel, bytes) in extra_files {
            if rel.starts_with("languages/") {
                raw_l10n.insert(rel, bytes);
            } else if rel.starts_with("templates/") {
                validate_plugin_template_entry(&rel, &bytes)?;
                template_files.insert(rel, bytes);
            } else {
                block_files.insert(rel, bytes);
            }
        }
        let blocks = crate::theme::collect_package_blocks_with_options(
            &block_files,
            &manifest.id,
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )?;
        crate::storage::page::validate_package_blocks_against_core_catalog(
            ResourceOwner::Plugin(manifest.id.clone()),
            &blocks,
        )?;
        let l10n_files = super::package_l10n::validate_and_collect_plugin_l10n(&raw_l10n)?;
        let raw: serde_json::Value = serde_json::from_str(&manifest_text)
            .map_err(|_| "admin_extensions không đúng JSON.")?;
        let admin_extensions = match raw.get("admin_extensions") {
            Some(value) => Some(
                serde_json::from_value(value.clone())
                    .map_err(|_| "admin_extensions không đúng cấu trúc.")?,
            ),
            None => None,
        };

        let wasm_bytes = match manifest.entrypoint.as_str() {
            "plugin.js" => {
                if wasm_content.is_some() {
                    return Err(
                        "Manifest declares entrypoint 'plugin.js' but the package contains plugin.wasm.",
                    );
                }
                let bytes = js_content.ok_or("Plugin package is missing plugin.js.")?;
                let src = std::str::from_utf8(&bytes)
                    .map_err(|_| "The plugin.js file must be valid UTF-8.")?;
                super::js_runtime::validate_js_module_syntax(src)
                    .map_err(|_| "The plugin.js file has a JavaScript syntax error.")?;
                bytes
            }
            _ => {
                if js_content.is_some() {
                    return Err(
                        "Manifest declares entrypoint 'plugin.wasm' but the package contains plugin.js.",
                    );
                }
                let bytes = wasm_content.ok_or("Plugin package is missing plugin.wasm.")?;
                validate_wasm_module_bytes(engine, &bytes)?;
                bytes
            }
        };

        Ok(Self {
            manifest,
            admin_extensions,
            wasm_bytes,
            blocks,
            l10n_files,
            template_files,
            public_assets,
            accepted_files,
        })
    }
}

fn validate_plugin_template_entry(rel: &str, bytes: &[u8]) -> Result<(), &'static str> {
    let Some(sub) = rel.strip_prefix("templates/") else {
        return Err("Đường dẫn template của plugin không hợp lệ.");
    };
    if sub.is_empty()
        || !sub.ends_with(".html")
        || opendash_core::backup::validate_safe_relative_key(rel).is_err()
    {
        return Err("Template của plugin chỉ hỗ trợ file .html an toàn dưới templates/.");
    }
    if bytes.len() > crate::package::V2_MAX_TEXT_BYTES {
        return Err("Template của plugin vượt quá giới hạn 512 KB.");
    }
    let src = std::str::from_utf8(bytes)
        .map_err(|_| "Template trong templates/ của plugin phải là UTF-8 hợp lệ.")?;
    minijinja::machinery::parse(src, rel, minijinja::syntax::SyntaxConfig::default())
        .map_err(|_| "Template của plugin có lỗi cú pháp MiniJinja.")?;
    Ok(())
}

pub(super) fn oversized_plugin_entry_err(name: &str) -> &'static str {
    match name {
        "manifest.json" => "manifest.json vượt quá giới hạn kích thước 64 KB.",
        "plugin.wasm" => "File plugin.wasm vượt quá giới hạn kích thước 2 MB.",
        "plugin.js" => "The plugin.js file exceeds the 2 MB size limit.",
        _ => "File trong ZIP vượt quá giới hạn kích thước.",
    }
}

#[allow(clippy::too_many_arguments)]

pub fn check_plugin_path(path: &Path) -> Result<PluginCheckSummary, String> {
    let mut config = wasmi::Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let pkg = PluginPackage::from_path(path, &engine)?;
    let mut hooks: Vec<String> = pkg
        .manifest
        .hooks
        .iter()
        .map(|h| h.as_str().to_owned())
        .collect();
    hooks.sort();

    let mut filters: Vec<String> = pkg
        .manifest
        .filters
        .iter()
        .map(|f| f.as_str().to_owned())
        .collect();
    filters.sort();

    let mut actions: Vec<String> = pkg.manifest.actions.iter().map(|a| a.id.clone()).collect();
    actions.sort();

    let mut blocks: Vec<String> = pkg.blocks.iter().map(|(s, _)| s.id.clone()).collect();
    blocks.sort();

    Ok(PluginCheckSummary {
        ok: true,
        plugin_id: pkg.manifest.id,
        version: pkg.manifest.version,
        manifest_schema: pkg.manifest.manifest_schema,
        hooks,
        filters,
        actions,
        blocks,
        public_assets: pkg.public_assets,
        settings_count: pkg
            .manifest
            .settings_schema
            .iter()
            .filter(|s| !s.is_ui_only())
            .count(),
    })
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod block_package_tests;
