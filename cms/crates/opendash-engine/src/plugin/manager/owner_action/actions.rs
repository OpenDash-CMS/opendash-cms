use super::*;

impl PluginManager {
    #[allow(clippy::too_many_arguments)]
    pub async fn execute_plugin_action(
        &self,
        id: &str,
        action_id: &str,
        actor: &crate::auth::SessionContext,
        input: Value,
        content_registry: &std::sync::Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
        hooks: &crate::hooks::HookDispatcher,
        correlation_id: String,
        origin: LifecycleActionOrigin,
        maintenance_epoch: u64,
    ) -> Result<ActionCommitOutcome, (StatusCode, PluginRunResponse)> {
        self.execute_owner_action(
            ExtensionOwnerKind::Plugin,
            Some(id),
            action_id,
            actor,
            input,
            content_registry,
            hooks,
            correlation_id,
            origin,
            maintenance_epoch,
        )
        .await
    }
}

impl PluginManager {
    #[allow(clippy::too_many_arguments)]
    pub async fn execute_owner_action(
        &self,
        owner_kind: ExtensionOwnerKind,
        id_opt: Option<&str>,
        action_id: &str,
        actor: &crate::auth::SessionContext,
        input: Value,
        content_registry: &std::sync::Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
        hooks: &crate::hooks::HookDispatcher,
        correlation_id: String,
        origin: LifecycleActionOrigin,
        maintenance_epoch: u64,
    ) -> Result<ActionCommitOutcome, (StatusCode, PluginRunResponse)> {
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
                "The system is in safe mode after restoration; extensions are temporarily locked."
                    .into(),
            ));
        }

        let (owner_id, code_bytes, manifest, owner_fence, runtime_kind) = match owner_kind {
            ExtensionOwnerKind::Plugin => {
                let id = id_opt.ok_or_else(|| {
                    mk_err(
                        StatusCode::NOT_FOUND,
                        "not_found",
                        "Plugin không tồn tại.".into(),
                    )
                })?;
                if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
                    && dev.has_dev_plugin(id)
                {
                    let snap = dev
                        .load_dev_plugin_by_id(id, self.runtime.engine())
                        .map_err(|err| mk_err(StatusCode::CONFLICT, "dev_plugin_invalid", err))?
                        .ok_or_else(|| {
                            mk_err(
                                StatusCode::NOT_FOUND,
                                "not_found",
                                "Plugin không tồn tại.".into(),
                            )
                        })?;
                    let db_gen =
                        plugin_storage::load_plugin_executable_with_generation(&self.db_pool, id)
                            .await
                            .ok()
                            .flatten()
                            .and_then(|(_, _, enabled, gen_val, _)| enabled.then_some(gen_val))
                            .unwrap_or(0);
                    let rt_kind = snap.manifest.runtime_kind();
                    (
                        id.to_owned(),
                        snap.code_bytes,
                        snap.manifest,
                        OwnerFence::Plugin {
                            plugin_id: id.to_owned(),
                            expected_generation: db_gen,
                        },
                        rt_kind,
                    )
                } else {
                    self.ensure_plugin_not_draining(id, &correlation_id)?;
                    let row_opt =
                        plugin_storage::load_plugin_executable_with_generation(&self.db_pool, id)
                            .await
                            .map_err(|e| {
                                mk_err(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    "db_error",
                                    format!("Lỗi cơ sở dữ liệu: {e}"),
                                )
                            })?;
                    let Some((
                        wasm_blob,
                        manifest_json,
                        enabled,
                        revision_generation,
                        revision_digest_opt,
                    )) = row_opt
                    else {
                        return Err(mk_err(
                            StatusCode::NOT_FOUND,
                            "not_found",
                            "Plugin không tồn tại.".into(),
                        ));
                    };
                    if !enabled {
                        return Err(mk_err(
                            StatusCode::BAD_REQUEST,
                            "disabled",
                            "Plugin chưa được bật hoặc đã bị vô hiệu hóa.".into(),
                        ));
                    }
                    if wasm_blob.is_empty() && revision_digest_opt.is_none() {
                        return Err(mk_err(
                            StatusCode::NOT_FOUND,
                            "dev_plugin_unmounted",
                            "Plugin is only available in dev mode; start with --dev-plugin or install an official ZIP package.".into(),
                        ));
                    }
                    let manifest =
                        serde_json::from_str::<PluginManifest>(&manifest_json).map_err(|e| {
                            mk_err(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                "corrupt_manifest",
                                format!("Manifest không hợp lệ: {e}"),
                            )
                        })?;
                    let wasm_blob = crate::plugin::manager::folder_exec::resolve_plugin_executable(
                        &self.db_pool,
                        &self.plugins_root,
                        wasm_blob,
                        &manifest_json,
                        revision_digest_opt.as_deref(),
                    )
                    .await
                    .map_err(|err| mk_err(StatusCode::CONFLICT, "corrupt_revision", err))?;
                    let rt_kind = manifest.runtime_kind();
                    (
                        id.to_owned(),
                        wasm_blob,
                        manifest,
                        OwnerFence::Plugin {
                            plugin_id: id.to_owned(),
                            expected_generation: revision_generation,
                        },
                        rt_kind,
                    )
                }
            }
            ExtensionOwnerKind::Theme => {
                let cached = self
                    .ensure_active_theme_cache()
                    .await
                    .map_err(|e| mk_err(StatusCode::INTERNAL_SERVER_ERROR, "theme_cache_error", e))?
                    .ok_or_else(|| {
                        mk_err(
                            StatusCode::NOT_FOUND,
                            "theme_functions_not_found",
                            "Theme hiện hành không có functions.js.".into(),
                        )
                    })?;
                if let Some(expected_id) = id_opt
                    && cached.theme_id != expected_id
                {
                    return Err(mk_err(
                        StatusCode::NOT_FOUND,
                        "theme_not_active",
                        "Theme is no longer active.".into(),
                    ));
                }
                let fence = OwnerFence::Theme {
                    theme_id: cached.theme_id.clone(),
                    revision_id: cached.revision_id.clone(),
                    selection_version: cached.selection_version,
                };
                (
                    cached.theme_id,
                    cached.js_bytes,
                    cached.manifest,
                    fence,
                    ExtensionRuntimeKind::Js,
                )
            }
        };

        let owner = RuntimeOwner {
            kind: owner_kind,
            id: owner_id.clone(),
        };
        let _lease_guard = {
            if self.recovery.is_safe_mode() {
                return Err(mk_err(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "safe_mode",
                    "The system is in safe mode after restoration; extensions are temporarily locked.".into(),
                ));
            }
            let mut leases = self.active_action_leases.lock().map_err(|_| {
                mk_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "lease_lock",
                    "Lỗi khóa action lease.".into(),
                )
            })?;
            if !leases.insert(owner.clone()) {
                return Err(mk_err(
                    StatusCode::CONFLICT,
                    "recursive_dispatch",
                    "Recursive action dispatch on the same extension is not allowed.".into(),
                ));
            }
            ActionLeaseGuard {
                leases: std::sync::Arc::clone(&self.active_action_leases),
                owner: owner.clone(),
            }
        };

        let Some(action_decl) = manifest.action(action_id).cloned() else {
            return Err(mk_err(
                StatusCode::NOT_FOUND,
                "action_not_found",
                "Action không tồn tại trong manifest.".into(),
            ));
        };

        if action_decl.required_role == "admin" && actor.user.role != crate::auth::Role::Admin {
            return Err(mk_err(
                StatusCode::FORBIDDEN,
                "rbac_denied",
                "Tài khoản không đủ quyền thực thi action này.".into(),
            ));
        }
        let actor_role = match actor.user.role {
            crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
            crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
        };
        let declares_http = action_decl.capabilities.iter().any(|c| c == "http");
        let declares_mail = action_decl.capabilities.iter().any(|c| c == "mail_send");
        let declares_lifecycle_confirm_write = action_decl
            .capabilities
            .iter()
            .any(|c| c == "content_restore" || c == "content_purge");
        if (declares_http || declares_mail) && declares_lifecycle_confirm_write {
            return Err(mk_err(
                StatusCode::FORBIDDEN,
                "capability_denied",
                "Action khai báo content_restore hoặc content_purge không được kết hợp capability http hoặc mail_send.".into(),
            ));
        }
        for cap in &action_decl.capabilities {
            let allowed = match cap.as_str() {
                "kv_read" => manifest.has_sqlite_perm("kv_read"),
                "kv_list" => manifest.has_sqlite_perm("kv_read"),
                "kv_write" | "kv_delete" => manifest.has_sqlite_perm("kv_write"),
                "db_read" => manifest.has_sqlite_perm("db_read"),
                "db_write" => manifest.has_sqlite_perm("db_write"),
                "db_migrate" => manifest.has_sqlite_perm("db_migrate"),
                "content_read" => {
                    !manifest.permissions.content_read.is_empty()
                        || manifest.permissions.content_read_all_public
                }
                "content_read_private" => !manifest.permissions.content_read_private.is_empty(),
                "content_write" => !manifest.permissions.content_write.is_empty(),
                "content_write_private" => !manifest.permissions.content_write_private.is_empty(),
                "content_delete" => !manifest.permissions.content_delete.is_empty(),
                "content_trash_read" => !manifest.permissions.content_trash_read.is_empty(),
                "content_restore" => !manifest.permissions.content_restore.is_empty(),
                "content_purge" => !manifest.permissions.content_purge.is_empty(),
                "http" => {
                    !manifest.permissions.http.is_empty()
                        || !manifest.permissions.network.is_empty()
                }
                "mail_send" => manifest.permissions.mail_send,
                "customer_read" => manifest.permissions.customer_read,
                "customer_write" => manifest.permissions.customer_write,
                "taxonomy_read" => manifest.permissions.taxonomy_read,
                "media_read" => manifest.permissions.media_read,
                "site_options_read" => manifest.permissions.site_options_read,
                "plugin_settings_read" => manifest.permissions.plugin_settings_read,
                "plugin_secrets_read" => !manifest.permissions.plugin_secrets_read.is_empty(),
                "log" => true,
                _ => crate::plugin::host_ops::extra_action_cap_allowed(&manifest, cap.as_str()),
            };
            if !allowed {
                return Err(mk_err(
                    StatusCode::FORBIDDEN,
                    "capability_denied",
                    format!("The extension lacks manifest permission for capability '{cap}'."),
                ));
            }
        }

        let mut filtered_input = input;
        self.filter_action_input_for_owner(
            owner_kind,
            &manifest,
            &action_decl.capabilities,
            actor_role,
            &mut filtered_input,
        )
        .await;

        let principal = match actor.user.role {
            crate::auth::Role::Admin => ExecutionPrincipal::Admin,
            crate::auth::Role::Editor => ExecutionPrincipal::Editor,
        };
        let runtime_input = if manifest.manifest_schema >= 3 {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            let locale = filtered_input
                .get("locale")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            serde_json::to_value(PluginEnvelopeV2::new(
                EnvelopeKind::Action,
                format!("action:{action_id}"),
                now_ms,
                correlation_id.clone(),
                locale,
                principal,
                0,
                filtered_input,
            ))
            .unwrap_or(Value::Null)
        } else {
            filtered_input
        };

        let action_res = self
            .runtime
            .run_owner_action_with_extras(
                owner_kind,
                runtime_kind,
                code_bytes,
                manifest.clone(),
                runtime_input,
                self.db_pool.clone(),
                correlation_id.clone(),
                self.allow_loopback,
                Some(owner_fence.clone()),
                HookExecutionMode::Standard,
                principal,
                None,
                Some(action_decl.capabilities.clone()),
                Some(crate::plugin::runtime::ActionActorFence {
                    user_id: actor.user.id,
                    required_role: action_decl.required_role.clone(),
                }),
                crate::plugin::runtime::RuntimeExecExtras {
                    has_active_mutation_lease: true,
                    ..Default::default()
                },
            )
            .await;

        let exec_out = match action_res {
            Ok(out) => out,
            Err(err) => {
                let (status, code_str) = match &err {
                    PluginError::Disabled => (StatusCode::CONFLICT, "generation_changed"),
                    PluginError::Timeout => (StatusCode::GATEWAY_TIMEOUT, "timeout"),
                    PluginError::Internal(m) if m.starts_with("rbac_revoked:") => {
                        (StatusCode::FORBIDDEN, "rbac_revoked")
                    }
                    _ => (StatusCode::BAD_REQUEST, "action_failed"),
                };
                let msg = err.to_string();
                plugin_storage::record_owner_execution_result(
                    &self.db_pool,
                    owner_kind,
                    &owner_id,
                    &correlation_id,
                    "error",
                    &msg,
                    Some(&msg),
                )
                .await;
                let (status, mut response) = mk_err(status, code_str, msg);
                response.core_origin = crate::l10n::error_policy::runtime_error_is_core(&err);
                return Err((status, response));
            }
        };

        let has_content_saves = !exec_out.staged_content_commands.is_empty();
        if has_content_saves
            && let Some(ref staged) = exec_out.staged_lifecycle_command
            && staged.operation != StagedLifecycleOperation::Trash
        {
            return Err(mk_err(
                StatusCode::BAD_REQUEST,
                "content_lifecycle_denied",
                "Restore and purge confirmation actions cannot combine with content_save writes."
                    .into(),
            ));
        }

        let mut saved_records = Vec::with_capacity(exec_out.staged_content_commands.len());
        let mut last_receipt: Option<EntryCommitReceipt> = None;
        let mut merged_projection = crate::storage::entry_lifecycle::ProjectionOutcome::NotNeeded;
        if has_content_saves {
            for mut cmd in exec_out.staged_content_commands {
                if !manifest.can_write_content_type(&cmd.type_key) {
                    return Err(mk_err(
                        StatusCode::FORBIDDEN,
                        "content_write_denied",
                        "The extension does not have permission to write this content type.".into(),
                    ));
                }
                let _ = &content_registry;
                let effective_schema = crate::storage::content::load_effective_content_schema(
                    &self.db_pool,
                    &cmd.type_key,
                )
                .await
                .map_err(|e| mk_err(e.0, "schema_load_failed", e.1.to_string()))?
                .ok_or_else(|| {
                    mk_err(
                        StatusCode::NOT_FOUND,
                        "content_type_not_found",
                        "Không tìm thấy loại nội dung.".into(),
                    )
                })?;

                let (schema, entry_input) = self
                    .prepare_validated_staged_entry_input(
                        owner_kind,
                        &manifest,
                        Some(&action_decl.capabilities),
                        actor,
                        actor_role,
                        &effective_schema,
                        &mut cmd,
                        &correlation_id,
                    )
                    .await?;
                let (hook_locale, hook_group_id) = match cmd.entry_id {
                    Some(entry_id) => {
                        match crate::storage::entries::get_entry_locale_and_group(
                            &self.db_pool,
                            &cmd.type_key,
                            entry_id,
                        )
                        .await
                        {
                            Ok(Some((existing_locale, group_id))) => {
                                if let Some(raw) = cmd.locale.as_deref()
                                    && raw.trim().to_ascii_lowercase() != existing_locale
                                {
                                    return Err(mk_err(
                                        StatusCode::BAD_REQUEST,
                                        "locale_immutable",
                                        "Không thể đổi ngôn ngữ của nội dung đã tạo.".into(),
                                    ));
                                }
                                (Some(existing_locale), Some(group_id))
                            }
                            Ok(None) => (cmd.locale.clone(), None),
                            Err(err) => {
                                return Err(mk_err(
                                    err.0,
                                    "entry_lookup_failed",
                                    err.1.to_string(),
                                ));
                            }
                        }
                    }
                    None => {
                        let effective_locale = crate::storage::settings::resolve_requested_locale(
                            &self.db_pool,
                            cmd.locale.as_deref(),
                        )
                        .await
                        .map_err(|err| mk_err(err.0, "invalid_locale", err.1.to_string()))?;
                        (Some(effective_locale), None)
                    }
                };
                let operation = if cmd.entry_id.is_some() {
                    "update"
                } else {
                    "create"
                };
                let candidate = serde_json::json!({
                    "operation": operation,
                    "type_key": &cmd.type_key,
                    "entry_id": cmd.entry_id,
                    "expected_version": cmd.expected_version,
                    "locale": hook_locale,
                    "translation_group_id": hook_group_id,
                    "title": &entry_input.title,
                    "slug": &entry_input.slug,
                    "candidate_values": &entry_input.values,
                    "term_ids": &entry_input.term_ids,
                });
                if let Err(veto) = hooks
                    .dispatch_content_before_save_for_actor(&cmd.type_key, actor_role, candidate)
                    .await
                {
                    return Err((
                        StatusCode::UNPROCESSABLE_ENTITY,
                        PluginRunResponse {
                            core_origin: veto.core_origin,
                            success: false,
                            data: serde_json::to_value(&veto).ok(),
                            error: Some(veto.message),
                            code: Some(veto.code),
                            correlation_id,
                            confirmation: None,
                        },
                    ));
                }
                let fence = crate::storage::entries::PluginActionFence {
                    owner_fence: owner_fence.clone(),
                    required_role: action_decl.required_role.clone(),
                };
                let version_before = cmd.expected_version;
                let saved_res = match cmd.entry_id {
                    Some(entry_id) => {
                        let expected_ver = cmd.expected_version.ok_or_else(|| {
                            mk_err(
                                StatusCode::PRECONDITION_REQUIRED,
                                "missing_expected_version",
                                "Updating content requires expected_version.".into(),
                            )
                        })?;
                        crate::storage::entries::update_entry_with_fence(
                            &self.db_pool,
                            actor,
                            &cmd.type_key,
                            &schema,
                            entry_id,
                            expected_ver,
                            &entry_input,
                            Some(&fence),
                        )
                        .await
                    }
                    None => {
                        crate::storage::entries::create_entry_with_fence(
                            &self.db_pool,
                            actor,
                            &cmd.type_key,
                            &schema,
                            &entry_input,
                            Some(&fence),
                        )
                        .await
                    }
                };
                let record = match saved_res {
                    Ok(r) => r,
                    Err(err) => {
                        return Err(mk_err(err.0, "content_commit_fenced", err.1.to_string()));
                    }
                };
                let projection = crate::storage::entry_lifecycle::recompute_projections_nonfatal(
                    &self.db_pool,
                    hooks,
                    record.id,
                    true,
                )
                .await;
                merged_projection = match (&merged_projection, &projection) {
                    (crate::storage::entry_lifecycle::ProjectionOutcome::Failed { .. }, _) => {
                        merged_projection
                    }
                    (_, crate::storage::entry_lifecycle::ProjectionOutcome::Failed { .. }) => {
                        projection
                    }
                    (crate::storage::entry_lifecycle::ProjectionOutcome::Current, _)
                    | (_, crate::storage::entry_lifecycle::ProjectionOutcome::Current) => {
                        crate::storage::entry_lifecycle::ProjectionOutcome::Current
                    }
                    _ => crate::storage::entry_lifecycle::ProjectionOutcome::NotNeeded,
                };
                hooks
                    .dispatch_content_after_save_for_actor(
                        &cmd.type_key,
                        actor_role,
                        serde_json::to_value(&record).unwrap_or_default(),
                    )
                    .await;
                last_receipt = Some(EntryCommitReceipt {
                    operation: EntryMutationKind::Save,
                    id: record.id,
                    type_key: record.content_type_key.clone(),
                    locale: record.locale.clone(),
                    translation_group_id: record.translation_group_id.clone(),
                    version_before,
                    version_after: Some(record.version),
                    publication_before: None,
                    publication_after: Some(record.publication_status.clone()),
                    trashed_at: None,
                    published_at: record.published_at.clone(),
                    detached_parent_id: None,
                });
                saved_records.push(record);
            }
        }
        if let Some(staged) = exec_out.staged_lifecycle_command {
            // Exhaustive conversion from wire StagedLifecycleOperation to storage LifecycleOperation.
            let domain_op = match staged.operation {
                StagedLifecycleOperation::Trash => LifecycleOperation::Trash,
                StagedLifecycleOperation::Restore => LifecycleOperation::Restore,
                StagedLifecycleOperation::Purge => LifecycleOperation::Purge,
            };
            let (required_cap, has_manifest_grant) = match domain_op {
                LifecycleOperation::Trash => (
                    "content_delete",
                    manifest.can_delete_content_type(&staged.type_key),
                ),
                LifecycleOperation::Restore => (
                    "content_restore",
                    manifest.can_restore_content_type(&staged.type_key),
                ),
                LifecycleOperation::Purge => (
                    "content_purge",
                    manifest.can_purge_content_type(&staged.type_key),
                ),
            };
            if !action_decl.capabilities.iter().any(|c| c == required_cap) || !has_manifest_grant {
                return Err(mk_err(
                    StatusCode::FORBIDDEN,
                    "content_lifecycle_denied",
                    format!(
                        "The extension does not have permission '{required_cap}' for this content type."
                    ),
                ));
            }
            if domain_op == LifecycleOperation::Purge && actor.user.role != crate::auth::Role::Admin
            {
                return Err(mk_err(
                    StatusCode::FORBIDDEN,
                    "entry_purge_forbidden",
                    "Only administrators may permanently delete content.".into(),
                ));
            }
            let command = LifecycleCommand {
                operation: domain_op,
                type_key: staged.type_key.clone(),
                entry_id: staged.entry_id,
                expected_version: staged.expected_version,
            };
            let fence = crate::storage::entries::PluginActionFence {
                owner_fence: owner_fence.clone(),
                required_role: action_decl.required_role.clone(),
            };
            match domain_op {
                LifecycleOperation::Trash => {
                    let authority = LifecycleAuthority {
                        session: actor,
                        plugin_fence: Some(&fence),
                        confirmation: LifecycleConfirmationEvidence::None,
                        scope: LifecycleScope::Ordinary,
                    };
                    let receipt = crate::storage::entry_lifecycle::execute_lifecycle_transition(
                        &self.db_pool,
                        &command,
                        &authority,
                    )
                    .await
                    .map_err(|err| {
                        mk_err(err.0, map_lifecycle_api_error_code(&err), err.1.to_string())
                    })?;
                    plugin_storage::record_owner_execution_result(
                        &self.db_pool,
                        owner_kind,
                        &owner_id,
                        &correlation_id,
                        "info",
                        "Thực thi action thành công",
                        None,
                    )
                    .await;
                    let mut payload = serde_json::json!({
                        "output": exec_out.output,
                        "deleted_entry_id": receipt.id,
                        "deleted_type_key": receipt.type_key,
                        "lifecycle": lifecycle_data_value(&receipt, "trash"),
                    });
                    if !saved_records.is_empty()
                        && let Some(obj) = payload.as_object_mut()
                    {
                        if let Some(last) = saved_records.last() {
                            obj.insert(
                                "entry".into(),
                                serde_json::to_value(last).unwrap_or_default(),
                            );
                        }
                        obj.insert(
                            "entries".into(),
                            serde_json::to_value(&saved_records).unwrap_or_default(),
                        );
                    }
                    return Ok(ActionCommitOutcome {
                        response: PluginRunResponse {
                            core_origin: true,
                            success: true,
                            data: Some(payload),
                            error: None,
                            code: None,
                            correlation_id,
                            confirmation: None,
                        },
                        committed: Some(receipt),
                        secondary: SecondaryOutcome {
                            projection: merged_projection,
                            hook_enqueued: 0,
                            hook_dropped: 0,
                        },
                    });
                }
                LifecycleOperation::Restore | LifecycleOperation::Purge => {
                    let preview =
                        crate::storage::entry_lifecycle::preflight_plugin_lifecycle_confirmation(
                            &self.db_pool,
                            actor,
                            &command,
                            &fence,
                        )
                        .await
                        .map_err(|err| {
                            mk_err(err.0, map_lifecycle_api_error_code(&err), err.1.to_string())
                        })?;
                    if !preview.needs_confirmation {
                        let authority = LifecycleAuthority {
                            session: actor,
                            plugin_fence: Some(&fence),
                            confirmation: LifecycleConfirmationEvidence::None,
                            scope: LifecycleScope::Ordinary,
                        };
                        let receipt =
                            crate::storage::entry_lifecycle::execute_lifecycle_transition(
                                &self.db_pool,
                                &command,
                                &authority,
                            )
                            .await
                            .map_err(|err| {
                                mk_err(err.0, map_lifecycle_api_error_code(&err), err.1.to_string())
                            })?;
                        let projection =
                            crate::storage::entry_lifecycle::recompute_projections_nonfatal(
                                &self.db_pool,
                                hooks,
                                receipt.id,
                                receipt.publication_after.as_deref() == Some("published"),
                            )
                            .await;
                        plugin_storage::record_owner_execution_result(
                            &self.db_pool,
                            owner_kind,
                            &owner_id,
                            &correlation_id,
                            "info",
                            "Thực thi action thành công",
                            None,
                        )
                        .await;
                        return Ok(ActionCommitOutcome {
                            response: PluginRunResponse {
                                core_origin: true,
                                success: true,
                                data: Some(serde_json::json!({
                                    "output": exec_out.output,
                                    "lifecycle": lifecycle_data_value(&receipt, "restore"),
                                })),
                                error: None,
                                code: None,
                                correlation_id,
                                confirmation: None,
                            },
                            committed: Some(receipt),
                            secondary: SecondaryOutcome {
                                projection,
                                hook_enqueued: 0,
                                hook_dropped: 0,
                            },
                        });
                    }
                    // Purge or immediate-mode public Restore requires explicit host-owned confirmation
                    // (scoped to Plugin actions).
                    let OwnerFence::Plugin {
                        expected_generation: revision_generation,
                        ..
                    } = owner_fence
                    else {
                        return Err(mk_err(
                            StatusCode::FORBIDDEN,
                            "content_lifecycle_denied",
                            "Lifecycle operation confirmation is only supported for declared plugins.".into(),
                        ));
                    };
                    let site_id = crate::storage::auth::compute_site_instance_id(&self.db_pool)
                        .await
                        .unwrap_or_else(|| "default-site".into());
                    let display = self
                        .confirmation_store
                        .insert(
                            maintenance_epoch,
                            NewPendingConfirmation {
                                command,
                                site_id,
                                session_token_hash: actor.token_hash.clone(),
                                actor_id: actor.user.id,
                                actor_role: actor.user.role,
                                plugin_id: owner_id.clone(),
                                action_id: action_id.to_string(),
                                expected_generation: revision_generation,
                                origin,
                                correlation_id: correlation_id.clone(),
                                initiating_maintenance_epoch: maintenance_epoch,
                                locale: preview.locale,
                                title: preview.title,
                                slug: preview.slug,
                            },
                        )
                        .map_err(|err| match err {
                            ConfirmationStoreError::ScopeAlreadyPending => mk_err(
                                StatusCode::CONFLICT,
                                "confirmation_pending_limit",
                                "There is already a pending confirmation request for this session and action.".into(),
                            ),
                            ConfirmationStoreError::GlobalCapacityReached => mk_err(
                                StatusCode::TOO_MANY_REQUESTS,
                                "confirmation_capacity_reached",
                                "Too many pending confirmation requests on the system; please try again later.".into(),
                            ),
                            ConfirmationStoreError::ItemTooLarge => mk_err(
                                StatusCode::PAYLOAD_TOO_LARGE,
                                "confirmation_too_large",
                                "Confirmation data exceeds the allowed limit.".into(),
                            ),
                            ConfirmationStoreError::LockPoisoned => mk_err(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                "confirmation_store_error",
                                "Internal confirmation store error.".into(),
                            ),
                        })?;
                    let prompt_msg = if domain_op == LifecycleOperation::Purge {
                        "Permanently deleting content requires explicit confirmation from an Administrator that it cannot be undone."
                    } else {
                        "Restoring content in immediate-save mode makes it public immediately; explicit confirmation is required."
                    };
                    return Err((
                        StatusCode::CONFLICT,
                        PluginRunResponse {
                            core_origin: true,
                            success: false,
                            data: None,
                            error: Some(prompt_msg.into()),
                            code: Some("confirmation_required".into()),
                            correlation_id,
                            confirmation: Some(display),
                        },
                    ));
                }
            }
        }
        plugin_storage::record_owner_execution_result(
            &self.db_pool,
            owner_kind,
            &owner_id,
            &correlation_id,
            "info",
            "Thực thi action thành công",
            None,
        )
        .await;
        let data = if saved_records.len() == 1 {
            serde_json::json!({
                "output": exec_out.output,
                "entry": &saved_records[0],
            })
        } else if !saved_records.is_empty() {
            serde_json::json!({
                "output": exec_out.output,
                "entry": saved_records.last(),
                "entries": saved_records,
            })
        } else {
            exec_out.output
        };
        Ok(ActionCommitOutcome {
            response: PluginRunResponse {
                core_origin: true,
                success: true,
                data: Some(data),
                error: None,
                code: None,
                correlation_id,
                confirmation: None,
            },
            committed: last_receipt,
            secondary: SecondaryOutcome {
                projection: merged_projection,
                hook_enqueued: 0,
                hook_dropped: 0,
            },
        })
    }
}
