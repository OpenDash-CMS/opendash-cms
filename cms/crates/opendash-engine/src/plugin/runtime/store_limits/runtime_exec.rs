use super::*;

impl PluginRuntime {
    pub fn new() -> Self {
        let secrets_root = crate::paths::SitePaths::from_env()
            .map(|p| p.secrets_dir())
            .unwrap_or_else(|_| std::env::temp_dir().join("opendash_secrets_default"));
        Self::with_secrets_root(secrets_root)
    }

    pub fn with_secrets_root(secrets_root: PathBuf) -> Self {
        let db_root = secrets_root
            .parent()
            .unwrap_or(&secrets_root)
            .join("plugins");
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        Self {
            engine,
            admin_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_INVOCATIONS)),
            background_public_semaphore: Arc::new(Semaphore::new(
                MAX_BACKGROUND_PUBLIC_INVOCATIONS,
            )),
            public_render_semaphore: Arc::new(Semaphore::new(MAX_PUBLIC_RENDER_INVOCATIONS)),
            nested_custom_hook_semaphore: Arc::new(Semaphore::new(
                MAX_NESTED_CUSTOM_HOOK_INVOCATIONS,
            )),
            active_workers: Arc::new(AtomicUsize::new(0)),
            job_wakeup: Arc::new(tokio::sync::Notify::new()),
            plugin_drain_state: Arc::new(std::sync::Mutex::new(PluginDrainState::default())),
            plugin_drain_notify: Arc::new(tokio::sync::Notify::new()),
            secrets_root,
            plugins_root: None,
            themes_root: None,
            plugin_db: Arc::new(crate::storage::plugin_db::PluginDbManager::new(db_root)),
            smtp_service: None,
            hook_dispatcher: None,
            temp_uploads: None,
            media_store: None,
            coordinator: None,
            recovery: None,
            public_origin: None,
            worker_pool: Arc::new(crate::plugin::runtime::WarmWorkerPool::new()),
        }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn active_workers(&self) -> usize {
        self.active_workers.load(Ordering::SeqCst)
    }

    pub fn semaphore(&self) -> &Arc<Semaphore> {
        &self.admin_semaphore
    }

    pub fn background_public_semaphore(&self) -> &Arc<Semaphore> {
        &self.background_public_semaphore
    }

    pub fn public_render_semaphore(&self) -> &Arc<Semaphore> {
        &self.public_render_semaphore
    }

    pub async fn run_plugin(
        &self,
        wasm_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
    ) -> Result<Value, PluginError> {
        self.run_plugin_with_generation(
            wasm_bytes,
            manifest,
            input,
            db_pool,
            correlation_id,
            allow_loopback,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_plugin_with_generation(
        &self,
        wasm_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
        expected_generation: Option<i64>,
    ) -> Result<Value, PluginError> {
        self.run_plugin_with_mode(
            wasm_bytes,
            manifest,
            input,
            db_pool,
            correlation_id,
            allow_loopback,
            expected_generation,
            HookExecutionMode::Standard,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_plugin_with_mode(
        &self,
        wasm_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
        expected_generation: Option<i64>,
        execution_mode: HookExecutionMode,
        timeout_override: Option<Duration>,
    ) -> Result<Value, PluginError> {
        self.run_plugin_action(
            wasm_bytes,
            manifest,
            input,
            db_pool,
            correlation_id,
            allow_loopback,
            expected_generation,
            execution_mode,
            timeout_override,
            None,
            None,
        )
        .await
        .map(|res| res.output)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_plugin_action(
        &self,
        wasm_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
        expected_generation: Option<i64>,
        execution_mode: HookExecutionMode,
        timeout_override: Option<Duration>,
        action_capabilities: Option<Vec<String>>,
        actor_fence: Option<ActionActorFence>,
    ) -> Result<ActionExecutionOutput, PluginError> {
        self.run_plugin_action_with_principal(
            wasm_bytes,
            manifest,
            input,
            db_pool,
            correlation_id,
            allow_loopback,
            expected_generation,
            execution_mode,
            ExecutionPrincipal::Admin,
            timeout_override,
            action_capabilities,
            actor_fence,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_plugin_action_with_principal(
        &self,
        wasm_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
        expected_generation: Option<i64>,
        execution_mode: HookExecutionMode,
        principal: ExecutionPrincipal,
        timeout_override: Option<Duration>,
        action_capabilities: Option<Vec<String>>,
        actor_fence: Option<ActionActorFence>,
    ) -> Result<ActionExecutionOutput, PluginError> {
        let runtime_kind = manifest.runtime_kind();
        let owner_fence = expected_generation.map(|expected_generation| OwnerFence::Plugin {
            plugin_id: manifest.id.clone(),
            expected_generation,
        });
        self.run_owner_action_with_principal(
            ExtensionOwnerKind::Plugin,
            runtime_kind,
            wasm_bytes,
            manifest,
            input,
            db_pool,
            correlation_id,
            allow_loopback,
            owner_fence,
            execution_mode,
            principal,
            timeout_override,
            action_capabilities,
            actor_fence,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_owner_action_with_principal(
        &self,
        owner_kind: ExtensionOwnerKind,
        runtime_kind: ExtensionRuntimeKind,
        code_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
        owner_fence: Option<OwnerFence>,
        execution_mode: HookExecutionMode,
        principal: ExecutionPrincipal,
        timeout_override: Option<Duration>,
        action_capabilities: Option<Vec<String>>,
        actor_fence: Option<ActionActorFence>,
    ) -> Result<ActionExecutionOutput, PluginError> {
        self.run_owner_action_with_extras(
            owner_kind,
            runtime_kind,
            code_bytes,
            manifest,
            input,
            db_pool,
            correlation_id,
            allow_loopback,
            owner_fence,
            execution_mode,
            principal,
            timeout_override,
            action_capabilities,
            actor_fence,
            RuntimeExecExtras::default(),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn run_owner_action_with_extras(
        &self,
        owner_kind: ExtensionOwnerKind,
        runtime_kind: ExtensionRuntimeKind,
        code_bytes: Vec<u8>,
        manifest: PluginManifest,
        input: Value,
        db_pool: SqlitePool,
        correlation_id: String,
        allow_loopback: bool,
        owner_fence: Option<OwnerFence>,
        execution_mode: HookExecutionMode,
        principal: ExecutionPrincipal,
        timeout_override: Option<Duration>,
        action_capabilities: Option<Vec<String>>,
        actor_fence: Option<ActionActorFence>,
        extras: RuntimeExecExtras,
    ) -> Result<ActionExecutionOutput, PluginError> {
        let _plugin_exec_guard = self.acquire_plugin_exec_guard(owner_kind, &manifest.id)?;
        let cancellation_token = Arc::new(AtomicBool::new(false));

        // Respect global 10-worker ceiling; nested custom hooks/filters (depth > 0) use the dedicated 8-permit pool.
        let permit = if extras.dispatch_depth > 0 {
            match self
                .nested_custom_hook_semaphore
                .clone()
                .try_acquire_owned()
            {
                Ok(p) => p,
                Err(_) => return Err(PluginError::ConcurrencyLimit),
            }
        } else if matches!(
            execution_mode,
            HookExecutionMode::FilterRender | HookExecutionMode::RouteGet
        ) {
            match tokio::time::timeout(
                PUBLIC_RENDER_SEMAPHORE_WAIT,
                self.public_render_semaphore.clone().acquire_owned(),
            )
            .await
            {
                Ok(Ok(p)) => p,
                _ => return Err(PluginError::ConcurrencyLimit),
            }
        } else {
            let target_sem = match execution_mode {
                HookExecutionMode::AsyncPostCommit
                | HookExecutionMode::FilterContactBeforeSubmit => &self.background_public_semaphore,
                HookExecutionMode::RoutePost | HookExecutionMode::Standard
                    if principal == ExecutionPrincipal::Public =>
                {
                    &self.background_public_semaphore
                }
                _ => &self.admin_semaphore,
            };
            match target_sem.clone().try_acquire_owned() {
                Ok(p) => p,
                Err(_) => return Err(PluginError::ConcurrencyLimit),
            }
        };

        let start = Instant::now();
        let effective_budget = timeout_override
            .unwrap_or(INVOCATION_DEADLINE)
            .min(INVOCATION_DEADLINE);
        let deadline = start + effective_budget;
        let remaining = effective_budget;

        let (pool_gen, pooled_worker, to_evict) =
            self.worker_pool.acquire_for_blocking(&manifest.id);
        let worker_pool_clone = Arc::clone(&self.worker_pool);

        let child_ref = Arc::new(std::sync::Mutex::new(None));
        let worker_thread_ref = Arc::new(std::sync::Mutex::new(None));
        self.active_workers.fetch_add(1, Ordering::SeqCst);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let mut guard = ProcessGuard {
            child: Arc::clone(&child_ref),
            worker_thread: Arc::clone(&worker_thread_ref),
            active_workers: Arc::clone(&self.active_workers),
            cancellation_token: Arc::clone(&cancellation_token),
            cancel_tx,
            permit: Some(permit),
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        let correlation_for_log = correlation_id.clone();
        let job_enqueued_flag = Arc::new(AtomicBool::new(false));
        let exec_params = crate::plugin::runtime::worker_pool::WorkerExecParams {
            owner_kind,
            runtime_kind,
            code_bytes,
            manifest: manifest.clone(),
            input,
            db_pool: db_pool.clone(),
            secrets_root: self.secrets_root.clone(),
            plugins_root: self.plugins_root.clone(),
            themes_root: self.themes_root.clone(),
            plugin_db: Arc::clone(&self.plugin_db),
            smtp_service: self.smtp_service.clone(),
            correlation_id,
            allow_loopback,
            execution_mode,
            principal,
            action_capabilities: action_capabilities.clone(),
            dispatch_depth: extras.dispatch_depth,
            actor_user_id: actor_fence.as_ref().map(|f| f.user_id),
            upload_scope_id: extras.upload_scope_id,
            has_active_mutation_lease: extras.has_active_mutation_lease,
            active_mutation_lease: extras.active_mutation_lease,
            hook_dispatcher: self.hook_dispatcher.clone(),
            temp_uploads: self.temp_uploads.clone(),
            media_store: self.media_store.clone(),
            coordinator: self.coordinator.clone(),
            recovery: self.recovery.clone(),
            public_origin: self.public_origin.clone(),
            job_enqueued_flag: Arc::clone(&job_enqueued_flag),
            remaining,
            deadline,
            tokio_handle: tokio::runtime::Handle::current(),
            cancellation_token: Arc::clone(&cancellation_token),
            cancel_watch: cancel_rx,
            active_child_ref: Arc::clone(&child_ref),
        };
        let worker_name = format!("plugin-worker-{}", manifest.id);
        let thread_handle = std::thread::Builder::new()
            .name(worker_name)
            .spawn(move || {
                let res =
                    worker_pool_clone.run_blocking(pool_gen, pooled_worker, to_evict, exec_params);
                let _ = tx.send(res);
            })
            .map_err(|e| PluginError::Internal(format!("Could not create worker thread: {e}")))?;

        if let Ok(mut lock) = worker_thread_ref.lock() {
            *lock = Some(thread_handle);
        }

        let worker_res = match tokio::time::timeout(remaining, rx).await {
            Ok(Ok(res)) => match res {
                Ok(exec_res) => {
                    if let Ok(mut lock) = guard.child.lock() {
                        let _ = lock.take();
                    }
                    exec_res
                }
                Err(err) => {
                    guard.cleanup();
                    return Err(err);
                }
            },
            Ok(Err(_)) => {
                guard.cleanup();
                return Err(PluginError::Trap(
                    "Worker process or thread terminated unexpectedly".into(),
                ));
            }
            Err(_) => {
                guard.cleanup();
                return Err(PluginError::Timeout);
            }
        };

        let output_val = worker_res.output.unwrap_or(Value::Null);
        let staged_kv = worker_res.staged_kv;
        let staged_logs = worker_res.staged_logs;
        let staged_content = worker_res.staged_content_commands;
        let staged_lifecycle = worker_res.staged_lifecycle_command;

        let content_write_allowed = matches!(
            execution_mode,
            HookExecutionMode::Standard | HookExecutionMode::RoutePost
        ) && principal != ExecutionPrincipal::Public;
        if (!staged_content.is_empty() || staged_lifecycle.is_some()) && !content_write_allowed {
            guard.cleanup();
            return Err(PluginError::InvalidOutput(
                "Content writes/deletions are forbidden outside action mode.".into(),
            ));
        }
        if let Some(ref cmd) = staged_lifecycle
            && matches!(
                cmd.operation,
                host_ops::StagedLifecycleOperation::Restore
                    | host_ops::StagedLifecycleOperation::Purge
            )
            && (action_capabilities.is_none()
                || !staged_content.is_empty()
                || !staged_kv.is_empty())
        {
            guard.cleanup();
            return Err(PluginError::InvalidOutput(
                "content_restore and content_purge are only permitted through isolated declared actions."
                    .into(),
            ));
        }

        if !staged_kv.is_empty()
            && !matches!(
                execution_mode,
                HookExecutionMode::Standard
                    | HookExecutionMode::AsyncPostCommit
                    | HookExecutionMode::RoutePost
            )
        {
            guard.cleanup();
            return Err(PluginError::InvalidOutput(
                "KV writes/deletions are forbidden in synchronous hooks/filters.".into(),
            ));
        }

        if !staged_logs.is_empty() && execution_mode == HookExecutionMode::FilterContactBeforeSubmit
        {
            guard.cleanup();
            return Err(PluginError::InvalidOutput(
                "Logging is forbidden in filter:contact/before_submit.".into(),
            ));
        }

        if !matches!(
            execution_mode,
            HookExecutionMode::FilterRender | HookExecutionMode::RouteGet
        ) && (!staged_kv.is_empty() || !staged_logs.is_empty())
        {
            let had_kv_writes = !staged_kv.is_empty();
            if cancellation_token.load(Ordering::Relaxed) || Instant::now() >= deadline {
                guard.cleanup();
                return Err(PluginError::Timeout);
            }

            let remaining_commit = deadline.saturating_duration_since(Instant::now());
            if remaining_commit < Duration::from_millis(50) {
                guard.cleanup();
                return Err(PluginError::Timeout);
            }

            let pool_clone = db_pool.clone();
            let mut conn = match tokio::time::timeout(remaining_commit, pool_clone.acquire()).await
            {
                Ok(Ok(c)) => c,
                Ok(Err(e)) => {
                    guard.cleanup();
                    return Err(PluginError::Internal(format!(
                        "Could not obtain a database connection: {e}"
                    )));
                }
                Err(_) => {
                    guard.cleanup();
                    return Err(PluginError::Timeout);
                }
            };

            let initial_busy_timeout: i64 =
                plugin_kv::busy_timeout(&mut conn).await.unwrap_or(5000);

            let mut commit_guard = StagedCommitGuard {
                conn: Some(conn),
                _initial_busy_timeout: initial_busy_timeout,
                committed: false,
            };
            let conn = commit_guard.conn.as_mut().unwrap();
            let plugin_id = manifest.id;

            let cur_rem = deadline.saturating_duration_since(Instant::now());
            if cur_rem.is_zero() || cancellation_token.load(Ordering::Relaxed) {
                guard.cleanup();
                return Err(PluginError::Timeout);
            }

            let begin_budget_ms = cur_rem.as_millis().max(1);
            if let Err(e) = plugin_kv::set_busy_timeout(conn, begin_budget_ms as u128).await {
                guard.cleanup();
                return Err(PluginError::Internal(format!(
                    "Error setting busy_timeout: {e}"
                )));
            }

            if let Err(e) = plugin_kv::begin_immediate(conn).await {
                let _ = plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                guard.cleanup();
                let err_str = e.to_string();
                if err_str.contains("database is locked")
                    || err_str.contains("busy")
                    || Instant::now() >= deadline
                {
                    return Err(PluginError::Timeout);
                }
                return Err(PluginError::Internal(format!(
                    "Could not open transaction: {e}"
                )));
            }

            if let Some(ref fence) = owner_fence {
                let fence_check = match fence {
                    OwnerFence::Plugin {
                        plugin_id: fence_pid,
                        expected_generation,
                    } => {
                        plugin_storage::is_plugin_generation_active(
                            conn,
                            fence_pid,
                            *expected_generation,
                        )
                        .await
                    }
                    OwnerFence::Theme {
                        revision_id,
                        selection_version,
                        ..
                    } => {
                        plugin_storage::verify_active_theme_fence_in_tx(
                            conn,
                            revision_id,
                            *selection_version,
                        )
                        .await
                    }
                };
                match fence_check {
                    Ok(true) => {}
                    Ok(false) => {
                        let _ = plugin_kv::rollback(conn).await;
                        let _ =
                            plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                        guard.cleanup();
                        return Err(PluginError::Disabled);
                    }
                    Err(e) => {
                        let _ = plugin_kv::rollback(conn).await;
                        let _ =
                            plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                        guard.cleanup();
                        return Err(PluginError::Internal(format!(
                            "Extension fence check error: {e}"
                        )));
                    }
                }
            }

            if let Some(ref fence) = actor_fence {
                match plugin_storage::is_actor_role_active(
                    conn,
                    fence.user_id,
                    &fence.required_role,
                )
                .await
                {
                    Ok(true) => {}
                    Ok(false) => {
                        let _ = plugin_kv::rollback(conn).await;
                        let _ =
                            plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                        guard.cleanup();
                        return Err(PluginError::Internal(
                            "rbac_revoked: Account permissions have been revoked.".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = plugin_kv::rollback(conn).await;
                        let _ =
                            plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                        guard.cleanup();
                        return Err(PluginError::Internal(format!(
                            "Actor RBAC check error: {e}"
                        )));
                    }
                }
            }

            for (key, opt_val) in staged_kv {
                let cur_rem = deadline.saturating_duration_since(Instant::now());
                if cur_rem.is_zero() || cancellation_token.load(Ordering::Relaxed) {
                    let _ = plugin_kv::rollback(conn).await;
                    let _ = plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                    guard.cleanup();
                    return Err(PluginError::Timeout);
                }
                let op_budget_ms = cur_rem.as_millis().max(1);
                let _ = plugin_kv::set_busy_timeout(conn, op_budget_ms as u128).await;

                let write_res = match opt_val {
                    Some(val) => {
                        let val_str = match serde_json::to_string(&val) {
                            Ok(s) => s,
                            Err(e) => {
                                let _ = plugin_kv::rollback(conn).await;
                                let _ =
                                    plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128)
                                        .await;
                                guard.cleanup();
                                return Err(PluginError::Internal(format!(
                                    "Error serializing staged KV: {e}"
                                )));
                            }
                        };
                        plugin_kv::set_for_owner(conn, owner_kind, &plugin_id, &key, &val_str).await
                    }
                    None => plugin_kv::delete_for_owner(conn, owner_kind, &plugin_id, &key).await,
                };

                if let Err(e) = write_res {
                    let _ = plugin_kv::rollback(conn).await;
                    let _ = plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                    guard.cleanup();
                    let err_str = e.to_string();
                    if err_str.contains("database is locked")
                        || err_str.contains("busy")
                        || Instant::now() >= deadline
                    {
                        return Err(PluginError::Timeout);
                    }
                    return Err(PluginError::Internal(format!("Database write error: {e}")));
                }
            }

            for entry in staged_logs.into_iter().take(MAX_STAGED_LOGS) {
                let level = match entry.level.as_str() {
                    "warn" => "warn",
                    "error" => "error",
                    _ => "info",
                };
                let msg = opendash_core::hooks::sanitize_plain_text(
                    &entry.message,
                    MAX_LOG_MESSAGE_CHARS,
                );
                if let Err(e) = plugin_storage::insert_owner_log_in_conn(
                    conn,
                    owner_kind,
                    &plugin_id,
                    &correlation_for_log,
                    level,
                    &msg,
                )
                .await
                {
                    let _ = plugin_kv::rollback(conn).await;
                    let _ = plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                    guard.cleanup();
                    return Err(PluginError::Internal(format!(
                        "Error writing plugin_logs: {e}"
                    )));
                }
            }
            #[cfg(test)]
            {
                if TEST_STAGE_WRITE_PAUSE.load(Ordering::SeqCst) {
                    TEST_STAGE_WRITE_BARRIER_HIT.store(true, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                }
            }
            // --- COMMIT HANDOVER POINT ---
            if Instant::now() >= deadline || cancellation_token.load(Ordering::Relaxed) {
                let _ = plugin_kv::rollback(conn).await;
                let _ = plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
                guard.cleanup();
                return Err(PluginError::Timeout);
            }
            let cur_rem = deadline.saturating_duration_since(Instant::now());
            let commit_budget_ms = cur_rem.as_millis().max(1);
            let _ = plugin_kv::set_busy_timeout(conn, commit_budget_ms as u128).await;
            let commit_res = plugin_kv::commit(conn).await;
            let _ = plugin_kv::set_busy_timeout(conn, initial_busy_timeout as u128).await;
            match commit_res {
                Ok(_) => {
                    commit_guard.committed = true;
                    if had_kv_writes {
                        crate::cache::SiteCacheEpoch::global().bump();
                    }
                }
                Err(e) => {
                    let _ = plugin_kv::rollback(conn).await;
                    guard.cleanup();
                    let err_str = e.to_string();
                    if err_str.contains("database is locked")
                        || err_str.contains("busy")
                        || Instant::now() >= deadline
                    {
                        return Err(PluginError::Timeout);
                    }
                    return Err(PluginError::Internal(format!(
                        "Transaction commit error: {e}"
                    )));
                }
            }
        }
        guard.cleanup();
        if job_enqueued_flag.load(Ordering::Acquire) {
            self.job_wakeup.notify_one();
        }
        Ok(ActionExecutionOutput {
            output: output_val,
            staged_content_commands: staged_content,
            staged_lifecycle_command: staged_lifecycle,
        })
    }
}
