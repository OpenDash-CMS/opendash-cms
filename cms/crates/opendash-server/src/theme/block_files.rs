//! Helpers for custom block directory files (`blocks/<slug>/`) and block loader filtering.

use std::collections::{BTreeMap, BTreeSet};

use opendash_core::id::valid_kebab_segment_with_limit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockLeafKind<'a> {
    BlockJson,
    RenderHtml,
    HelperHtml(&'a str),
}

pub(crate) fn is_valid_block_helper_html(leaf: &str) -> bool {
    let Some(stem) = leaf.strip_suffix(".html") else {
        return false;
    };
    !stem.is_empty()
        && leaf != "render.html"
        && !stem.starts_with('.')
        && !leaf.contains('/')
        && stem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

pub(crate) fn parse_block_leaf_path<'a>(
    rel_path: &'a str,
    max_slug_len: usize,
) -> Option<(&'a str, BlockLeafKind<'a>)> {
    let rest = rel_path.strip_prefix("blocks/")?;
    let (slug, leaf) = rest.split_once('/')?;
    if !valid_kebab_segment_with_limit(slug, max_slug_len) {
        return None;
    }
    if leaf == "block.json" {
        Some((slug, BlockLeafKind::BlockJson))
    } else if leaf == "render.html" {
        Some((slug, BlockLeafKind::RenderHtml))
    } else if is_valid_block_helper_html(leaf) {
        Some((slug, BlockLeafKind::HelperHtml(leaf)))
    } else {
        None
    }
}

pub(crate) fn is_block_helper_template_path(rel_path: &str) -> bool {
    matches!(
        parse_block_leaf_path(rel_path, 64),
        Some((_, BlockLeafKind::HelperHtml(_)))
    )
}

/// Filters a theme loader map down to safe reusable templates for custom theme blocks
/// (`partials/*`, `layouts/*`, `macros/*`, and `blocks/*/*.html` helpers), excluding
/// root route templates and `templates/plugins/*`.
pub(crate) fn filter_block_loader_templates(
    loader_templates: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    loader_templates
        .iter()
        .filter(|(path, _)| {
            is_block_helper_template_path(path)
                || (path.ends_with(".html")
                    && matches!(
                        path.split('/').next().unwrap_or(""),
                        "partials" | "layouts" | "macros"
                    ))
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Removes half-authored `blocks/<slug>/` entries missing either `block.json` or `render.html`
/// so helper `.html` files in incomplete blocks never break live disk sync.
pub(crate) fn retain_complete_block_entries<V>(files: &mut BTreeMap<String, V>) {
    let mut has_json = BTreeSet::new();
    let mut has_html = BTreeSet::new();
    for path in files.keys() {
        if let Some((slug, kind)) = parse_block_leaf_path(path, 64) {
            match kind {
                BlockLeafKind::BlockJson => {
                    has_json.insert(slug.to_owned());
                }
                BlockLeafKind::RenderHtml => {
                    has_html.insert(slug.to_owned());
                }
                BlockLeafKind::HelperHtml(_) => {}
            }
        }
    }
    let incomplete: BTreeSet<String> = has_json.symmetric_difference(&has_html).cloned().collect();
    if !incomplete.is_empty() {
        files.retain(|path, _| {
            path.strip_prefix("blocks/")
                .and_then(|r| r.split_once('/'))
                .is_none_or(|(slug, _)| !incomplete.contains(slug))
        });
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PackageBlockOptions {
    pub max_blocks: usize,
    pub max_owner_len: usize,
    pub trusted_theme: bool,
}

impl PackageBlockOptions {
    pub(crate) const fn for_theme() -> Self {
        Self {
            max_blocks: super::package_limits::MAX_THEME_BLOCKS,
            max_owner_len: 64,
            trusted_theme: true,
        }
    }

    pub(crate) const fn for_plugin() -> Self {
        Self {
            max_blocks: super::package_limits::MAX_PLUGIN_BLOCKS,
            max_owner_len: 32,
            trusted_theme: false,
        }
    }
}
