//! Read host-created current/legacy installation files without widening the ZIP ABI.
use super::package::*;
use crate::package::validate_theme_relative_path;
use std::{
    collections::{BTreeMap, HashSet},
    io::Read,
    path::Path,
};
#[derive(serde::Deserialize)]
struct StoredBlock {
    schema: opendash_core::block_schema::BlockSchema,
    template: String,
}

pub(crate) fn expand_local_metadata(
    manifest: String,
    mut files: BTreeMap<String, Vec<u8>>,
) -> Result<(String, BTreeMap<String, Vec<u8>>), &'static str> {
    let mut value: serde_json::Value =
        serde_json::from_str(&manifest).map_err(|_| "Invalid installed manifest")?;
    if let Some(ext) = files.remove("admin-extensions.json") {
        let ext: serde_json::Value =
            serde_json::from_slice(&ext).map_err(|_| "Invalid installed admin extensions")?;
        if value.get("admin_extensions").is_some_and(|v| v != &ext) {
            return Err("Conflicting installed admin extensions");
        }
        value["admin_extensions"] = ext;
    }
    if let Some(blocks) = files.remove("blocks.json") {
        let blocks: BTreeMap<String, StoredBlock> =
            serde_json::from_slice(&blocks).map_err(|_| "Invalid installed blocks")?;
        if blocks.len() > 32 {
            return Err("Too many installed blocks");
        }
        for (slug, block) in blocks {
            if !opendash_core::id::valid_kebab_segment_with_limit(&slug, 64) {
                return Err("Invalid installed block slug");
            }
            for (name, bytes) in [
                (
                    format!("blocks/{slug}/block.json"),
                    serde_json::to_vec(&block.schema).map_err(|_| "Invalid installed schema")?,
                ),
                (
                    format!("blocks/{slug}/render.html"),
                    block.template.into_bytes(),
                ),
            ] {
                if files.insert(name, bytes).is_some() {
                    return Err("Conflicting installed block files");
                }
            }
        }
    }
    Ok((
        serde_json::to_string(&value).map_err(|_| "Invalid installed manifest")?,
        files,
    ))
}

impl PluginPackage {
    pub(crate) fn from_stored_files(
        mut files: BTreeMap<String, Vec<u8>>,
        engine: &wasmi::Engine,
    ) -> Result<Self, &'static str> {
        if files.len() > MAX_PLUGIN_FILES
            || files.values().map(Vec::len).sum::<usize>() > MAX_UNCOMPRESSED_TOTAL_BYTES
        {
            return Err("Installed plugin exceeds bounds");
        }
        for (name, bytes) in &files {
            let bound = if matches!(name.as_str(), "blocks.json" | "admin-extensions.json") {
                crate::package::V2_MAX_TEXT_BYTES
            } else {
                plugin_entry_max_bytes(name).ok_or("Unsupported installed plugin file")?
            };
            if bytes.len() > bound {
                return Err("Installed plugin file exceeds bound");
            }
        }
        let manifest = String::from_utf8(
            files
                .remove("manifest.json")
                .ok_or("Installed plugin manifest missing")?,
        )
        .map_err(|_| "Invalid installed manifest")?;
        let wasm = files.remove("plugin.wasm");
        let js = files.remove("plugin.js");
        files.remove("README.md");
        Self::finish_from_raw_parts(manifest, wasm, js, files, engine)
    }
}

pub(super) fn walk_plugin_dir(
    dir: &Path,
    rel_prefix: &str,
    depth: usize,
    regular_files: &mut usize,
    total_actual_uncompressed: &mut usize,
    seen_lower: &mut HashSet<String>,
    manifest_content: &mut Option<String>,
    wasm_content: &mut Option<Vec<u8>>,
    js_content: &mut Option<Vec<u8>>,
    block_files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("Không thể đọc thư mục '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc mục thư mục plugin: {e}"))?;
        let file_name = entry.file_name();
        let name = file_name.to_str().ok_or_else(|| {
            "Tên file hoặc thư mục trong plugin không phải UTF-8 hợp lệ.".to_owned()
        })?;
        if name.starts_with('.') {
            return Err(format!("Không cho phép entry ẩn trong plugin: {name}"));
        }
        let rel_path = if rel_prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{rel_prefix}/{name}")
        };
        let entry_path = entry.path();
        let meta = std::fs::symlink_metadata(&entry_path)
            .map_err(|e| format!("Không thể kiểm tra metadata '{rel_path}': {e}"))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            return Err(format!(
                "Không cho phép symlink bên trong plugin: {rel_path}"
            ));
        }
        if ft.is_dir() {
            if depth >= MAX_PLUGIN_DIR_DEPTH {
                return Err(format!(
                    "Thư mục plugin vượt quá giới hạn độ sâu tối đa ({MAX_PLUGIN_DIR_DEPTH}): {rel_path}"
                ));
            }
            validate_theme_relative_path(&rel_path).map_err(str::to_owned)?;
            if !seen_lower.insert(rel_path.to_ascii_lowercase()) {
                return Err(format!(
                    "Đường dẫn plugin bị trùng lặp không phân biệt hoa thường: {rel_path}"
                ));
            }
            walk_plugin_dir(
                &entry_path,
                &rel_path,
                depth + 1,
                regular_files,
                total_actual_uncompressed,
                seen_lower,
                manifest_content,
                wasm_content,
                js_content,
                block_files,
            )?;
        } else if ft.is_file() {
            let rel_path = validate_theme_relative_path(&rel_path).map_err(str::to_owned)?;
            *regular_files += 1;
            if *regular_files > MAX_PLUGIN_FILES {
                return Err(format!(
                    "Thư mục plugin chứa quá nhiều file (tối đa {MAX_PLUGIN_FILES} file)."
                ));
            }
            if !seen_lower.insert(rel_path.to_ascii_lowercase()) {
                return Err(format!(
                    "Đường dẫn plugin bị trùng lặp không phân biệt hoa thường: {rel_path}"
                ));
            }
            let max_file_limit =
                (if matches!(rel_path.as_str(), "blocks.json" | "admin-extensions.json") {
                    Some(crate::package::V2_MAX_TEXT_BYTES)
                } else {
                    plugin_entry_max_bytes(&rel_path)
                })
                .ok_or_else(|| {
                    format!(
                        "Thư mục plugin chứa file không được hỗ trợ trong hợp đồng ABI: {rel_path}"
                    )
                })?;
            let remaining_total =
                MAX_UNCOMPRESSED_TOTAL_BYTES.saturating_sub(*total_actual_uncompressed);
            let read_cap = std::cmp::min(max_file_limit, remaining_total);
            if meta.len() > read_cap as u64 {
                return Err(format!(
                    "File '{rel_path}' vượt quá giới hạn kích thước ({read_cap} bytes)."
                ));
            }
            let file = std::fs::File::open(&entry_path)
                .map_err(|e| format!("Không thể mở file '{rel_path}': {e}"))?;
            let mut buffer = Vec::with_capacity((meta.len() as usize).min(read_cap));
            file.take((read_cap + 1) as u64)
                .read_to_end(&mut buffer)
                .map_err(|e| format!("Không thể đọc file '{rel_path}': {e}"))?;
            if buffer.len() > max_file_limit {
                return Err(oversized_plugin_entry_err(&rel_path).to_owned());
            }
            *total_actual_uncompressed = total_actual_uncompressed
                .checked_add(buffer.len())
                .ok_or_else(|| "Tổng dung lượng plugin vượt quá giới hạn.".to_owned())?;
            if *total_actual_uncompressed > MAX_UNCOMPRESSED_TOTAL_BYTES {
                return Err("Tổng dung lượng plugin vượt quá giới hạn 10 MB.".to_owned());
            }
            match rel_path.as_str() {
                "manifest.json" => {
                    let text = String::from_utf8(buffer)
                        .map_err(|_| "manifest.json không phải UTF-8 hợp lệ.".to_owned())?;
                    *manifest_content = Some(text);
                }
                "plugin.wasm" => {
                    *wasm_content = Some(buffer);
                }
                "plugin.js" => {
                    *js_content = Some(buffer);
                }
                _ if rel_path.starts_with("blocks/")
                    || rel_path.starts_with("languages/")
                    || matches!(rel_path.as_str(), "blocks.json" | "admin-extensions.json") =>
                {
                    block_files.insert(rel_path, buffer);
                }
                _ => {}
            }
        } else {
            return Err(format!(
                "Không cho phép entry không phải file thường trong plugin: {rel_path}"
            ));
        }
    }
    Ok(())
}
