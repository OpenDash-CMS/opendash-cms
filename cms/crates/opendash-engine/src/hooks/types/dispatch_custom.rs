use super::*;
use crate::plugin::host_ops::{MAX_CUSTOM_HOOK_DEPTH, RuntimeOwner};

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn child_exec_mode(caller_mode: HookExecutionMode) -> HookExecutionMode {
    if caller_mode == HookExecutionMode::RouteGet {
        HookExecutionMode::RouteGet
    } else {
        HookExecutionMode::Standard
    }
}

impl HookDispatcher {
    pub fn temp_uploads(&self) -> &Arc<crate::plugin::temp_uploads::TempUploadStore> {
        self.plugin_manager.temp_uploads()
    }

    pub fn shared_new(plugin_manager: Arc<PluginManager>) -> Arc<Self> {
        let arc = Arc::new(Self::new(plugin_manager));
        arc.plugin_manager.attach_dispatcher(&arc);
        arc
    }

    pub fn shared_with_async_queue(
        plugin_manager: Arc<PluginManager>,
        maintenance_cancel_rx: tokio::sync::watch::Receiver<bool>,
        shutdown_rx: tokio::sync::watch::Receiver<bool>,
    ) -> Arc<Self> {
        let arc = Arc::new(Self::with_async_queue(
            plugin_manager,
            maintenance_cancel_rx,
            shutdown_rx,
        ));
        arc.plugin_manager.attach_dispatcher(&arc);
        arc
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn emit_custom_hook(
        &self,
        emitter: &RuntimeOwner,
        event: &str,
        payload: Value,
        principal: ExecutionPrincipal,
        caller_mode: HookExecutionMode,
        caller_depth: u8,
        caller_remaining: Option<Duration>,
    ) -> Result<Value, String> {
        if !opendash_core::hooks::valid_custom_hook_name(event) {
            return Err("invalid_custom_hook_name".to_owned());
        }
        if caller_depth >= MAX_CUSTOM_HOOK_DEPTH {
            return Err(
                "recursion_limit_exceeded: maximum custom hook nesting depth (4) exceeded."
                    .to_owned(),
            );
        }

        let subs = self
            .plugin_manager
            .owner_custom_hook_subscriptions(event)
            .await?;
        if subs.is_empty() {
            return Ok(serde_json::json!({ "dispatched": 0, "results": [] }));
        }

        let mut enriched_payload = payload;
        if let Value::Object(ref mut map) = enriched_payload {
            map.insert(
                "emitter_plugin_id".to_owned(),
                Value::String(emitter.id.clone()),
            );
        }
        let child_mode = child_exec_mode(caller_mode);
        let next_depth = caller_depth + 1;
        let deadline = Instant::now() + caller_remaining.unwrap_or(Duration::from_secs(10));
        let mut results = Vec::new();

        for (index, sub) in subs.into_iter().enumerate() {
            if index >= MAX_HANDLERS {
                results.push(serde_json::json!({
                    "owner": sub.owner.id,
                    "ok": false,
                    "error": "Hook handler limit exceeded",
                }));
                break;
            }
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                results.push(serde_json::json!({
                    "owner": sub.owner.id,
                    "ok": false,
                    "error": "Custom hook budget exhausted",
                }));
                break;
            }
            let corr_id = format!("evt_{}", generate_random_token());
            match self
                .plugin_manager
                .run_owner_custom_dispatch(
                    &sub.owner,
                    EnvelopeKind::Hook,
                    event,
                    now_millis(),
                    corr_id.clone(),
                    None,
                    principal,
                    next_depth,
                    enriched_payload.clone(),
                    child_mode,
                    Some(rem),
                )
                .await
            {
                Ok(resp) => {
                    results.push(serde_json::json!({
                        "owner": sub.owner.id,
                        "ok": true,
                        "data": resp.data,
                    }));
                }
                Err((_, resp)) => {
                    let msg = resp
                        .error
                        .unwrap_or_else(|| "Custom hook failed".to_owned());
                    self.plugin_manager
                        .record_owner_hook_failure(&sub.owner, &corr_id, &msg)
                        .await;
                    results.push(serde_json::json!({
                        "owner": sub.owner.id,
                        "ok": false,
                        "error": msg,
                    }));
                }
            }
        }

        Ok(serde_json::json!({
            "dispatched": results.len(),
            "results": results,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn apply_custom_filters(
        &self,
        emitter: &RuntimeOwner,
        filter_name: &str,
        initial_value: Value,
        context: Option<Value>,
        principal: ExecutionPrincipal,
        caller_mode: HookExecutionMode,
        caller_depth: u8,
        caller_remaining: Option<Duration>,
    ) -> Result<Value, String> {
        if !opendash_core::hooks::valid_custom_filter_name(filter_name) {
            return Err("invalid_custom_filter_name".to_owned());
        }
        if caller_depth >= MAX_CUSTOM_HOOK_DEPTH {
            return Err(
                "recursion_limit_exceeded: maximum custom hook nesting depth (4) exceeded."
                    .to_owned(),
            );
        }

        let subs = self
            .plugin_manager
            .owner_custom_filter_subscriptions(filter_name)
            .await?;
        if subs.is_empty() {
            return Ok(initial_value);
        }

        let child_mode = child_exec_mode(caller_mode);
        let next_depth = caller_depth + 1;
        let deadline = Instant::now() + caller_remaining.unwrap_or(Duration::from_secs(10));
        let mut current = initial_value;
        let ctx_val = context.unwrap_or(Value::Null);

        for (index, sub) in subs.into_iter().enumerate() {
            if index >= MAX_HANDLERS {
                break;
            }
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                break;
            }
            let corr_id = format!("flt_{}", generate_random_token());
            let payload = serde_json::json!({
                "value": current,
                "context": ctx_val,
                "emitter_plugin_id": emitter.id,
            });
            match self
                .plugin_manager
                .run_owner_custom_dispatch(
                    &sub.owner,
                    EnvelopeKind::Filter,
                    filter_name,
                    now_millis(),
                    corr_id.clone(),
                    None,
                    principal,
                    next_depth,
                    payload,
                    child_mode,
                    Some(rem),
                )
                .await
            {
                Ok(resp) => {
                    if let Some(next_val) = resp.data {
                        current = next_val;
                    }
                }
                Err((_, resp)) => {
                    let msg = resp
                        .error
                        .unwrap_or_else(|| "Custom filter failed".to_owned());
                    self.plugin_manager
                        .record_owner_hook_failure(&sub.owner, &corr_id, &msg)
                        .await;
                }
            }
        }

        Ok(current)
    }

    pub fn spawn_commerce_custom_hook(
        self: &Arc<Self>,
        event: &'static str,
        payload: Value,
        lease: crate::operations::MutationLease,
    ) {
        self.spawn_commerce_custom_hook_with_depth(event, payload, 0, lease);
    }

    pub fn spawn_commerce_custom_hook_with_depth(
        self: &Arc<Self>,
        event: &'static str,
        payload: Value,
        caller_depth: u8,
        lease: crate::operations::MutationLease,
    ) {
        if caller_depth >= MAX_CUSTOM_HOOK_DEPTH {
            return;
        }
        let dispatcher = Arc::clone(self);
        tokio::spawn(async move {
            let _lease = lease;
            let owner = crate::plugin::host_ops::RuntimeOwner {
                kind: opendash_core::hooks::ExtensionOwnerKind::Plugin,
                id: "commerce".to_owned(),
            };
            let _ = dispatcher
                .emit_custom_hook(
                    &owner,
                    event,
                    payload,
                    ExecutionPrincipal::System,
                    HookExecutionMode::AsyncPostCommit,
                    caller_depth,
                    Some(Duration::from_secs(5)),
                )
                .await;
        });
    }

    pub async fn apply_commerce_custom_filter(
        &self,
        filter_name: &'static str,
        initial_value: Value,
        context: Value,
    ) -> Value {
        self.apply_commerce_custom_filter_with_timeout(
            filter_name,
            initial_value,
            context,
            Duration::from_secs(2),
        )
        .await
    }

    pub async fn apply_commerce_custom_filter_with_timeout(
        &self,
        filter_name: &'static str,
        initial_value: Value,
        context: Value,
        timeout: Duration,
    ) -> Value {
        let owner = crate::plugin::host_ops::RuntimeOwner {
            kind: opendash_core::hooks::ExtensionOwnerKind::Plugin,
            id: "commerce".to_owned(),
        };
        self.apply_custom_filters(
            &owner,
            filter_name,
            initial_value.clone(),
            Some(context),
            ExecutionPrincipal::Public,
            HookExecutionMode::RoutePost,
            0,
            Some(timeout),
        )
        .await
        .unwrap_or(initial_value)
    }
}
