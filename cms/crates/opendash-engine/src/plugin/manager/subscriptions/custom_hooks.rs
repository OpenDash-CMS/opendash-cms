use super::*;

impl PluginManager {
    pub fn attach_dispatcher(&self, dispatcher: &Arc<crate::hooks::HookDispatcher>) {
        let _ = self.dispatcher.set(Arc::downgrade(dispatcher));
        self.runtime.attach_smtp_dispatcher(dispatcher);
    }

    pub async fn owner_custom_hook_subscriptions(
        &self,
        event: &str,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        let mut subs = Vec::new();
        let cache = self.ensure_manifest_cache().await?;
        for (id, item) in cache {
            if let Some(priority) = item.manifest.custom_hook_priority(event) {
                subs.push(ExtensionSubscriber {
                    priority,
                    owner: RuntimeOwner::plugin(id),
                    theme_fence: None,
                });
            }
        }
        if let Some(theme) = self.ensure_active_theme_cache().await?
            && let Some(priority) = theme.manifest.custom_hook_priority(event)
        {
            subs.push(ExtensionSubscriber {
                priority,
                owner: RuntimeOwner::theme(theme.theme_id),
                theme_fence: Some((theme.revision_id, theme.selection_version)),
            });
        }
        subs.sort_by(|a, b| (a.priority, &a.owner).cmp(&(b.priority, &b.owner)));
        Ok(subs)
    }

    pub async fn owner_custom_filter_subscriptions(
        &self,
        event: &str,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        let mut subs = Vec::new();
        let cache = self.ensure_manifest_cache().await?;
        for (id, item) in cache {
            if let Some(priority) = item.manifest.custom_filter_priority(event) {
                subs.push(ExtensionSubscriber {
                    priority,
                    owner: RuntimeOwner::plugin(id),
                    theme_fence: None,
                });
            }
        }
        if let Some(theme) = self.ensure_active_theme_cache().await?
            && let Some(priority) = theme.manifest.custom_filter_priority(event)
        {
            subs.push(ExtensionSubscriber {
                priority,
                owner: RuntimeOwner::theme(theme.theme_id),
                theme_fence: Some((theme.revision_id, theme.selection_version)),
            });
        }
        subs.sort_by(|a, b| (a.priority, &a.owner).cmp(&(b.priority, &b.owner)));
        Ok(subs)
    }

    pub async fn owner_healthy_custom_filter_subscriptions(
        &self,
        event: &str,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        let mut subs = Vec::new();
        let cache = self.ensure_manifest_cache().await?;
        let healthy_ids =
            crate::storage::admin_extensions::load_healthy_enabled_plugin_ids(&self.db_pool)
                .await
                .map_err(|e| e.1.to_string())?;
        let dev_overlay = crate::dev_mode::DevOverlayConfig::global();
        for (id, item) in cache {
            let is_healthy = dev_overlay.as_ref().is_some_and(|d| d.has_dev_plugin(&id))
                || healthy_ids.contains(&id);
            if is_healthy && let Some(priority) = item.manifest.custom_filter_priority(event) {
                subs.push(ExtensionSubscriber {
                    priority,
                    owner: RuntimeOwner::plugin(id),
                    theme_fence: None,
                });
            }
        }
        if let Some(theme) = self.ensure_active_theme_cache().await?
            && let Some(priority) = theme.manifest.custom_filter_priority(event)
        {
            subs.push(ExtensionSubscriber {
                priority,
                owner: RuntimeOwner::theme(theme.theme_id),
                theme_fence: Some((theme.revision_id, theme.selection_version)),
            });
        }
        subs.sort_by(|a, b| (a.priority, &a.owner).cmp(&(b.priority, &b.owner)));
        Ok(subs)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn run_owner_custom_dispatch(
        &self,
        owner: &RuntimeOwner,
        kind: EnvelopeKind,
        event_str: &str,
        occurred_at_ms: u64,
        correlation_id: String,
        locale: Option<String>,
        principal: ExecutionPrincipal,
        dispatch_depth: u8,
        mail_hook_depth: u8,
        payload: Value,
        execution_mode: HookExecutionMode,
        timeout_override: Option<std::time::Duration>,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        let mk_err = |status: StatusCode, code: &str, msg: String| {
            (
                status,
                PluginRunResponse {
                    core_origin: true,
                    success: false,
                    data: None,
                    error: Some(msg),
                    code: Some(code.into()),
                    correlation_id: correlation_id.clone(),
                    confirmation: None,
                },
            )
        };
        if self.recovery.is_safe_mode() {
            return Err(mk_err(
                StatusCode::SERVICE_UNAVAILABLE,
                "safe_mode",
                "The system is in safe mode after restoration; plugins are temporarily locked."
                    .into(),
            ));
        }

        let (runtime_kind, code_bytes, manifest, owner_fence) = match owner.kind {
            ExtensionOwnerKind::Plugin => {
                if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
                    && dev.has_dev_plugin(&owner.id)
                {
                    let snap = dev
                        .load_dev_plugin_by_id(&owner.id, self.runtime.engine())
                        .map_err(|e| mk_err(StatusCode::CONFLICT, "dev_plugin_invalid", e))?
                        .ok_or_else(|| {
                            mk_err(
                                StatusCode::NOT_FOUND,
                                "not_found",
                                "Plugin not found.".into(),
                            )
                        })?;
                    let db_gen = plugin_storage::load_plugin_executable_with_generation(
                        &self.db_pool,
                        &owner.id,
                    )
                    .await
                    .ok()
                    .flatten()
                    .and_then(|(_, _, enabled, gen_val, _)| enabled.then_some(gen_val))
                    .unwrap_or(0);
                    let rk = ExtensionRuntimeKind::from_entrypoint(&snap.manifest.entrypoint);
                    (
                        rk,
                        snap.code_bytes,
                        snap.manifest,
                        OwnerFence::Plugin {
                            plugin_id: owner.id.clone(),
                            expected_generation: db_gen,
                        },
                    )
                } else {
                    let row = plugin_storage::load_plugin_executable_with_generation(
                        &self.db_pool,
                        &owner.id,
                    )
                    .await
                    .map_err(|e| {
                        mk_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", e.to_string())
                    })?
                    .ok_or_else(|| {
                        mk_err(
                            StatusCode::NOT_FOUND,
                            "not_found",
                            "Plugin not found.".into(),
                        )
                    })?;
                    let (wasm_blob, manifest_json, enabled, rev_gen, rev_digest) = row;
                    if !enabled {
                        return Err(mk_err(
                            StatusCode::BAD_REQUEST,
                            "disabled",
                            "Plugin is disabled.".into(),
                        ));
                    }
                    let manifest = PluginManifest::from_json_str(&manifest_json).map_err(|e| {
                        mk_err(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "corrupt_manifest",
                            e.to_string(),
                        )
                    })?;
                    let code_bytes =
                        crate::plugin::manager::folder_exec::resolve_plugin_executable(
                            &self.db_pool,
                            &self.plugins_root,
                            wasm_blob,
                            &manifest_json,
                            rev_digest.as_deref(),
                        )
                        .await
                        .map_err(|e| mk_err(StatusCode::CONFLICT, "corrupt_revision", e))?;
                    (
                        manifest.runtime_kind(),
                        code_bytes,
                        manifest,
                        OwnerFence::Plugin {
                            plugin_id: owner.id.clone(),
                            expected_generation: rev_gen,
                        },
                    )
                }
            }
            ExtensionOwnerKind::Theme => {
                let cached = self
                    .ensure_active_theme_cache()
                    .await
                    .map_err(|e| mk_err(StatusCode::INTERNAL_SERVER_ERROR, "theme_cache_error", e))?
                    .filter(|c| c.theme_id == owner.id)
                    .ok_or_else(|| {
                        mk_err(
                            StatusCode::NOT_FOUND,
                            "not_found",
                            "Theme functions are not active.".into(),
                        )
                    })?;
                (
                    ExtensionRuntimeKind::Js,
                    cached.js_bytes,
                    cached.manifest,
                    OwnerFence::Theme {
                        theme_id: cached.theme_id,
                        revision_id: cached.revision_id,
                        selection_version: cached.selection_version,
                    },
                )
            }
        };

        let input = serde_json::to_value(PluginEnvelopeV2::new(
            kind,
            event_str,
            occurred_at_ms,
            correlation_id.clone(),
            locale,
            principal,
            dispatch_depth,
            payload,
        ))
        .unwrap_or(Value::Null);

        let run_res = self
            .runtime
            .run_owner_action_with_extras(
                owner.kind,
                runtime_kind,
                code_bytes,
                manifest,
                input,
                self.db_pool.clone(),
                correlation_id.clone(),
                self.allow_loopback,
                Some(owner_fence),
                execution_mode,
                principal,
                timeout_override,
                None,
                None,
                crate::plugin::runtime::RuntimeExecExtras {
                    dispatch_depth,
                    mail_hook_depth,
                    ..Default::default()
                },
            )
            .await;

        match run_res {
            Ok(out) => {
                if !execution_mode.skips_db_execution_logs() {
                    plugin_storage::record_owner_execution_result(
                        &self.db_pool,
                        owner.kind,
                        &owner.id,
                        &correlation_id,
                        "info",
                        "Thực thi thành công",
                        None,
                    )
                    .await;
                }
                Ok(PluginRunResponse {
                    core_origin: true,
                    success: true,
                    data: Some(out.output),
                    error: None,
                    code: None,
                    correlation_id,
                    confirmation: None,
                })
            }
            Err(err) => {
                let code_str = match &err {
                    PluginError::Disabled => "disabled",
                    PluginError::NotFound => "not_found",
                    PluginError::OutOfFuel => "out_of_fuel",
                    PluginError::Timeout => "timeout",
                    PluginError::BadPointer => "bad_pointer",
                    PluginError::GuestFailed(_) => "guest_failed",
                    PluginError::Trap(_) => "trap",
                    PluginError::InvalidOutput(_) => "invalid_output",
                    PluginError::ConcurrencyLimit => "concurrency_limit",
                    PluginError::ModuleCompilation(_) => "module_compilation",
                    PluginError::Internal(_) => "internal_error",
                };
                let msg = err.to_string();
                if !execution_mode.skips_db_execution_logs() {
                    plugin_storage::record_owner_execution_result(
                        &self.db_pool,
                        owner.kind,
                        &owner.id,
                        &correlation_id,
                        "error",
                        &msg,
                        Some(&msg),
                    )
                    .await;
                }
                Err(mk_err(StatusCode::BAD_REQUEST, code_str, msg))
            }
        }
    }
}
