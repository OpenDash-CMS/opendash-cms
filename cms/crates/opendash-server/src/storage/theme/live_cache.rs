//! Live-editable folder theme cache, structural fingerprint scanner, and manifest/block resolution.

use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, RwLock},
    time::Duration,
};

use opendash_core::{
    block_schema::BlockSchema,
    l10n::{Catalog, canonicalize_locale_code, parse_mo, parse_po},
    theme::ThemeManifest,
};
use sqlx::SqliteConnection;

pub(crate) use super::live_fingerprint::compute_theme_dir_fingerprint;
use super::*;
use crate::error::{ApiError, ApiResult};

const LIVE_THEME_CACHE_MAX_ENTRIES: usize = 8;
const DB_THEMES_ROOT_MAX_ENTRIES: usize = 64;

#[derive(Clone, Debug)]
pub(crate) struct LiveThemeBundle {
    pub theme_id: String,
    pub slug: String,
    pub manifest: ThemeManifest,
    pub raw_manifest_json: String,
    pub resolved_manifest_json: String,
    pub templates: BTreeMap<String, String>,
    pub parts: BTreeMap<String, String>,
    pub page_layouts: BTreeMap<String, String>,
    pub loader_templates: BTreeMap<String, String>,
    pub l10n_catalogs: BTreeMap<String, Arc<Catalog>>,
    pub effective_assets: Vec<String>,
    pub custom_icons: BTreeMap<String, opendash_core::icons::CustomThemeIcon>,
    pub blocks: Vec<(BlockSchema, String)>,
    pub functions_js: Option<Vec<u8>>,
    pub fingerprint: String,
    pub compiled_digest: String,
    pub content_digest: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ResolvedActiveManifest {
    pub theme_id: String,
    pub manifest: ThemeManifest,
    pub resolved_manifest_json: String,
}

struct CacheState {
    entries: BTreeMap<(PathBuf, String), CachedThemeSlot>,
    lru: VecDeque<(PathBuf, String)>,
}

struct CachedThemeSlot {
    fingerprint: String,
    bundle: Arc<LiveThemeBundle>,
}

impl Default for CacheState {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            lru: VecDeque::new(),
        }
    }
}

fn live_cache() -> &'static RwLock<CacheState> {
    static CACHE: OnceLock<RwLock<CacheState>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(CacheState::default()))
}

fn db_themes_roots() -> &'static RwLock<BTreeMap<PathBuf, PathBuf>> {
    static ROOTS: OnceLock<RwLock<BTreeMap<PathBuf, PathBuf>>> = OnceLock::new();
    ROOTS.get_or_init(|| RwLock::new(BTreeMap::new()))
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(in crate::storage) fn record_db_themes_root(db_file: Option<&Path>, themes_root: &Path) {
    let Some(db_file) = db_file else {
        return;
    };
    if db_file.as_os_str().is_empty() || db_file == Path::new(":memory:") {
        return;
    }
    let key = canonical_or_raw(db_file);
    let val = canonical_or_raw(themes_root);
    let mut map = db_themes_roots().write().unwrap_or_else(|e| e.into_inner());
    if map.len() >= DB_THEMES_ROOT_MAX_ENTRIES && !map.contains_key(&key) {
        map.clear();
    }
    map.insert(key, val);
}

pub(in crate::storage) async fn note_themes_root_in_conn(
    conn: &mut SqliteConnection,
    themes_root: &Path,
) {
    if let Ok(rows) = sqlx::query_as::<_, (i64, String, String)>("PRAGMA database_list")
        .fetch_all(&mut *conn)
        .await
        && let Some((_, _, file)) = rows.into_iter().find(|(_, name, _)| name == "main")
    {
        record_db_themes_root(Some(Path::new(&file)), themes_root);
    }
}

pub(crate) async fn infer_themes_root_from_conn(conn: &mut SqliteConnection) -> Option<PathBuf> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as("PRAGMA database_list")
        .fetch_all(&mut *conn)
        .await
        .ok()?;
    let file = rows
        .into_iter()
        .find(|(_, name, _)| name == "main")
        .map(|(_, _, f)| f)
        .filter(|f| !f.is_empty() && f != ":memory:")?;
    let db_path = canonical_or_raw(Path::new(&file));
    if let Some(found) = db_themes_roots()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&db_path)
        .cloned()
    {
        return Some(found);
    }
    let db_dir = db_path.parent()?;
    if db_dir.file_name().and_then(|s| s.to_str()) == Some("database")
        && let Some(site_root) = db_dir.parent()
    {
        let candidate = site_root.join("themes");
        if candidate.is_dir() {
            return Some(canonical_or_raw(&candidate));
        }
    }
    let sibling = db_dir.join("themes");
    sibling.is_dir().then(|| canonical_or_raw(&sibling))
}

pub(crate) fn invalidate_live_theme_cache(themes_root: Option<&Path>, slug: Option<&str>) {
    let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
    match (themes_root, slug) {
        (None, None) => {
            guard.entries.clear();
            guard.lru.clear();
        }
        (Some(root), Some(s)) => {
            let key = (canonical_or_raw(root), s.to_owned());
            guard.entries.remove(&key);
            guard.lru.retain(|k| k != &key);
        }
        (Some(root), None) => {
            let canon = canonical_or_raw(root);
            guard.entries.retain(|(r, _), _| r != &canon);
            guard.lru.retain(|(r, _)| r != &canon);
        }
        (None, Some(s)) => {
            guard.entries.retain(|(_, k_slug), _| k_slug != s);
            guard.lru.retain(|(_, k_slug)| k_slug != s);
        }
    }
}

#[derive(Debug)]
enum LiveBundleBuildError {
    ThemeIdMismatch(String),
    Validation(String),
}

fn strip_incomplete_blocks(files: &mut BTreeMap<String, Vec<u8>>) {
    let mut has_json = std::collections::BTreeSet::new();
    let mut has_html = std::collections::BTreeSet::new();
    for path in files.keys() {
        if let Some(rest) = path.strip_prefix("blocks/")
            && let Some((slug, leaf)) = rest.split_once('/')
        {
            if leaf == "block.json" {
                has_json.insert(slug.to_owned());
            } else if leaf == "render.html" {
                has_html.insert(slug.to_owned());
            }
        }
    }
    let incomplete: std::collections::BTreeSet<String> = has_json
        .symmetric_difference(&has_html)
        .cloned()
        .collect();
    if !incomplete.is_empty() {
        files.retain(|path, _| {
            let Some(rest) = path.strip_prefix("blocks/") else {
                return true;
            };
            let Some((slug, _)) = rest.split_once('/') else {
                return true;
            };
            !incomplete.contains(slug)
        });
    }
}

fn build_live_bundle_from_disk(
    theme_dir: &Path,
    slug: &str,
    expected_theme_id: &str,
    fingerprint: String,
) -> Result<LiveThemeBundle, LiveBundleBuildError> {
    let mut files =
        crate::theme::load_theme_files_from_dir(theme_dir).map_err(LiveBundleBuildError::Validation)?;
    if let Some(raw_bytes) = files.get("theme.json")
        && let Ok(raw_val) = serde_json::from_slice::<serde_json::Value>(raw_bytes)
        && let Some(disk_id) = raw_val.get("theme_id").and_then(|v| v.as_str())
        && disk_id != expected_theme_id
    {
        return Err(LiveBundleBuildError::ThemeIdMismatch(format!(
            "Theme ID trong theme.json ('{disk_id}') không khớp gói đang cài ('{expected_theme_id}').",
        )));
    }
    strip_incomplete_blocks(&mut files);
    let pkg = crate::theme::validate_theme_files_detailed(files)
        .map_err(|e| LiveBundleBuildError::Validation(e.summary))?;
    if pkg.manifest.theme_id != expected_theme_id {
        return Err(LiveBundleBuildError::ThemeIdMismatch(format!(
            "Theme ID trong theme.json ('{}') không khớp gói đang cài ('{expected_theme_id}').",
            pkg.manifest.theme_id
        )));
    }
    let str_file = |rel: &str| -> Result<String, LiveBundleBuildError> {
        let bytes = pkg
            .files
            .get(rel)
            .ok_or_else(|| LiveBundleBuildError::Validation(format!("Thiếu tệp '{rel}' trong theme.")))?;
        String::from_utf8(bytes.clone())
            .map_err(|_| LiveBundleBuildError::Validation(format!("Tệp '{rel}' không phải UTF-8 hợp lệ.")))
    };
    let mut templates = BTreeMap::new();
    for decl in &pkg.manifest.templates {
        let key = decl
            .canonical_key()
            .map_err(|msg| LiveBundleBuildError::Validation(msg.to_owned()))?;
        templates.insert(key, str_file(&decl.file)?);
    }
    let mut parts = BTreeMap::new();
    for (k, file) in &pkg.manifest.parts {
        parts.insert(k.clone(), str_file(file)?);
    }
    let mut page_layouts = BTreeMap::new();
    for layout in &pkg.manifest.page_layouts {
        page_layouts.insert(layout.key.clone(), str_file(&layout.file)?);
    }
    let mut l10n_catalogs = BTreeMap::new();
    let domain = pkg
        .manifest
        .text_domain
        .as_deref()
        .unwrap_or(&pkg.manifest.theme_id);
    for (rel_path, bytes) in &pkg.files {
        if let Some(rest) = rel_path.strip_prefix("languages/") {
            if let Some(stem) = rest.strip_suffix(".mo")
                && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
                && let Ok(canon) = canonicalize_locale_code(raw_loc)
                && let Ok(cat) = parse_mo(bytes)
            {
                l10n_catalogs.insert(canon, Arc::new(cat));
            } else if let Some(stem) = rest.strip_suffix(".po")
                && let Some(raw_loc) = stem.strip_prefix(&format!("{domain}-"))
                && let Ok(canon) = canonicalize_locale_code(raw_loc)
                && !l10n_catalogs.contains_key(&canon)
                && let Ok(text) = std::str::from_utf8(bytes)
                && let Ok(cat) = parse_po(text)
            {
                l10n_catalogs.insert(canon, Arc::new(cat));
            }
        }
    }
    let mut custom_icons = BTreeMap::new();
    for (rel_path, bytes) in &pkg.files {
        if let Some(icon_file) = rel_path.strip_prefix("icons/")
            && let Some(icon_name) = icon_file.strip_suffix(".svg")
            && let Ok(raw_svg) = std::str::from_utf8(bytes)
            && let Ok(sanitized) = opendash_core::icons::sanitize_custom_svg_icon(icon_name, raw_svg)
        {
            custom_icons.insert(sanitized.name.clone(), sanitized);
        }
    }
    let blocks = crate::theme::collect_package_blocks(&pkg.files, &pkg.manifest.theme_id)
        .map_err(|msg| LiveBundleBuildError::Validation(msg.to_owned()))?;
    let functions_js = pkg.files.get("functions.js").cloned();
    let effective_assets = pkg.manifest.assets.clone();
    let resolved_manifest_json = serde_json::to_string(&pkg.manifest)
        .map_err(|e| LiveBundleBuildError::Validation(e.to_string()))?;
    let (content_digest, _) = compute_canonical_file_map_digest(&pkg.files);

    Ok(LiveThemeBundle {
        theme_id: pkg.manifest.theme_id.clone(),
        slug: slug.to_owned(),
        manifest: pkg.manifest,
        raw_manifest_json: pkg.manifest_json,
        resolved_manifest_json,
        templates,
        parts,
        page_layouts,
        loader_templates: pkg.loader_templates,
        l10n_catalogs,
        effective_assets,
        custom_icons,
        blocks,
        functions_js,
        compiled_digest: fingerprint.clone(),
        fingerprint,
        content_digest,
    })
}

pub(crate) fn load_live_folder_theme_cached(
    themes_root: &Path,
    slug: &str,
    expected_theme_id: &str,
) -> ApiResult<Option<Arc<LiveThemeBundle>>> {
    if !valid_folder_slug(slug) {
        return Ok(None);
    }
    let theme_dir = themes_root.join(slug);
    if !theme_dir.is_dir() {
        return Ok(None);
    }
    let key = (canonical_or_raw(themes_root), slug.to_owned());
    let fp = compute_theme_dir_fingerprint(&theme_dir)?;

    let prev_fp = {
        let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = guard.entries.get(&key).filter(|s| {
            s.fingerprint == fp && s.bundle.theme_id == expected_theme_id
        }) {
            let bundle = slot.bundle.clone();
            guard.lru.retain(|k| k != &key);
            guard.lru.push_back(key);
            return Ok(Some(bundle));
        }
        guard.entries.get(&key).map(|s| s.fingerprint.clone())
    };

    let built = match build_live_bundle_from_disk(&theme_dir, slug, expected_theme_id, fp.clone()) {
        Ok(b) => Ok(b),
        Err(LiveBundleBuildError::ThemeIdMismatch(msg)) => {
            Err(LiveBundleBuildError::ThemeIdMismatch(msg))
        }
        Err(first_err) => {
            std::thread::sleep(Duration::from_millis(20));
            let fp2 = compute_theme_dir_fingerprint(&theme_dir).unwrap_or_else(|_| fp.clone());
            build_live_bundle_from_disk(&theme_dir, slug, expected_theme_id, fp2)
                .map_err(|err| match err {
                    LiveBundleBuildError::ThemeIdMismatch(m) => {
                        LiveBundleBuildError::ThemeIdMismatch(m)
                    }
                    LiveBundleBuildError::Validation(_) => first_err,
                })
        }
    };

    match built {
        Ok(bundle) => {
            let fp_saved = bundle.fingerprint.clone();
            let changed_from_prev = prev_fp
                .as_deref()
                .is_some_and(|old| old != fp_saved.as_str());
            let arc = Arc::new(bundle);
            {
                let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
                guard.entries.insert(
                    key.clone(),
                    CachedThemeSlot {
                        fingerprint: fp_saved,
                        bundle: arc.clone(),
                    },
                );
                guard.lru.retain(|k| k != &key);
                guard.lru.push_back(key);
                while guard.lru.len() > LIVE_THEME_CACHE_MAX_ENTRIES {
                    if let Some(evict) = guard.lru.pop_front() {
                        guard.entries.remove(&evict);
                    }
                }
            }
            if changed_from_prev {
                crate::page::BlockTemplateCache::global().clear();
                crate::template_sec::ThemeCompositionCache::global().clear();
                crate::cache::SiteCacheEpoch::global().bump();
            }
            Ok(Some(arc))
        }
        Err(LiveBundleBuildError::ThemeIdMismatch(msg)) => Err(ApiError::conflict(msg)),
        Err(LiveBundleBuildError::Validation(err_msg)) => {
            if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
                && dev.is_dev_enabled()
            {
                dev.set_last_error(Some(opendash_core::theme::TemplateDiagnostic::new(
                    format!("themes/{slug}/theme.json"),
                    "live_theme_error",
                    err_msg.clone(),
                )));
                return Err(ApiError::internal(err_msg));
            }
            // Production: fall back to last-known-good cached entry for this slug/theme_id.
            let guard = live_cache().read().unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = guard.entries.get(&key).filter(|s| s.bundle.theme_id == expected_theme_id) {
                eprintln!("[opendash] Live folder theme '{slug}' validation error; serving last-known-good cache: {err_msg}");
                return Ok(Some(prev.bundle.clone()));
            }
            Ok(None)
        }
    }
}

pub(crate) async fn active_folder_slug_for_revision(
    conn: &mut SqliteConnection,
    revision_id: &str,
    theme_id: &str,
    provenance_json: &str,
) -> Option<String> {
    if revision_id.starts_with("current:") {
        let slug: Option<Option<String>> = sqlx::query_scalar(
            "SELECT folder_slug FROM installed_packages WHERE kind = 'theme' AND package_id = ? AND availability = 'ready'",
        )
        .bind(theme_id)
        .fetch_optional(&mut *conn)
        .await
        .ok();
        return slug.flatten().filter(|s| valid_folder_slug(s));
    }
    if let Some(slug) = revision_id.strip_prefix("folder:")
        && valid_folder_slug(slug)
    {
        return Some(slug.to_owned());
    }
    parse_folder_provenance(provenance_json)
}

pub(crate) async fn resolve_live_manifest_in_conn(
    conn: &mut SqliteConnection,
    themes_root: Option<&Path>,
) -> ApiResult<Option<ResolvedActiveManifest>> {
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
        && dev.dev_theme_root().is_some()
        && let Ok(Some(snap)) = dev.load_dev_theme()
    {
        let resolved_json = serde_json::to_string(&snap.manifest)?;
        return Ok(Some(ResolvedActiveManifest {
            theme_id: snap.manifest.theme_id.clone(),
            manifest: snap.manifest,
            resolved_manifest_json: resolved_json,
        }));
    }
    let row: Option<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT r.revision_id, r.theme_id, r.source_format, r.manifest_json, r.provenance_json
           FROM runtime_theme_selection a
           JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1 AND r.source_format = 'v1'",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some((rev_id, theme_id, _fmt, manifest_json, provenance_json)) = row else {
        return Ok(None);
    };
    if let Some(slug) = active_folder_slug_for_revision(conn, &rev_id, &theme_id, &provenance_json).await
    {
        let root = match themes_root {
            Some(r) => Some(r.to_path_buf()),
            None => infer_themes_root_from_conn(conn).await,
        };
        if let Some(root) = root {
            let _guard = crate::package_fs::gate().try_read().map_err(|_| {
                ApiError::service_unavailable("Package update in progress; retry this read")
            })?;
            if let Ok(Some(bundle)) = load_live_folder_theme_cached(&root, &slug, &theme_id) {
                return Ok(Some(ResolvedActiveManifest {
                    theme_id: bundle.theme_id.clone(),
                    manifest: bundle.manifest.clone(),
                    resolved_manifest_json: bundle.resolved_manifest_json.clone(),
                }));
            }
        }
    }
    let Ok(manifest) = serde_json::from_str::<ThemeManifest>(&manifest_json) else {
        return Ok(None);
    };
    Ok(Some(ResolvedActiveManifest {
        theme_id,
        manifest,
        resolved_manifest_json: manifest_json,
    }))
}

pub(crate) async fn load_live_folder_theme_blocks_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<Option<(String, Vec<(BlockSchema, String)>)>> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT r.revision_id, r.theme_id, r.provenance_json
           FROM runtime_theme_selection a
           JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1 AND r.source_format = 'v1'",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some((rev_id, theme_id, provenance_json)) = row else {
        return Ok(None);
    };
    let Some(slug) = active_folder_slug_for_revision(conn, &rev_id, &theme_id, &provenance_json).await
    else {
        return Ok(None);
    };
    let Some(root) = infer_themes_root_from_conn(conn).await else {
        return Ok(None);
    };
    let Ok(_guard) = crate::package_fs::gate().try_read() else {
        return Ok(None);
    };
    let Some(bundle) = load_live_folder_theme_cached(&root, &slug, &theme_id)? else {
        return Ok(None);
    };
    Ok(Some((bundle.theme_id.clone(), bundle.blocks.clone())))
}
