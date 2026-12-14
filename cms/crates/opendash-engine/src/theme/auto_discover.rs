use super::*;
use opendash_core::{
    id::valid_snake_key,
    theme::{TemplateDiagnostic, ThemePatternFile, ThemePatternMeta, valid_theme_asset_path},
};

const IGNORED_DEV_DIRS: &[&str] = &[
    "node_modules",
    "src",
    "dist",
    "target",
    ".git",
    ".vscode",
    ".idea",
    ".next",
    ".nuxt",
    ".cache",
];

const PROTECTED_CONTRACT_PREFIXES: &[&str] = &[
    "assets/",
    "blocks/",
    "template-part/",
    "page-layouts/",
    "patterns/",
    "languages/",
    "icons/",
    "templates/",
    "commerce/",
];

const IGNORED_ROOT_BUILD_FILES: &[&str] = &[
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lockb",
    "bun.lock",
    "tsconfig.json",
    "jsconfig.json",
    ".ds_store",
    "thumbs.db",
];

const IGNORED_ROOT_BUILD_PREFIXES: &[&str] = &[
    "tailwind.config.",
    "postcss.config.",
    "vite.config.",
    "webpack.config.",
    "eslint.config.",
    "prettier.config.",
    "build",
];

const IGNORED_ROOT_EXTENSIONS: &[&str] = &[
    "mjs", "ts", "mts", "cts", "cjs", "sh", "py", "rb", "php", "yml", "yaml", "toml", "lock",
    "log", "map", "swp", "swo", "bak",
];

/// Returns `true` when `rel_path` is a developer/OS artifact that should be skipped silently
/// during theme scanning, ZIP ingestion, CLI packing, and backups.
///
/// SECURITY CALLER CONTRACT: Every filesystem walker MUST invoke
/// `ensure_no_reparse_or_symlink(&entry_path)` BEFORE calling `is_ignored_theme_entry`!
pub fn is_ignored_theme_entry(rel_path: &str, is_dir: bool) -> bool {
    let norm = rel_path.trim_matches('/');
    if norm.is_empty() {
        return false;
    }
    let name = norm.rsplit('/').next().unwrap_or(norm);
    let name_lower = name.to_ascii_lowercase();

    // Always ignore OS Finder / Explorer metadata files anywhere once symlink safety is verified.
    if !is_dir
        && matches!(
            name_lower.as_str(),
            ".ds_store" | "thumbs.db" | "desktop.ini"
        )
    {
        return true;
    }

    let top = norm.split('/').next().unwrap_or("");
    let in_contract_subdir = PROTECTED_CONTRACT_PREFIXES
        .iter()
        .any(|prefix| norm.starts_with(prefix));

    // Keep strict security validation inside protected contract subdirs (`assets/.hidden/`, etc.).
    if in_contract_subdir {
        return false;
    }

    // Any hidden dir/file at theme root or inside non-contract dirs (`.git`, `.gitignore`, `.env`, `.vscode`, etc.).
    if top.starts_with('.') || name.starts_with('.') {
        return true;
    }

    if is_dir && IGNORED_DEV_DIRS.contains(&top) {
        return true;
    }
    if IGNORED_DEV_DIRS.contains(&top) && norm.contains('/') {
        return true;
    }

    if is_dir || norm.contains('/') {
        return false;
    }

    if matches!(
        name_lower.as_str(),
        "readme.md" | "changelog.md" | "license" | "license.md" | "license.txt"
    ) || name_lower.ends_with(".md")
        || name_lower.ends_with(".txt")
    {
        return true;
    }
    if IGNORED_ROOT_BUILD_FILES.contains(&name_lower.as_str()) {
        return true;
    }
    if name_lower != "functions.js"
        && IGNORED_ROOT_BUILD_PREFIXES
            .iter()
            .any(|p| name_lower.starts_with(p))
        && (name_lower.ends_with(".js")
            || name_lower.ends_with(".mjs")
            || name_lower.ends_with(".cjs")
            || name_lower.ends_with(".ts"))
    {
        return true;
    }
    if let Some((_, ext)) = name_lower.rsplit_once('.')
        && IGNORED_ROOT_EXTENSIONS.contains(&ext)
    {
        return true;
    }
    false
}

pub fn parse_theme_plugin_template_path(path: &str) -> Option<(&str, &str)> {
    let rest = path.strip_prefix("templates/plugins/")?;
    let (plugin_id, rel) = rest.split_once('/')?;
    if opendash_core::id::validate_package_id(plugin_id).is_err()
        || rel.is_empty()
        || rel.starts_with('/')
        || !rel.ends_with(".html")
        || opendash_core::backup::validate_safe_relative_key(rel).is_err()
    {
        return None;
    }
    Some((plugin_id, rel))
}

/// Only file writers reserve these paths. Package validation and the legacy loader still read them.
pub fn is_legacy_commerce_layout(path: &str) -> bool {
    path.starts_with("templates/commerce/") && path.ends_with(".json")
}

pub fn validate_theme_write_path(path: &str) -> Result<(), ThemeValidationError> {
    if !is_legacy_commerce_layout(path) {
        return Ok(());
    }
    let message =
        "Legacy store layouts are read-only. Use an HTML override or CSS in a working copy.";
    Err(ThemeValidationError::from_diag(
        message,
        TemplateDiagnostic::new(path, "commerce_layout_read_only", message),
        V2ZipError::SourceDiagnostic(message.to_string()),
    ))
}

pub fn is_loader_template_path(path: &str) -> bool {
    is_legacy_commerce_layout(path)
        || (path.ends_with(".html")
            && matches!(
                path.split('/').next().unwrap_or(""),
                "partials" | "layouts" | "macros"
            ))
        || (path.ends_with(".html")
            && (path.starts_with("commerce/") || path.starts_with("templates/commerce/"))
            && opendash_core::backup::validate_safe_relative_key(path).is_ok())
        || super::block_files::is_block_helper_template_path(path)
        || parse_theme_plugin_template_path(path).is_some()
}

pub(crate) fn collect_loader_templates(
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<BTreeMap<String, String>, ThemeValidationError> {
    let mut out = BTreeMap::new();
    for (path, bytes) in files {
        if !is_loader_template_path(path) {
            continue;
        }
        let Ok(src) = std::str::from_utf8(bytes) else {
            return Err(bad_request_err(
                path,
                "invalid_utf8",
                "HTML template must be valid UTF-8.",
            ));
        };
        if let Some(key) = path
            .strip_prefix("templates/commerce/")
            .and_then(|s| s.strip_suffix(".json"))
        {
            let slug = key.split_once('/').map_or(key, |(_, k)| k);
            if let Err(msg) = opendash_core::builder::commerce_layout::parse(slug, bytes) {
                return Err(ThemeValidationError::from_diag(
                    msg.clone(),
                    TemplateDiagnostic::new(path, "commerce_layout", &msg),
                    V2ZipError::SourceDiagnostic(msg),
                ));
            }
            out.insert(path.clone(), src.to_owned());
            continue;
        }
        if let Err(mj_err) =
            minijinja::machinery::parse(src, path, minijinja::syntax::SyntaxConfig::default())
        {
            let diag = crate::dev_mode::diagnostic_from_minijinja(path, src, &mj_err);
            return Err(ThemeValidationError::from_diag(
                format!("{}: {}", path, diag.message),
                diag,
                V2ZipError::SourceDiagnostic(format!("{}: {}", path, mj_err)),
            ));
        }
        out.insert(path.clone(), src.to_owned());
    }
    Ok(out)
}

pub(crate) fn collect_pattern_files(
    files: &BTreeMap<String, Vec<u8>>,
    explicit_files: &BTreeSet<&str>,
) -> Result<
    (
        BTreeMap<String, ThemePatternMeta>,
        BTreeMap<String, BuilderDocument>,
    ),
    ThemeValidationError,
> {
    let mut meta_map = BTreeMap::new();
    let mut docs = BTreeMap::new();
    for (path, bytes) in files {
        let Some(stem) = path
            .strip_prefix("patterns/")
            .and_then(|s| s.strip_suffix(".json"))
        else {
            continue;
        };
        if stem.contains('/') {
            continue;
        }
        let is_explicit = explicit_files.contains(path.as_str());
        if !valid_snake_key(stem) && !is_explicit {
            return Err(bad_request_err(
                path,
                "invalid_pattern_name",
                "The patterns/<key>.json filename must use snake_case.",
            ));
        }
        let raw_text = std::str::from_utf8(bytes).map_err(|_| {
            bad_request_err(path, "invalid_utf8", "Theme v1 file must be valid UTF-8.")
        })?;
        match ThemePatternFile::from_json(bytes) {
            Ok((meta, doc)) => {
                if valid_snake_key(stem) {
                    meta_map.insert(stem.to_owned(), meta);
                }
                docs.insert(path.clone(), doc);
            }
            Err(opendash_core::builder::BuilderError::Json(err)) => {
                let diag = TemplateDiagnostic::from_serde_json_error(path, raw_text, &err);
                return Err(ThemeValidationError::from_diag(
                    "Invalid Theme Pattern JSON.",
                    diag,
                    V2ZipError::BadRequest("Invalid Theme Pattern JSON."),
                ));
            }
            Err(_) => {
                return Err(bad_request_err(
                    path,
                    "invalid_pattern",
                    "Invalid Theme Pattern JSON.",
                ));
            }
        }
    }
    Ok((meta_map, docs))
}

pub(crate) fn effective_assets_for_paths<'a>(
    declared: &'a [String],
    paths: impl Iterator<Item = &'a String>,
) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for item in declared {
        if seen.insert(item.clone()) {
            out.push(item.clone());
        }
    }
    for path in paths {
        if path.starts_with("assets/") && valid_theme_asset_path(path) && seen.insert(path.clone())
        {
            out.push(path.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_theme_entry_skips_dev_files_but_never_shields_invalid_assets() {
        assert!(is_ignored_theme_entry(".DS_Store", false));
        assert!(is_ignored_theme_entry("assets/.DS_Store", false));
        assert!(is_ignored_theme_entry(".git", true));
        assert!(is_ignored_theme_entry(".git/HEAD", false));
        assert!(is_ignored_theme_entry("node_modules", true));
        assert!(is_ignored_theme_entry("node_modules/pkg/index.js", false));
        assert!(is_ignored_theme_entry(".env", false));
        assert!(is_ignored_theme_entry("package.json", false));
        assert!(is_ignored_theme_entry("build_tailwind.mjs", false));
        assert!(is_ignored_theme_entry("README.md", false));

        assert!(!is_ignored_theme_entry("theme.json", false));
        assert!(!is_ignored_theme_entry("functions.js", false));
        assert!(!is_ignored_theme_entry("index.html", false));
        assert!(!is_ignored_theme_entry("assets/README.md", false));
        assert!(!is_ignored_theme_entry("assets/.private/hidden.png", false));
        assert!(!is_ignored_theme_entry("assets/.hidden", true));
        assert!(!is_ignored_theme_entry("assets/style.css", false));
    }
}
