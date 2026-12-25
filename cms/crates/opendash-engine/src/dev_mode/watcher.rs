use std::{
    collections::BTreeMap,
    convert::Infallible,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, OnceLock},
    task::{Context, Poll},
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use http_body::{Body as HttpBody, Frame};
use opendash_core::theme::TemplateDiagnostic;
use sqlx::SqlitePool;
use tokio::sync::{broadcast, mpsc, watch};

use super::DevOverlayConfig;

pub struct DevEventsBroadcaster {
    tx: broadcast::Sender<String>,
}

impl DevEventsBroadcaster {
    pub fn global() -> &'static Arc<Self> {
        static GLOBAL: OnceLock<Arc<DevEventsBroadcaster>> = OnceLock::new();
        GLOBAL.get_or_init(|| {
            let (tx, _) = broadcast::channel(64);
            Arc::new(Self { tx })
        })
    }

    pub fn publish_json(&self, payload: serde_json::Value) {
        let _ = self.tx.send(payload.to_string());
    }
}

struct SseMpscBody {
    rx: mpsc::Receiver<Bytes>,
}

impl HttpBody for SseMpscBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match self.rx.poll_recv(cx) {
            Poll::Ready(Some(bytes)) => Poll::Ready(Some(Ok(Frame::data(bytes)))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

pub async fn dev_events_sse() -> Response {
    let Some(dev) = DevOverlayConfig::global() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !dev.is_dev_enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mut bcast_rx = DevEventsBroadcaster::global().tx.subscribe();
    let (mpsc_tx, mpsc_rx) = mpsc::channel::<Bytes>(16);
    tokio::spawn(async move {
        let mut keepalive = tokio::time::interval(Duration::from_secs(15));
        loop {
            tokio::select! {
                _ = keepalive.tick() => {
                    if mpsc_tx.send(Bytes::from_static(b": keepalive\n\n")).await.is_err() {
                        break;
                    }
                }
                msg = bcast_rx.recv() => {
                    match msg {
                        Ok(data) => {
                            let frame = Bytes::from(format!("data: {data}\n\n"));
                            if mpsc_tx.send(frame).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });
    let mut resp = Response::new(Body::new(SseMpscBody { rx: mpsc_rx }));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream; charset=utf-8"),
    );
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp.headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("keep-alive"));
    resp
}

pub async fn sync_dev_overlays_on_startup(
    db: &SqlitePool,
    coordinator: &Arc<crate::operations::SiteCoordinator>,
    themes_root: &std::path::Path,
    plugins: &Arc<crate::plugin::PluginManager>,
) {
    let Some(dev) = DevOverlayConfig::global() else {
        return;
    };
    let Ok(_permit) = coordinator.admit_mutation() else {
        return;
    };
    if let Ok(Some(snap)) = dev.load_dev_theme() {
        let _ = crate::storage::theme::sync_dev_theme_in_db(db, &snap).await;
    }
    let engine = wasmi::Engine::default();
    if let Ok(plugin_snaps) = dev.load_all_dev_plugins(&engine) {
        for snap in plugin_snaps {
            let _ = crate::storage::plugin::sync_dev_plugin_in_db(db, &snap).await;
        }
    }
    if let Ok(Some(active)) = crate::storage::theme::load_active_theme(db, themes_root).await
        && let Some(slug) = active.revision_id.strip_prefix("folder:")
    {
        let _ = crate::storage::theme::activate_folder_theme(
            db,
            themes_root,
            slug,
            crate::storage::theme::get_active_selection(db)
                .await
                .ok()
                .map(|s| s.version),
        )
        .await;
    }
    plugins.invalidate_active_theme_cache().await;
    crate::page::BlockTemplateCache::global().clear();
    crate::cache::SiteCacheEpoch::global().bump();
}

pub fn spawn_dev_watcher(
    db: SqlitePool,
    coordinator: Arc<crate::operations::SiteCoordinator>,
    themes_root: PathBuf,
    plugins: Arc<crate::plugin::PluginManager>,
    render_cache: Arc<crate::cache::ExtensionRenderCache>,
    catalog_registry: Arc<crate::l10n::CatalogRegistry>,
    paths: crate::paths::SitePaths,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        let mut last_hashes: BTreeMap<String, String> = BTreeMap::new();
        let engine = wasmi::Engine::default();

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = interval.tick() => {
                    let Some(dev) = DevOverlayConfig::global() else {
                        continue;
                    };
                    if !dev.is_dev_enabled() {
                        continue;
                    }
                    let mut theme_changed = false;
                    let mut plugin_changed = false;
                    let mut error_diag: Option<TemplateDiagnostic> = None;

                    if dev.dev_theme_root().is_some() {
                        match dev.load_dev_theme() {
                            Ok(Some(snap)) => {
                                let key = format!("dev_theme:{}", snap.manifest.theme_id);
                                if last_hashes.get(&key) != Some(&snap.revision_digest) {
                                    if !last_hashes.contains_key(&key) {
                                        last_hashes.insert(key, snap.revision_digest.clone());
                                    } else if coordinator.admit_mutation().is_ok() {
                                        last_hashes.insert(key, snap.revision_digest.clone());
                                        let _ = crate::storage::theme::sync_dev_theme_in_db(&db, &snap).await;
                                        dev.set_last_error(None);
                                        theme_changed = true;
                                    }
                                }
                            }
                            Ok(None) => {}
                            Err(err) => {
                                let diag = TemplateDiagnostic::new("theme.json", "dev_theme_error", err);
                                dev.set_last_error(Some(diag.clone()));
                                error_diag = Some(diag);
                            }
                        }
                    } else if let Ok(sel) = crate::storage::theme::get_active_selection(&db).await
                        && let Some(rev_id) = sel.revision_id.as_deref()
                    {
                        let slug = if let Some(s) = rev_id.strip_prefix("folder:") {
                            Some(s.to_owned())
                        } else if rev_id.starts_with("current:")
                            && let Some(tid) = sel.theme_id.as_deref()
                            && let Ok(Some(pkg)) =
                                crate::storage::package_installations::find(&db, "theme", tid).await
                        {
                            pkg.folder_slug
                        } else {
                            None
                        };
                        if let Some(slug) = slug {
                            let theme_dir = themes_root.join(&slug);
                            if let Ok(fp) =
                                crate::storage::theme::compute_theme_dir_fingerprint(&theme_dir)
                            {
                                let key = format!("live_theme:{slug}");
                                if last_hashes.get(&key) != Some(&fp) {
                                    if !last_hashes.contains_key(&key) {
                                        last_hashes.insert(key, fp);
                                    } else {
                                        crate::storage::theme::invalidate_live_theme_cache(
                                            Some(&themes_root),
                                            Some(&slug),
                                        );
                                        crate::template_sec::ThemeCompositionCache::global().clear();
                                        match crate::theme::check_theme_path_detailed(&theme_dir) {
                                            Ok(_) => {
                                                last_hashes.insert(key, fp);
                                                if rev_id.starts_with("folder:")
                                                    && let Ok(_lease) = coordinator.admit_mutation()
                                                {
                                                    let _ = crate::storage::theme::activate_folder_theme(
                                                        &db,
                                                        &themes_root,
                                                        &slug,
                                                        Some(sel.version),
                                                    )
                                                    .await;
                                                }
                                                dev.set_last_error(None);
                                                theme_changed = true;
                                            }
                                            Err(err) => {
                                                let diag = err.diagnostics.into_iter().next().unwrap_or_else(
                                                    || {
                                                        TemplateDiagnostic::new(
                                                            format!("themes/{slug}/theme.json"),
                                                            "folder_theme_error",
                                                            err.summary,
                                                        )
                                                    },
                                                );
                                                dev.set_last_error(Some(diag.clone()));
                                                error_diag = Some(diag);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    for plugin_id in dev.dev_plugin_ids() {
                        match dev.load_dev_plugin_by_id(&plugin_id, &engine) {
                            Ok(Some(snap)) => {
                                let key = format!("dev_plugin:{plugin_id}");
                                if last_hashes.get(&key) != Some(&snap.revision_digest) {
                                    if !last_hashes.contains_key(&key) {
                                        last_hashes.insert(key, snap.revision_digest.clone());
                                    } else if let Ok(_lease) = coordinator.admit_mutation() {
                                        last_hashes.insert(key, snap.revision_digest.clone());
                                        let _ = crate::storage::plugin::sync_dev_plugin_in_db(&db, &snap).await;
                                        plugin_changed = true;
                                    }
                                }
                            }
                            Ok(None) => {}
                            Err(err) => {
                                let diag = TemplateDiagnostic::new(
                                    format!("{plugin_id}/manifest.json"),
                                    "dev_plugin_error",
                                    err,
                                );
                                dev.set_last_error(Some(diag.clone()));
                                error_diag = Some(diag);
                            }
                        }
                    }

                    if let Ok(folder_plugins) =
                        crate::storage::plugin::list_enabled_folder_plugins(&db).await
                    {
                        for (plugin_id, slug, _ver) in folder_plugins {
                            if dev.has_dev_plugin(&plugin_id) {
                                continue;
                            }
                            let fp = crate::storage::plugin::folder_plugin_digest(
                                &paths.plugins_dir(),
                                &slug,
                            )
                            .unwrap_or_default();
                            let key = format!("folder_plugin:{slug}");
                            if last_hashes.get(&key) != Some(&fp) {
                                if !last_hashes.contains_key(&key) {
                                    last_hashes.insert(key, fp);
                                } else if let Ok(_lease) = coordinator.admit_mutation() {
                                    last_hashes.insert(key, fp);
                                    if crate::storage::plugin::activate_folder_plugin(
                                        &db,
                                        &paths.plugins_dir(),
                                        &slug,
                                        true,
                                    )
                                    .await
                                    .is_ok()
                                    {
                                        plugins.invalidate_cache().await;
                                        plugin_changed = true;
                                    }
                                }
                            }
                        }
                    }

                    if theme_changed || plugin_changed {
                        plugins.invalidate_active_theme_cache().await;
                        crate::page::BlockTemplateCache::global().clear();
                        render_cache.clear();
                        crate::cache::SiteCacheEpoch::global().bump();
                        let _ = catalog_registry.reload_site_with_active_packages(&db, &paths).await;
                        if let Ok(_lease) = coordinator.admit_mutation() {
                            let _ = crate::storage::seo::request_sitemap_rebuild(&db).await;
                        }
                        let kind = if theme_changed { "theme_changed" } else { "plugin_changed" };
                        DevEventsBroadcaster::global().publish_json(serde_json::json!({
                            "kind": kind,
                            "diagnostic": serde_json::Value::Null,
                        }));
                    } else if let Some(diag) = error_diag {
                        DevEventsBroadcaster::global().publish_json(serde_json::json!({
                            "kind": "error",
                            "diagnostic": diag,
                        }));
                    }
                }
            }
        }
    });
}
