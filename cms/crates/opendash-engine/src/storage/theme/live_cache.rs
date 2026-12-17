//! Live-editable folder theme cache, structural fingerprint scanner, and manifest/block resolution.

use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, RwLock},
    time::Duration,
};

use opendash_core::{block_schema::BlockSchema, l10n::Catalog, theme::ThemeManifest};
use sqlx::SqliteConnection;

use super::live_bundle_builder::{
    LiveBundleBuildError, assemble_live_bundle_from_pkg, build_live_bundle_from_files,
};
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
    pub resolved_manifest_json: String,
    pub templates: BTreeMap<String, String>,
    pub parts: BTreeMap<String, String>,
    pub page_layouts: BTreeMap<String, String>,
    pub loader_templates: BTreeMap<String, String>,
    pub l10n_catalogs: BTreeMap<String, Arc<Catalog>>,
    pub effective_assets: Vec<String>,
    pub custom_icons: BTreeMap<String, opendash_core::icons::CustomThemeIcon>,
    pub blocks: Vec<(BlockSchema, String)>,
    pub fingerprint: String,
    pub compiled_digest: String,
    pub content_digest: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ResolvedActiveManifest {
    pub theme_id: String,
    pub manifest: Option<ThemeManifest>,
    pub resolved_manifest_json: String,
    pub loader_templates: BTreeMap<String, String>,
}

struct CacheState {
    entries: BTreeMap<(PathBuf, String), CachedThemeSlot>,
    lru: VecDeque<(PathBuf, String)>,
}

enum CachedThemeState {
    Valid(Arc<LiveThemeBundle>),
    InvalidValidation(String),
}

struct CachedThemeSlot {
    fingerprint: String,
    expected_theme_id: String,
    state: CachedThemeState,
}

fn store_live_cache_slot(guard: &mut CacheState, key: (PathBuf, String), slot: CachedThemeSlot) {
    guard.entries.insert(key.clone(), slot);
    guard.lru.retain(|k| k != &key);
    guard.lru.push_back(key);
    while guard.lru.len() > LIVE_THEME_CACHE_MAX_ENTRIES {
        if let Some(evict) = guard.lru.pop_front() {
            guard.entries.remove(&evict);
        }
    }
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

fn report_dev_live_error_if_enabled(slug: &str, err_msg: &str) -> Option<ApiError> {
    let dev = crate::dev_mode::DevOverlayConfig::global()?;
    if !dev.is_dev_enabled() {
        return None;
    }
    dev.set_last_error(Some(opendash_core::theme::TemplateDiagnostic::new(
        format!("themes/{slug}/theme.json"),
        "live_theme_error",
        err_msg.to_owned(),
    )));
    Some(ApiError::internal(err_msg.to_owned()))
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
    let key = (canonical_or_raw(themes_root), slug.to_owned());
    let mut read_guard = Some(crate::package_fs::gate().try_read().map_err(|_| {
        ApiError::service_unavailable("Package update in progress; retry this read")
    })?);
    if !theme_dir.is_dir() {
        let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
        guard.entries.remove(&key);
        guard.lru.retain(|k| k != &key);
        return Ok(None);
    }
    let fp = compute_theme_dir_fingerprint(&theme_dir)?;

    let prev_fp = {
        let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
        let hit = guard
            .entries
            .get(&key)
            .filter(|s| s.fingerprint == fp && s.expected_theme_id == expected_theme_id)
            .map(|s| match &s.state {
                CachedThemeState::Valid(b) => Ok(b.clone()),
                CachedThemeState::InvalidValidation(err) => Err(err.clone()),
            });
        if let Some(hit) = hit {
            guard.lru.retain(|k| k != &key);
            guard.lru.push_back(key);
            drop(guard);
            drop(read_guard.take());
            return match hit {
                Ok(bundle) => Ok(Some(bundle)),
                Err(err_msg) => match report_dev_live_error_if_enabled(slug, &err_msg) {
                    Some(err) => Err(err),
                    None => Ok(None),
                },
            };
        }
        guard.entries.get(&key).map(|s| s.fingerprint.clone())
    };

    let files_res = crate::theme::load_theme_files_from_dir(&theme_dir)
        .map_err(LiveBundleBuildError::Validation);
    drop(read_guard.take());
    let first_res = files_res
        .and_then(|files| build_live_bundle_from_files(files, slug, expected_theme_id, fp.clone()));

    let (built, fp_final) = match first_res {
        Ok(b) => (Ok(b), fp),
        Err(LiveBundleBuildError::ThemeIdMismatch(msg)) => {
            (Err(LiveBundleBuildError::ThemeIdMismatch(msg)), fp)
        }
        Err(first_err) => {
            std::thread::sleep(Duration::from_millis(20));
            let rg2 = crate::package_fs::gate().try_read().map_err(|_| {
                ApiError::service_unavailable("Package update in progress; retry this read")
            })?;
            if !theme_dir.is_dir() {
                drop(rg2);
                let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
                guard.entries.remove(&key);
                guard.lru.retain(|k| k != &key);
                return Ok(None);
            }
            let fp2 = compute_theme_dir_fingerprint(&theme_dir).unwrap_or_else(|_| fp.clone());
            if matches!(first_err, LiveBundleBuildError::TransientManifestJson(_)) || fp2 != fp {
                let files2 = crate::theme::load_theme_files_from_dir(&theme_dir)
                    .map_err(LiveBundleBuildError::Validation);
                drop(rg2);
                let res2 = files2
                    .and_then(|files| {
                        build_live_bundle_from_files(files, slug, expected_theme_id, fp2.clone())
                    })
                    .map_err(|err| match err {
                        LiveBundleBuildError::ThemeIdMismatch(m) => {
                            LiveBundleBuildError::ThemeIdMismatch(m)
                        }
                        LiveBundleBuildError::TransientManifestJson(m) => {
                            LiveBundleBuildError::TransientManifestJson(m)
                        }
                        LiveBundleBuildError::Validation(_) if fp2 == fp => first_err,
                        LiveBundleBuildError::Validation(m) => LiveBundleBuildError::Validation(m),
                    });
                (res2, fp2)
            } else {
                drop(rg2);
                (Err(first_err), fp)
            }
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
                store_live_cache_slot(
                    &mut guard,
                    key,
                    CachedThemeSlot {
                        fingerprint: fp_saved,
                        expected_theme_id: expected_theme_id.to_owned(),
                        state: CachedThemeState::Valid(arc.clone()),
                    },
                );
            }
            if changed_from_prev {
                crate::page::BlockTemplateCache::global().clear();
                crate::template_sec::ThemeCompositionCache::global().clear();
                crate::cache::SiteCacheEpoch::global().bump();
            }
            Ok(Some(arc))
        }
        Err(LiveBundleBuildError::ThemeIdMismatch(msg)) => {
            let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
            guard.entries.remove(&key);
            guard.lru.retain(|k| k != &key);
            Err(ApiError::conflict(msg))
        }
        Err(LiveBundleBuildError::TransientManifestJson(err_msg)) => {
            if let Some(err) = report_dev_live_error_if_enabled(slug, &err_msg) {
                return Err(err);
            }
            // Production: guard against non-atomic IDE writes to theme.json using last-known-good snapshot.
            let guard = live_cache().read().unwrap_or_else(|e| e.into_inner());
            if let Some(CachedThemeState::Valid(prev)) = guard
                .entries
                .get(&key)
                .filter(|s| s.expected_theme_id == expected_theme_id)
                .map(|s| &s.state)
            {
                eprintln!(
                    "[opendash] Live folder theme '{slug}' transient JSON error; serving last-known-good cache: {err_msg}"
                );
                return Ok(Some(prev.clone()));
            }
            Ok(None)
        }
        Err(LiveBundleBuildError::Validation(err_msg)) => {
            {
                let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
                store_live_cache_slot(
                    &mut guard,
                    key,
                    CachedThemeSlot {
                        fingerprint: fp_final,
                        expected_theme_id: expected_theme_id.to_owned(),
                        state: CachedThemeState::InvalidValidation(err_msg.clone()),
                    },
                );
            }
            if let Some(err) = report_dev_live_error_if_enabled(slug, &err_msg) {
                return Err(err);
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

pub(in crate::storage) async fn load_folder_loader_templates_in_conn(
    conn: &mut SqliteConnection,
    slug: &str,
) -> BTreeMap<String, String> {
    let mut loader = BTreeMap::new();
    let Some(root) = infer_themes_root_from_conn(conn).await else {
        return loader;
    };
    if let Ok(files) = crate::theme::load_theme_files_from_dir(&root.join(slug))
        && let Ok(collected) = crate::theme::collect_loader_templates(&files)
    {
        loader = collected;
    }
    loader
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
            manifest: Some(snap.manifest),
            resolved_manifest_json: resolved_json,
            loader_templates: snap.loader_templates,
        }));
    }
    let row: Option<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT r.revision_id, r.theme_id, r.revision_digest, r.manifest_json, r.provenance_json, r.file_digests_json
           FROM runtime_theme_selection a
           JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1 AND r.source_format = 'v1'",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some((rev_id, theme_id, rev_digest, manifest_json, provenance_json, file_digests_json)) =
        row
    else {
        return Ok(None);
    };
    if let Some(slug) =
        active_folder_slug_for_revision(conn, &rev_id, &theme_id, &provenance_json).await
    {
        let root = match themes_root {
            Some(r) => Some(r.to_path_buf()),
            None => infer_themes_root_from_conn(conn).await,
        };
        if let Some(root) = root {
            match load_live_folder_theme_cached(&root, &slug, &theme_id) {
                Ok(Some(bundle)) => {
                    return Ok(Some(ResolvedActiveManifest {
                        theme_id: bundle.theme_id.clone(),
                        manifest: Some(bundle.manifest.clone()),
                        resolved_manifest_json: bundle.resolved_manifest_json.clone(),
                        loader_templates: bundle.loader_templates.clone(),
                    }));
                }
                Ok(None) => {}
                Err(e) if e.0.as_u16() == 503 => return Err(e),
                Err(_) => {}
            }
        }
    }
    let mut loader_templates = BTreeMap::new();
    let root = match themes_root {
        Some(r) => Some(r.to_path_buf()),
        None => infer_themes_root_from_conn(conn).await,
    };
    let parsed_digests = serde_json::from_str::<BTreeMap<String, String>>(&file_digests_json).ok();
    let file_paths: std::collections::BTreeSet<String> = parsed_digests
        .as_ref()
        .map(|d| d.keys().cloned().collect())
        .unwrap_or_default();
    let mut rev_dir: Option<PathBuf> = None;
    if let (Some(root), Some(file_digests)) = (root, parsed_digests.as_ref()) {
        let dir = super::read::resolve_revision_source(&root, &rev_digest, &provenance_json);
        for rel_path in file_digests.keys() {
            if crate::theme::is_loader_template_path(rel_path)
                && let Ok(source) = fs::read_to_string(dir.join(rel_path))
            {
                loader_templates.insert(rel_path.clone(), source);
            }
        }
        rev_dir = Some(dir);
    }
    let manifest = serde_json::from_str::<ThemeManifest>(&manifest_json)
        .ok()
        .and_then(|raw| {
            super::types::resolve_revision_manifest_from_paths(
                &raw,
                &file_paths,
                rev_dir.as_deref(),
            )
            .ok()
        });
    let resolved_manifest_json = manifest
        .as_ref()
        .and_then(|m| serde_json::to_string(m).ok())
        .unwrap_or(manifest_json);
    Ok(Some(ResolvedActiveManifest {
        theme_id,
        manifest,
        resolved_manifest_json,
        loader_templates,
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
    let Some(slug) =
        active_folder_slug_for_revision(conn, &rev_id, &theme_id, &provenance_json).await
    else {
        return Ok(None);
    };
    let Some(root) = infer_themes_root_from_conn(conn).await else {
        return Ok(None);
    };
    let bundle = match load_live_folder_theme_cached(&root, &slug, &theme_id) {
        Ok(Some(b)) => b,
        Ok(None) => return Ok(None),
        Err(e) if e.0.as_u16() == 503 => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(Some((bundle.theme_id.clone(), bundle.blocks.clone())))
}

/// Seeds `live_cache` from an already-validated package after activation/bootstrap so the
/// first request avoids re-running `validate_theme_files_detailed` for an unchanged disk dir.
pub(in crate::storage) fn seed_live_folder_theme_cache(
    themes_root: &Path,
    slug: &str,
    pkg: crate::theme::ThemePackage,
) {
    if !valid_folder_slug(slug) {
        return;
    }
    let theme_dir = themes_root.join(slug);
    let Ok(fp) = compute_theme_dir_fingerprint(&theme_dir) else {
        return;
    };
    let Ok(bundle) = assemble_live_bundle_from_pkg(pkg, slug, fp) else {
        return;
    };
    let key = (canonical_or_raw(themes_root), slug.to_owned());
    let slot = CachedThemeSlot {
        fingerprint: bundle.fingerprint.clone(),
        expected_theme_id: bundle.theme_id.clone(),
        state: CachedThemeState::Valid(Arc::new(bundle)),
    };
    let mut guard = live_cache().write().unwrap_or_else(|e| e.into_inner());
    store_live_cache_slot(&mut guard, key, slot);
}
