use super::*;

impl PluginManager {
    pub fn new(db_pool: SqlitePool, allow_loopback: bool) -> Self {
        let (plugins_root, themes_root, secrets_root) = match crate::paths::SitePaths::from_env() {
            Ok(p) => (p.plugins_dir(), p.themes_dir(), p.secrets_dir()),
            Err(_) => (
                std::env::temp_dir().join("opendash_plugins_default"),
                std::env::temp_dir().join("opendash_themes_default"),
                std::env::temp_dir().join("opendash_secrets_default"),
            ),
        };
        Self::with_roots(db_pool, allow_loopback, plugins_root, secrets_root)
            .with_themes_root(themes_root)
    }
}

impl PluginManager {
    pub fn with_plugins_root(
        db_pool: SqlitePool,
        allow_loopback: bool,
        plugins_root: PathBuf,
    ) -> Self {
        let secrets_root = crate::paths::SitePaths::from_env()
            .map(|p| p.secrets_dir())
            .unwrap_or_else(|_| {
                plugins_root
                    .parent()
                    .unwrap_or(&plugins_root)
                    .join("database")
                    .join("secrets")
            });
        let themes_root = plugins_root
            .parent()
            .unwrap_or(&plugins_root)
            .join("themes");
        Self::with_roots(db_pool, allow_loopback, plugins_root, secrets_root)
            .with_themes_root(themes_root)
    }
}

impl PluginManager {
    pub fn with_roots(
        db_pool: SqlitePool,
        allow_loopback: bool,
        plugins_root: PathBuf,
        secrets_root: PathBuf,
    ) -> Self {
        let themes_root = plugins_root
            .parent()
            .unwrap_or(&plugins_root)
            .join("themes");
        let plugin_dbs_root = plugins_root
            .parent()
            .unwrap_or(&plugins_root)
            .join("database")
            .join("plugins");
        let smtp_svc = Arc::new(crate::smtp::SmtpService::new(
            db_pool.clone(),
            crate::secrets::SecretStore::new(secrets_root.join("smtp")),
        ));
        let dispatcher = Arc::new(std::sync::OnceLock::new());
        let temp_uploads = Arc::new(crate::plugin::temp_uploads::TempUploadStore::default());
        // Layout dirs created lazily; startup quarantine runs once in main.rs.
        Self {
            db_pool,
            runtime: PluginRuntime::with_secrets_root(secrets_root.clone())
                .with_plugin_db_root(plugin_dbs_root)
                .with_plugins_root(plugins_root.clone())
                .with_themes_root(themes_root.clone())
                .with_smtp_service(smtp_svc)
                .with_hook_dispatcher(Arc::clone(&dispatcher))
                .with_temp_uploads(Arc::clone(&temp_uploads)),
            active_action_leases: std::sync::Arc::new(std::sync::Mutex::new(
                std::collections::HashSet::new(),
            )),
            confirmation_store: Arc::new(LifecycleConfirmationStore::new()),
            allow_loopback,
            plugins_root,
            themes_root,
            secrets_root,
            manifest_cache: Arc::new(RwLock::new(None)),
            active_theme_cache: Arc::new(RwLock::new(None)),
            recovery: crate::config::RecoveryState::new(false),
            dispatcher,
            temp_uploads,
        }
    }
}

impl PluginManager {
    pub fn with_themes_root(mut self, themes_root: PathBuf) -> Self {
        self.themes_root = themes_root.clone();
        self.runtime = self.runtime.with_themes_root(themes_root);
        self
    }

    pub fn with_plugin_db_root(mut self, db_root: PathBuf) -> Self {
        self.runtime = self.runtime.with_plugin_db_root(db_root);
        self
    }

    pub fn temp_uploads(&self) -> &Arc<crate::plugin::temp_uploads::TempUploadStore> {
        &self.temp_uploads
    }

    pub fn job_wakeup(&self) -> Arc<tokio::sync::Notify> {
        self.runtime.job_wakeup()
    }

    pub fn with_media_services(
        mut self,
        media_store: Arc<crate::media::MediaStore>,
        coordinator: Arc<crate::operations::SiteCoordinator>,
    ) -> Self {
        self.runtime = self.runtime.with_media_services(media_store, coordinator);
        self
    }

    pub fn plugin_db(&self) -> &Arc<crate::storage::plugin_db::PluginDbManager> {
        self.runtime.plugin_db()
    }
}

impl PluginManager {
    #[allow(dead_code)]
    pub fn themes_root(&self) -> &std::path::Path {
        &self.themes_root
    }
}

impl PluginManager {
    pub fn engine(&self) -> &wasmi::Engine {
        self.runtime.engine()
    }
}

impl PluginManager {
    pub async fn invalidate_cache(&self) {
        *self.manifest_cache.write().await = None;
        self.runtime.invalidate_worker_pool().await;
    }
}

impl PluginManager {
    pub async fn invalidate_active_theme_cache(&self) {
        *self.active_theme_cache.write().await = None;
        self.runtime.invalidate_worker_pool().await;
    }
}

impl PluginManager {
    pub(super) async fn ensure_active_theme_cache(
        &self,
    ) -> Result<Option<CachedActiveTheme>, String> {
        if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
            && dev.dev_theme_id().is_some()
        {
            // Disk reads and Boa syntax validation run outside the render task's stack.
            let snapshot = tokio::task::spawn_blocking(move || dev.load_dev_theme())
                .await
                .map_err(|err| format!("Dev theme load task failed: {err}"))?;
            return match snapshot {
                Ok(Some(snap)) => {
                    let Some(runtime_manifest) = snap.manifest.to_runtime_manifest() else {
                        return Ok(None);
                    };
                    let Some(js_bytes) = snap.functions_js else {
                        return Ok(None);
                    };
                    let db_sel = crate::storage::theme::get_active_selection(&self.db_pool)
                        .await
                        .map_err(|e| e.1.to_string())?;
                    let revision_id =
                        if db_sel.theme_id.as_deref() == Some(snap.manifest.theme_id.as_str()) {
                            db_sel
                                .revision_id
                                .unwrap_or_else(|| format!("dev:{}", snap.manifest.theme_id))
                        } else {
                            format!("dev:{}", snap.manifest.theme_id)
                        };
                    Ok(Some(CachedActiveTheme {
                        theme_id: snap.manifest.theme_id,
                        revision_id,
                        revision_digest: snap.revision_digest,
                        selection_version: db_sel.version,
                        manifest: runtime_manifest,
                        js_bytes,
                    }))
                }
                Ok(None) => Ok(None),
                Err(err) => {
                    eprintln!("Dev theme functions load failed: {err}");
                    Ok(None)
                }
            };
        }
        let calendar = crate::storage::storage_layout::is_calendar(&self.db_pool)
            .await
            .map_err(|e| e.1.to_string())?;
        let _package_guard = if calendar {
            Some(crate::package_fs::gate().read().await)
        } else {
            None
        };
        if !calendar {
            let guard = self.active_theme_cache.read().await;
            if let Some(Some(cached)) = guard.as_ref()
                && !cached.revision_id.starts_with("folder:")
                && !cached.revision_id.starts_with("current:")
            {
                return Ok(Some(cached.clone()));
            }
        }
        let snap_opt = crate::storage::theme::load_active_theme_functions_snapshot(&self.db_pool)
            .await
            .map_err(|e| e.1.to_string())?;
        let built = match snap_opt {
            None => None,
            Some(snap) => {
                let folder_slug = if snap.revision_id.starts_with("current:") {
                    let descriptor = crate::storage::package_installations::find(
                        &self.db_pool,
                        "theme",
                        &snap.theme_id,
                    )
                    .await
                    .map_err(|e| e.1.to_string())?
                    .filter(|d| d.availability != "removed")
                    .ok_or("Current theme descriptor missing")?;
                    crate::storage::package_installations::verify_current_files(
                        &descriptor,
                        &self.themes_root,
                    )
                    .map_err(|e| e.1.to_string())?;
                    Some(descriptor.folder_slug.ok_or("Theme folder missing")?)
                } else {
                    snap.revision_id.strip_prefix("folder:").map(str::to_owned)
                };
                if let Some(slug) = folder_slug {
                    let rev_dir = self.themes_root.join(&slug);
                    let Some(manifest_bytes) = crate::package_fs::read_bounded_owned_file(
                        &self.themes_root,
                        &rev_dir.join("theme.json"),
                        crate::package::V2_MAX_TEXT_BYTES,
                    ) else {
                        *self.active_theme_cache.write().await = Some(None);
                        return Ok(None);
                    };
                    let Some(js_bytes) = crate::package_fs::read_bounded_owned_file(
                        &self.themes_root,
                        &rev_dir.join("functions.js"),
                        crate::package::V2_MAX_TEXT_BYTES,
                    )
                    .filter(|bytes| std::str::from_utf8(bytes).is_ok()) else {
                        *self.active_theme_cache.write().await = Some(None);
                        return Ok(None);
                    };
                    let mut live_h = Vec::with_capacity(manifest_bytes.len() + js_bytes.len() + 1);
                    live_h.extend_from_slice(&manifest_bytes);
                    live_h.push(0);
                    live_h.extend_from_slice(&js_bytes);
                    let live_digest = sha256_hex(&live_h);
                    {
                        let guard = self.active_theme_cache.read().await;
                        if let Some(Some(cached)) = guard.as_ref()
                            && cached.theme_id == snap.theme_id
                            && cached.revision_id == snap.revision_id
                            && cached.selection_version == snap.selection_version
                            && cached.revision_digest == live_digest
                        {
                            return Ok(Some(cached.clone()));
                        }
                    }
                    let parsed: opendash_core::theme::ThemeManifest =
                        match serde_json::from_slice(&manifest_bytes) {
                            Ok(m) => m,
                            Err(e) => {
                                eprintln!("Invalid active theme manifest {}: {e}", snap.theme_id);
                                *self.active_theme_cache.write().await = Some(None);
                                return Ok(None);
                            }
                        };
                    if parsed.theme_id != snap.theme_id {
                        *self.active_theme_cache.write().await = Some(None);
                        return Ok(None);
                    }
                    parsed
                        .to_runtime_manifest()
                        .map(|runtime_manifest| CachedActiveTheme {
                            theme_id: snap.theme_id,
                            revision_id: snap.revision_id,
                            revision_digest: live_digest,
                            selection_version: snap.selection_version,
                            manifest: runtime_manifest,
                            js_bytes,
                        })
                } else {
                    let parsed: opendash_core::theme::ThemeManifest =
                        match serde_json::from_str(&snap.manifest_json) {
                            Ok(m) => m,
                            Err(e) => {
                                eprintln!("Invalid active theme manifest {}: {e}", snap.theme_id);
                                *self.active_theme_cache.write().await = Some(None);
                                return Ok(None);
                            }
                        };
                    match parsed.to_runtime_manifest() {
                        None => None,
                        Some(runtime_manifest) => {
                            let d = self
                                .themes_root
                                .join("revisions")
                                .join(&snap.revision_digest);
                            let marker = d.join(".complete");
                            let marker_ok = std::fs::read_to_string(&marker)
                                .ok()
                                .is_some_and(|s| s.trim() == snap.revision_digest);
                            let func_path = d.join("functions.js");
                            let no_symlink = crate::secrets::ensure_no_reparse_or_symlink(&d)
                                .is_ok()
                                && crate::secrets::ensure_no_reparse_or_symlink(&func_path).is_ok();
                            let expected_hex =
                                snap.file_digests.get("functions.js").map(String::as_str);
                            let js_bytes_opt = if marker_ok && no_symlink {
                                std::fs::read(&func_path).ok().filter(|bytes| {
                                    expected_hex == Some(sha256_hex(bytes).as_str())
                                        && std::str::from_utf8(bytes).is_ok()
                                })
                            } else {
                                None
                            };
                            js_bytes_opt.map(|js_bytes| CachedActiveTheme {
                                theme_id: snap.theme_id,
                                revision_id: snap.revision_id,
                                revision_digest: snap.revision_digest,
                                selection_version: snap.selection_version,
                                manifest: runtime_manifest,
                                js_bytes,
                            })
                        }
                    }
                }
            }
        };
        *self.active_theme_cache.write().await = Some(built.clone());
        Ok(built)
    }
}

impl PluginManager {
    pub async fn active_theme_manifest(&self) -> Option<(String, String, i64, PluginManifest)> {
        let cached = self.ensure_active_theme_cache().await.ok()??;
        Some((
            cached.theme_id,
            cached.revision_id,
            cached.selection_version,
            cached.manifest,
        ))
    }
}

impl PluginManager {
    pub async fn cached_owner_manifest(&self, owner: &RuntimeOwner) -> Option<PluginManifest> {
        match owner.kind {
            ExtensionOwnerKind::Plugin => self.cached_plugin_manifest(&owner.id).await,
            ExtensionOwnerKind::Theme => {
                let cached = self.ensure_active_theme_cache().await.ok()??;
                (cached.theme_id == owner.id).then_some(cached.manifest)
            }
        }
    }
}

impl PluginManager {
    pub(super) async fn ensure_manifest_cache(
        &self,
    ) -> Result<BTreeMap<String, CachedActivePlugin>, String> {
        let dev_overlay = crate::dev_mode::DevOverlayConfig::global();
        if dev_overlay.is_none() {
            let guard = self.manifest_cache.read().await;
            if let Some(ref map) = *guard {
                return Ok(map.clone());
            }
        }
        let rows = plugin_storage::load_all_enabled_plugins_for_cache(&self.db_pool)
            .await
            .map_err(|e| e.to_string())?;
        let mut built = BTreeMap::new();
        for row in rows {
            if row.wasm_blob.is_empty() && row.revision_digest.is_none() {
                // Dev-only placeholder synced via /api/admin/dev/sync; only active when mounted via --dev-plugin.
                continue;
            }
            match (
                PluginManifest::from_json_str(&row.manifest_json),
                super::folder_exec::resolve_plugin_executable(
                    &self.db_pool,
                    &self.plugins_root,
                    row.wasm_blob,
                    &row.manifest_json,
                    row.revision_digest.as_deref(),
                )
                .await,
            ) {
                (Ok(manifest), Ok(exec_bytes)) if manifest.id == row.id => {
                    built.insert(
                        row.id,
                        CachedActivePlugin {
                            manifest,
                            wasm_blob: exec_bytes,
                            revision_generation: row.revision_generation,
                            revision_digest: row.revision_digest,
                        },
                    );
                }
                _ => {}
            }
        }
        if let Some(dev) = dev_overlay {
            for snap in dev.load_all_dev_plugins_best_effort(self.runtime.engine()) {
                let db_gen = built
                    .get(&snap.manifest.id)
                    .map(|existing| existing.revision_generation)
                    .unwrap_or(0);
                built.insert(
                    snap.manifest.id.clone(),
                    CachedActivePlugin {
                        manifest: snap.manifest,
                        wasm_blob: snap.code_bytes,
                        revision_generation: db_gen,
                        revision_digest: Some(snap.revision_digest),
                    },
                );
            }
            return Ok(built);
        }
        *self.manifest_cache.write().await = Some(built.clone());
        Ok(built)
    }
}

impl PluginManager {
    pub async fn cached_plugin_manifest(&self, id: &str) -> Option<PluginManifest> {
        let cache = self.ensure_manifest_cache().await.ok()?;
        cache.get(id).map(|item| item.manifest.clone())
    }
}

impl PluginManager {
    pub fn with_recovery_state(mut self, recovery: crate::config::RecoveryState) -> Self {
        let smtp_svc = Arc::new(crate::smtp::SmtpService::with_recovery_state(
            self.db_pool.clone(),
            crate::secrets::SecretStore::new(self.secrets_root.join("smtp")),
            recovery.clone(),
        ));
        self.runtime = self
            .runtime
            .with_smtp_service(smtp_svc)
            .with_recovery_state(recovery.clone());
        self.recovery = recovery;
        self
    }

    pub fn with_public_origin(mut self, public_origin: String) -> Self {
        self.runtime = self.runtime.with_public_origin(public_origin);
        self
    }

    pub fn with_smtp_service(mut self, smtp: Arc<crate::smtp::SmtpService>) -> Self {
        self.runtime = self.runtime.with_smtp_service(smtp);
        self
    }
}

impl PluginManager {
    pub fn plugins_root(&self) -> &std::path::Path {
        &self.plugins_root
    }
}

impl PluginManager {
    pub fn secrets_root(&self) -> &std::path::Path {
        &self.secrets_root
    }
}

impl PluginManager {
    #[allow(dead_code)]
    pub fn plugin_secrets_dir(&self, plugin_id: &str) -> PathBuf {
        self.secrets_root.join("plugins").join(plugin_id)
    }
}

impl PluginManager {
    pub fn runtime(&self) -> &PluginRuntime {
        &self.runtime
    }
}

impl PluginManager {
    pub fn allow_loopback(&self) -> bool {
        self.allow_loopback
    }
}

impl PluginManager {
    pub async fn disable_plugin_cas(
        &self,
        id: &str,
        expected_cas_version: Option<i64>,
    ) -> Result<i64, plugin_storage::PluginStorageError> {
        let cas = plugin_storage::set_plugin_enabled_cas(
            &self.db_pool,
            id,
            false,
            expected_cas_version,
            &self.plugins_root,
        )
        .await?;
        self.invalidate_cache().await;
        Ok(cas)
    }
}

impl PluginManager {
    pub async fn enable_plugin_cas(
        &self,
        id: &str,
        expected_cas_version: Option<i64>,
    ) -> Result<i64, plugin_storage::PluginStorageError> {
        let cas = plugin_storage::set_plugin_enabled_cas(
            &self.db_pool,
            id,
            true,
            expected_cas_version,
            &self.plugins_root,
        )
        .await?;
        self.invalidate_cache().await;
        Ok(cas)
    }
}

impl PluginManager {
    pub async fn list_plugins(&self) -> Result<Vec<PluginSummary>, String> {
        plugin_storage::list_plugins_with_folders(&self.db_pool, &self.plugins_root).await
    }
}

impl PluginManager {
    pub async fn get_plugin(&self, id: &str) -> Result<Option<PluginSummary>, String> {
        plugin_storage::get_plugin(&self.db_pool, id).await
    }
}

impl PluginManager {
    pub async fn disable_plugin(&self, id: &str) -> Result<(), String> {
        plugin_storage::set_plugin_enabled(&self.db_pool, id, false).await?;
        self.invalidate_cache().await;
        Ok(())
    }
}

impl PluginManager {
    pub async fn enable_plugin(&self, id: &str) -> Result<(), String> {
        plugin_storage::set_plugin_enabled(&self.db_pool, id, true).await?;
        self.invalidate_cache().await;
        Ok(())
    }
}

impl PluginManager {
    #[allow(dead_code)]
    pub async fn record_hook_failure(&self, id: &str, correlation_id: &str, message: &str) {
        self.record_owner_hook_failure(&RuntimeOwner::plugin(id), correlation_id, message)
            .await;
    }
}

impl PluginManager {
    pub async fn record_owner_hook_failure(
        &self,
        owner: &RuntimeOwner,
        correlation_id: &str,
        message: &str,
    ) {
        plugin_storage::record_owner_execution_result(
            &self.db_pool,
            owner.kind,
            &owner.id,
            correlation_id,
            "error",
            message,
            Some(message),
        )
        .await;
    }
}
