//! Validation and MO compilation helpers for plugin `languages/` packs.

use std::collections::BTreeMap;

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
            opendash_core::l10n::parse_mo(bytes).map_err(|_| "Invalid .mo file in languages/.")?;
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
