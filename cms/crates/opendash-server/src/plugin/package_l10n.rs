//! Validation, disk loading, and MO compilation helpers for plugin `languages/` packs.

use std::{collections::BTreeMap, fs, path::Path};

use crate::l10n::{L10nScope, registry::parse_pack_stem};
use crate::package::validate_theme_relative_path;

pub const MAX_PLUGIN_L10N_FILES: usize = 32;

pub const MAX_PLUGIN_L10N_FILE_BYTES: usize = 256 * 1024;

pub(crate) fn is_supported_l10n_rel_path(rel_path: &str) -> bool {
    let Some(name) = rel_path.strip_prefix("languages/") else {
        return false;
    };
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.starts_with('.')
        && name.is_ascii()
        && (name.ends_with(".pot") || name.ends_with(".po") || name.ends_with(".mo"))
}

pub(crate) fn validate_and_collect_plugin_l10n(
    raw_files: &BTreeMap<String, Vec<u8>>,
) -> Result<BTreeMap<String, Vec<u8>>, &'static str> {
    if raw_files.len() > MAX_PLUGIN_L10N_FILES {
        return Err("Plugin exceeds the maximum of 32 localization files in languages/.");
    }
    let mut validated = BTreeMap::new();
    for (rel, bytes) in raw_files {
        let clean = validate_theme_relative_path(rel)?;
        if !is_supported_l10n_rel_path(&clean) {
            return Err("Files in languages/ must be valid flat .pot, .po, or .mo files.");
        }
        if bytes.len() > MAX_PLUGIN_L10N_FILE_BYTES {
            return Err("File in languages/ exceeds the limit of 256 KiB.");
        }
        if clean.ends_with(".mo") {
            opendash_core::l10n::parse_mo(bytes)
                .map_err(|_| "Invalid .mo file in languages/.")?;
        } else {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| "The .po/.pot file in languages/ must be UTF-8.")?;
            opendash_core::l10n::parse_po(text)
                .map_err(|_| "Invalid .po/.pot file in languages/.")?;
        }
        validated.insert(clean, bytes.clone());
    }
    Ok(validated)
}

pub(crate) fn read_and_validate_plugin_l10n_dir(
    rev_dir: &Path,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let lang_dir = rev_dir.join("languages");
    let meta = match fs::symlink_metadata(&lang_dir) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(format!("Could not read languages/ directory: {e}")),
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("Invalid languages/ directory in plugin revision.".to_owned());
    }
    crate::secrets::ensure_no_reparse_or_symlink(&lang_dir)
        .map_err(|_| "The languages/ directory contains a forbidden symlink.".to_owned())?;

    let mut raw = BTreeMap::new();
    let entries =
        fs::read_dir(&lang_dir).map_err(|e| format!("Could not traverse languages/: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Error reading entry in languages/: {e}"))?;
        let fname = entry.file_name();
        let name = fname
            .to_str()
            .ok_or_else(|| "Filename in languages/ is not UTF-8.".to_owned())?;
        let rel = format!("languages/{name}");
        let p = entry.path();
        let emeta = fs::symlink_metadata(&p)
            .map_err(|e| format!("Could not inspect metadata for '{rel}': {e}"))?;
        if emeta.file_type().is_symlink() || !emeta.is_file() {
            return Err(format!("Entry '{rel}' is not a valid regular file."));
        }
        crate::secrets::ensure_no_reparse_or_symlink(&p)
            .map_err(|_| format!("File '{rel}' contains a forbidden symlink."))?;
        if emeta.len() > MAX_PLUGIN_L10N_FILE_BYTES as u64 {
            return Err(format!("File '{rel}' exceeds the limit of 256 KiB."));
        }
        let bytes = fs::read(&p).map_err(|e| format!("Could not read '{rel}': {e}"))?;
        raw.insert(rel, bytes);
        if raw.len() > MAX_PLUGIN_L10N_FILES {
            return Err("Plugin revision exceeds 32 languages/ files.".to_owned());
        }
    }
    validate_and_collect_plugin_l10n(&raw).map_err(str::to_owned)
}

pub(crate) fn compile_l10n_files_to_mo_map(
    scope: L10nScope,
    forced_domain: Option<&str>,
    files: &BTreeMap<String, Vec<u8>>,
) -> BTreeMap<(L10nScope, String, String), Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut po_fallback: Vec<(String, String, &[u8])> = Vec::new();
    for (rel, bytes) in files {
        let Some(fname) = rel.strip_prefix("languages/") else {
            continue;
        };
        if let Some(stem) = fname.strip_suffix(".mo") {
            if let Some((parsed_domain, locale)) = parse_pack_stem(scope, stem) {
                let domain = forced_domain.unwrap_or(&parsed_domain).to_owned();
                out.insert((scope, domain, locale), bytes.clone());
            }
        } else if let Some(stem) = fname.strip_suffix(".po")
            && let Some((parsed_domain, locale)) = parse_pack_stem(scope, stem)
        {
            let domain = forced_domain.unwrap_or(&parsed_domain).to_owned();
            po_fallback.push((domain, locale, bytes.as_slice()));
        }
    }
    for (domain, locale, po_bytes) in po_fallback {
        let key = (scope, domain, locale);
        if !out.contains_key(&key)
            && let Ok(text) = std::str::from_utf8(po_bytes)
            && let Ok(mo_bytes) = opendash_core::l10n::compile_po_to_mo(text)
        {
            out.insert(key, mo_bytes);
        }
    }
    out
}

pub(crate) fn write_staged_plugin_l10n_dir(
    staging_dir: &Path,
    l10n_files: &BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    if l10n_files.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(staging_dir.join("languages"))
        .map_err(|e| format!("Could not create languages/ directory: {e}"))?;
    for (rel, bytes) in l10n_files {
        if !is_supported_l10n_rel_path(rel) {
            return Err("Invalid plugin languages/ path.".to_owned());
        }
        crate::storage::plugin::write_durable_file(&staging_dir.join(rel), bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_compiles_plugin_po_to_mo() {
        let po = b"msgid \"\"\nmsgstr \"Content-Type: text/plain; charset=UTF-8\\nPlural-Forms: nplurals=1; plural=0;\\n\"\n\nmsgid \"Hello\"\nmsgstr \"Xin chao\"\n";
        let mut raw = BTreeMap::new();
        raw.insert("languages/seo-vi.po".to_owned(), po.to_vec());
        let validated = validate_and_collect_plugin_l10n(&raw).expect("valid po");
        let mo_map = compile_l10n_files_to_mo_map(L10nScope::Plugin, Some("seo"), &validated);
        let mo_bytes = mo_map
            .get(&(L10nScope::Plugin, "seo".to_owned(), "vi".to_owned()))
            .expect("compiled mo");
        let cat = opendash_core::l10n::parse_mo(mo_bytes).expect("parse mo");
        assert_eq!(cat.get_with_context(None, "Hello"), Some("Xin chao"));
    }
}
