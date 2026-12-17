use super::*;
use crate::builder::{
    BUILDER_SCHEMA_VERSION, BlockNode, BuilderDocument, BuilderError, MAX_BUILDER_JSON_BYTES,
};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePatternMeta {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub preview_asset: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawThemePatternFile {
    schema_version: u32,
    #[serde(default)]
    blocks: Vec<BlockNode>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    preview_asset: Option<String>,
}

/// Decodes a pattern JSON file (`patterns/<key>.json`) with optional pattern metadata
/// (`title`, `category`, `description`, `preview_asset`), keeping `BuilderDocument` strictly
/// `#[serde(deny_unknown_fields)]` everywhere else.
pub struct ThemePatternFile;

impl ThemePatternFile {
    pub fn from_json(bytes: &[u8]) -> Result<(ThemePatternMeta, BuilderDocument), BuilderError> {
        if bytes.len() > MAX_BUILDER_JSON_BYTES {
            return Err(BuilderError::Invalid("Builder JSON exceeds 8 MiB"));
        }
        match serde_json::from_slice::<RawThemePatternFile>(bytes) {
            Ok(raw) => {
                if raw.schema_version != BUILDER_SCHEMA_VERSION {
                    return Err(BuilderError::Invalid(
                        "Builder AST tiền-V1 (cấu trúc sections cũ hoặc schema_version != 1) không được hỗ trợ ở Clean-Slate V1.",
                    ));
                }
                let meta = ThemePatternMeta {
                    title: raw.title,
                    category: raw.category,
                    description: raw.description,
                    preview_asset: raw.preview_asset,
                };
                let doc = BuilderDocument {
                    schema_version: raw.schema_version,
                    blocks: raw.blocks,
                };
                Ok((meta, doc))
            }
            Err(err) => {
                if let Ok(Value::Object(obj)) = serde_json::from_slice::<Value>(bytes)
                    && (obj.contains_key("sections")
                        || obj
                            .get("schema_version")
                            .and_then(Value::as_u64)
                            .is_some_and(|v| v != u64::from(BUILDER_SCHEMA_VERSION)))
                {
                    return Err(BuilderError::Invalid(
                        "Builder AST tiền-V1 (cấu trúc sections cũ hoặc schema_version != 1) không được hỗ trợ ở Clean-Slate V1.",
                    ));
                }
                Err(BuilderError::Json(err))
            }
        }
    }
}

pub fn humanize_key_label(key: &str) -> String {
    let words: Vec<String> = key
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        "Untitled".to_owned()
    } else {
        words.join(" ")
    }
}

fn root_decl(kind: TemplateCandidateKind, file: &str) -> ThemeTemplateDecl {
    ThemeTemplateDecl {
        kind,
        content_type: None,
        taxonomy: None,
        selector_slug: None,
        custom_key: None,
        label: None,
        allowed_types: Vec::new(),
        file: file.to_owned(),
    }
}

/// Maps root HTML filenames (`index.html`, `single-<type>.html`, `single-<type>--<slug>.html`,
/// `page-<slug>.html`, `archive-<type>.html`, `taxonomy-<tax>.html`, etc.) to `ThemeTemplateDecl`.
/// Excludes `header.html` / `footer.html` and unrecognized filenames.
pub fn parse_root_template_filename(file: &str) -> Option<ThemeTemplateDecl> {
    if file.contains('/') || !valid_root_html(file) {
        return None;
    }
    if matches!(file, "header.html" | "footer.html") {
        return None;
    }
    let stem = file.strip_suffix(".html")?;
    match stem {
        "index" => Some(root_decl(TemplateCandidateKind::Index, file)),
        "single" => Some(root_decl(TemplateCandidateKind::Single, file)),
        "archive" => Some(root_decl(TemplateCandidateKind::Archive, file)),
        "page" => Some(root_decl(TemplateCandidateKind::Page, file)),
        "singular" => Some(root_decl(TemplateCandidateKind::Singular, file)),
        "search" => Some(root_decl(TemplateCandidateKind::Search, file)),
        "404" => Some(root_decl(TemplateCandidateKind::NotFound, file)),
        "taxonomy" => Some(root_decl(TemplateCandidateKind::Taxonomy, file)),
        _ => {
            if let Some(rest) = stem.strip_prefix("single-") {
                if let Some((ty, slug)) = rest.split_once("--") {
                    if valid_snake_key(ty) && valid_kebab_segment_with_limit(slug, 64) {
                        let mut decl = root_decl(TemplateCandidateKind::Single, file);
                        decl.content_type = Some(ty.to_owned());
                        decl.selector_slug = Some(slug.to_owned());
                        return Some(decl);
                    }
                } else if valid_snake_key(rest) {
                    let mut decl = root_decl(TemplateCandidateKind::Single, file);
                    decl.content_type = Some(rest.to_owned());
                    return Some(decl);
                }
                return None;
            }
            if let Some(ty) = stem.strip_prefix("archive-") {
                if valid_snake_key(ty) {
                    let mut decl = root_decl(TemplateCandidateKind::Archive, file);
                    decl.content_type = Some(ty.to_owned());
                    return Some(decl);
                }
                return None;
            }
            if let Some(slug) = stem.strip_prefix("page-") {
                if valid_kebab_segment_with_limit(slug, 64) {
                    let mut decl = root_decl(TemplateCandidateKind::Single, file);
                    decl.content_type = Some("page".to_owned());
                    decl.selector_slug = Some(slug.to_owned());
                    return Some(decl);
                }
                return None;
            }
            if let Some(rest) = stem.strip_prefix("taxonomy-") {
                if let Some((tax, slug)) = rest.split_once("--") {
                    if valid_snake_key(tax) && valid_kebab_segment_with_limit(slug, 64) {
                        let mut decl = root_decl(TemplateCandidateKind::Taxonomy, file);
                        decl.taxonomy = Some(tax.to_owned());
                        decl.selector_slug = Some(slug.to_owned());
                        return Some(decl);
                    }
                } else if valid_snake_key(rest) {
                    let mut decl = root_decl(TemplateCandidateKind::Taxonomy, file);
                    decl.taxonomy = Some(rest.to_owned());
                    return Some(decl);
                }
                return None;
            }
            None
        }
    }
}

/// Pure-Rust convention-over-configuration resolver merging explicit declarations in `theme.json`
/// with root templates, parts, page layouts, patterns, and assets found in `file_paths`.
pub fn resolve_effective_manifest(
    manifest: &ThemeManifest,
    file_paths: &BTreeSet<String>,
    pattern_meta: &BTreeMap<String, ThemePatternMeta>,
) -> Result<ThemeManifest, &'static str> {
    manifest.validate_structural()?;
    if !file_paths.is_empty()
        && manifest
            .assets
            .iter()
            .any(|asset| !file_paths.contains(asset.as_str()))
    {
        return Err("Theme manifest declares an asset missing from package files");
    }

    let mut resolved = manifest.clone();

    let mut explicit_tpl_keys = BTreeSet::new();
    let mut explicit_tpl_files = BTreeSet::new();
    for tpl in &manifest.templates {
        explicit_tpl_keys.insert(tpl.canonical_key()?);
        explicit_tpl_files.insert(tpl.file.as_str());
    }

    let explicit_part_keys: BTreeSet<&str> = manifest.parts.keys().map(String::as_str).collect();
    let explicit_part_files: BTreeSet<&str> = manifest.parts.values().map(String::as_str).collect();

    let explicit_layout_keys: BTreeSet<&str> = manifest
        .page_layouts
        .iter()
        .map(|l| l.key.as_str())
        .collect();
    let explicit_layout_files: BTreeSet<&str> = manifest
        .page_layouts
        .iter()
        .map(|l| l.file.as_str())
        .collect();

    let explicit_pattern_keys: BTreeSet<&str> =
        manifest.patterns.iter().map(|p| p.key.as_str()).collect();
    let explicit_pattern_files: BTreeSet<&str> =
        manifest.patterns.iter().map(|p| p.file.as_str()).collect();

    let mut explicit_assets: BTreeSet<String> = manifest.assets.iter().cloned().collect();
    let mut auto_templates: BTreeMap<String, ThemeTemplateDecl> = BTreeMap::new();
    let mut auto_layout_keys: BTreeMap<String, &str> = BTreeMap::new();

    for path in file_paths {
        if !path.contains('/') && path.ends_with(".html") {
            if explicit_tpl_files.contains(path.as_str()) {
                continue;
            }
            if let Some(decl) = parse_root_template_filename(path) {
                let ckey = decl.canonical_key()?;
                if explicit_tpl_keys.contains(&ckey) {
                    continue;
                }
                if auto_templates.contains_key(&ckey) {
                    return Err(
                        "duplicate_template_target: Two template files resolve to the same canonical target.",
                    );
                }
                auto_templates.insert(ckey, decl);
            }
        } else if let Some(stem) = path
            .strip_prefix("template-part/")
            .and_then(|s| s.strip_suffix(".html"))
            && !stem.contains('/')
            && valid_kebab_segment_with_limit(stem, 64)
            && !explicit_part_keys.contains(stem)
            && !explicit_part_files.contains(path.as_str())
        {
            resolved.parts.insert(stem.to_owned(), path.clone());
        } else if let Some(stem) = path
            .strip_prefix("page-layouts/")
            .and_then(|s| s.strip_suffix(".html"))
            && !stem.contains('/')
            && valid_subdir_file(path, "page-layouts/", ".html")
        {
            let key = stem.replace('-', "_");
            if !valid_snake_key(&key) {
                continue;
            }
            if let Some(prev) = auto_layout_keys.insert(key.clone(), path.as_str())
                && prev != path.as_str()
                && !explicit_layout_keys.contains(key.as_str())
            {
                return Err("Duplicate page layout key after hyphen-to-underscore normalization");
            }
            if !explicit_layout_keys.contains(key.as_str())
                && !explicit_layout_files.contains(path.as_str())
            {
                resolved.page_layouts.push(PageLayoutDecl {
                    label: humanize_key_label(&key),
                    key,
                    file: path.clone(),
                    chrome: PageLayoutChrome::Default,
                });
            }
        } else if let Some(key) = path
            .strip_prefix("patterns/")
            .and_then(|s| s.strip_suffix(".json"))
            && !key.contains('/')
            && valid_subdir_file(path, "patterns/", ".json")
            && valid_snake_key(key)
            && !explicit_pattern_keys.contains(key)
            && !explicit_pattern_files.contains(path.as_str())
        {
            let meta = pattern_meta.get(key);
            let title = meta
                .and_then(|m| m.title.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| humanize_key_label(key));
            let category = meta
                .and_then(|m| m.category.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| "general".to_owned());
            let description = meta.and_then(|m| m.description.clone());
            let preview_asset = meta.and_then(|m| m.preview_asset.clone());
            resolved.patterns.push(ThemePatternDecl {
                key: key.to_owned(),
                title,
                category,
                description,
                preview_asset,
                file: path.clone(),
            });
        } else if path.starts_with("assets/")
            && valid_theme_asset_path(path)
            && explicit_assets.insert(path.clone())
        {
            resolved.assets.push(path.clone());
        }
    }

    resolved.templates.extend(auto_templates.into_values());
    resolved.validate_resolved()?;
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_manifest() -> ThemeManifest {
        serde_json::from_value(serde_json::json!({
            "manifest_version": 1,
            "theme_id": "minimal-club",
            "name": "Minimal Club",
            "version": "1.0.0",
            "screenshot": "assets/screenshot.png",
            "part_formats": { "hero-block": "html" },
            "part_editor": {
                "hero-block": {
                    "label": "Hero Block",
                    "preview_target": "single:type:page:slug:about"
                }
            }
        }))
        .unwrap()
    }

    #[test]
    fn auto_discovery_resolves_root_templates_layouts_patterns_and_assets() {
        let raw = minimal_manifest();
        raw.validate_structural().unwrap();
        assert!(raw.validate().is_err());

        let files = BTreeSet::from([
            "theme.json".to_owned(),
            "index.html".to_owned(),
            "single.html".to_owned(),
            "single-tour.html".to_owned(),
            "single-tour--ha-giang.html".to_owned(),
            "archive-tour.html".to_owned(),
            "page-about.html".to_owned(),
            "404.html".to_owned(),
            "search.html".to_owned(),
            "taxonomy-region--north.html".to_owned(),
            "header.html".to_owned(),
            "unlisted.html".to_owned(),
            "template-part/header.html".to_owned(),
            "template-part/hero-block.html".to_owned(),
            "page-layouts/full-width.html".to_owned(),
            "patterns/club_hero.json".to_owned(),
            "assets/style.css".to_owned(),
            "assets/screenshot.png".to_owned(),
        ]);
        let mut pmeta = BTreeMap::new();
        pmeta.insert(
            "club_hero".to_owned(),
            ThemePatternMeta {
                title: Some("Club Hero".to_owned()),
                category: Some("banner".to_owned()),
                ..Default::default()
            },
        );
        let eff = resolve_effective_manifest(&raw, &files, &pmeta).unwrap();
        let tpl_keys: BTreeSet<String> = eff
            .templates
            .iter()
            .map(|t| t.canonical_key().unwrap())
            .collect();
        assert!(tpl_keys.contains("index"));
        assert!(tpl_keys.contains("single:type:tour"));
        assert!(tpl_keys.contains("single:type:tour:slug:ha-giang"));
        assert!(tpl_keys.contains("archive:type:tour"));
        assert!(tpl_keys.contains("single:type:page:slug:about"));
        assert!(tpl_keys.contains("not_found"));
        assert!(tpl_keys.contains("taxonomy:key:region:slug:north"));
        assert_eq!(eff.templates.iter().find(|t| t.file == "header.html"), None);
        assert_eq!(
            eff.templates.iter().find(|t| t.file == "unlisted.html"),
            None
        );
        assert_eq!(eff.page_layouts[0].key, "full_width");
        assert_eq!(eff.page_layouts[0].label, "Full Width");
        assert_eq!(eff.patterns[0].title, "Club Hero");
        assert_eq!(eff.assets.len(), 2);
    }

    #[test]
    fn duplicate_page_slug_vs_single_page_slug_fails_unless_explicit() {
        let mut raw: ThemeManifest = serde_json::from_value(serde_json::json!({
            "manifest_version": 1, "theme_id": "dup-test", "name": "Dup", "version": "1.0.0"
        }))
        .unwrap();
        let files = BTreeSet::from([
            "page-about.html".to_owned(),
            "single-page--about.html".to_owned(),
        ]);
        assert!(resolve_effective_manifest(&raw, &files, &BTreeMap::new()).is_err());

        raw.templates
            .push(root_decl(TemplateCandidateKind::Single, "page-about.html"));
        raw.templates[0].content_type = Some("page".to_owned());
        raw.templates[0].selector_slug = Some("about".to_owned());
        assert!(resolve_effective_manifest(&raw, &files, &BTreeMap::new()).is_ok());
    }

    #[test]
    fn pattern_file_strips_metadata_but_rejects_unknown_fields() {
        let valid = br#"{"schema_version":1,"title":"Hero","category":"banner","blocks":[]}"#;
        let (meta, doc) = ThemePatternFile::from_json(valid).unwrap();
        assert_eq!(meta.title.as_deref(), Some("Hero"));
        assert_eq!(doc.blocks.len(), 0);

        let unknown = br#"{"schema_version":1,"unknown_key":true,"blocks":[]}"#;
        assert!(ThemePatternFile::from_json(unknown).is_err());

        let legacy = br#"{"sections":[]}"#;
        assert!(ThemePatternFile::from_json(legacy).is_err());
    }

    #[test]
    fn missing_declared_asset_is_rejected_and_partial_assets_discover_siblings() {
        let mut raw = minimal_manifest();
        let files = BTreeSet::from([
            "theme.json".to_owned(),
            "index.html".to_owned(),
            "page-about.html".to_owned(),
            "template-part/hero-block.html".to_owned(),
            "assets/screenshot.png".to_owned(),
            "assets/style.css".to_owned(),
            "assets/site.js".to_owned(),
        ]);
        raw.assets = vec!["assets/screenshot.png".to_owned()];
        let eff = resolve_effective_manifest(&raw, &files, &BTreeMap::new()).unwrap();
        assert_eq!(
            eff.assets,
            vec![
                "assets/screenshot.png",
                "assets/site.js",
                "assets/style.css",
            ]
        );
        assert!(eff.validate().is_ok());

        raw.assets.push("assets/missing.css".to_owned());
        assert!(resolve_effective_manifest(&raw, &files, &BTreeMap::new()).is_err());
    }
}
