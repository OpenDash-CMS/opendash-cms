use super::*;
use crate::plugin::host_ops::{MAX_CUSTOM_HOOK_DEPTH, RuntimeOwner};

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn child_exec_mode(caller_mode: HookExecutionMode) -> HookExecutionMode {
    match caller_mode {
        HookExecutionMode::Standard => HookExecutionMode::Standard,
        HookExecutionMode::RoutePost => HookExecutionMode::RoutePost,
        HookExecutionMode::AsyncPostCommit => HookExecutionMode::AsyncPostCommit,
        HookExecutionMode::ContentAfterSave => HookExecutionMode::ContentAfterSave,
        HookExecutionMode::RouteGet => HookExecutionMode::RouteGet,
        other => other,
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
        mail_hook_depth: u8,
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
                    mail_hook_depth,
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
        mail_hook_depth: u8,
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
                    mail_hook_depth,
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
                    0,
                    Some(Duration::from_secs(10)),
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
            0,
            Some(timeout),
        )
        .await
        .unwrap_or(initial_value)
    }

    /// Returns whether any active healthy plugin or theme subscribes to `filter:commerce/cart_validation`.
    pub async fn has_commerce_cart_validation_subscribers(&self) -> bool {
        if self.plugin_manager.is_safe_mode() {
            return false;
        }
        !self
            .plugin_manager
            .owner_healthy_custom_filter_subscriptions("filter:commerce/cart_validation")
            .await
            .unwrap_or_default()
            .is_empty()
    }

    /// Runs `filter:commerce/cart_validation` in read-only isolated mode and maps rejections to 422.
    pub async fn apply_commerce_cart_validation_filter(
        &self,
        context: Value,
        locale: &str,
    ) -> crate::error::ApiResult<()> {
        if self.plugin_manager.is_safe_mode() {
            return Ok(());
        }
        let subs = match self
            .plugin_manager
            .owner_healthy_custom_filter_subscriptions("filter:commerce/cart_validation")
            .await
        {
            Ok(s) if !s.is_empty() => s,
            _ => return Ok(()),
        };
        let mut current = serde_json::json!({ "valid": true });
        let deadline = std::time::Instant::now() + Duration::from_millis(1500);
        for (index, sub) in subs.into_iter().enumerate() {
            if index >= MAX_HANDLERS {
                break;
            }
            let Some(rem) = deadline.checked_duration_since(std::time::Instant::now()) else {
                eprintln!(
                    "filter:commerce/cart_validation {} total budget exhausted; failing open",
                    sub.owner.id
                );
                break;
            };
            let corr_id = format!("flt_{}", crate::auth::generate_random_token());
            let payload = serde_json::json!({
                "value": current,
                "context": context,
                "emitter_plugin_id": "commerce",
            });
            match self
                .plugin_manager
                .run_owner_custom_dispatch(
                    &sub.owner,
                    opendash_core::hooks::EnvelopeKind::Filter,
                    "filter:commerce/cart_validation",
                    now_millis(),
                    corr_id,
                    Some(locale.to_owned()),
                    ExecutionPrincipal::Public,
                    0,
                    0,
                    payload,
                    HookExecutionMode::FilterCommerceCartValidation,
                    Some(rem.min(Duration::from_millis(800))),
                )
                .await
            {
                Ok(resp) => {
                    if let Some(next_val) = resp.data {
                        let rejected = next_val.get("valid").and_then(|v| v.as_bool())
                            == Some(false)
                            || next_val.get("decision").and_then(|v| v.as_str()) == Some("reject");
                        if rejected {
                            let code = next_val
                                .get("code")
                                .and_then(|v| v.as_str())
                                .map(|raw| {
                                    raw.trim()
                                        .chars()
                                        .map(|c| c.to_ascii_lowercase())
                                        .filter(|c| {
                                            c.is_ascii_lowercase()
                                                || c.is_ascii_digit()
                                                || matches!(c, '_' | '-' | ':')
                                        })
                                        .take(64)
                                        .collect::<String>()
                                })
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| "cart_validation_rejected".to_owned());
                            let fallback = if opendash_core::commerce::is_vi_locale(locale) {
                                "Không thể cập nhật giỏ hàng theo quy tắc cửa hàng."
                            } else {
                                "Cart item rejected by store validation rule."
                            };
                            let msg = next_val
                                .get("message")
                                .and_then(|v| v.as_str())
                                .map(|m| opendash_core::hooks::sanitize_plain_text(m, 240))
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| fallback.to_owned());
                            return Err(crate::error::ApiError::unprocessable(format!(
                                "{code}: {msg}"
                            )));
                        }
                        if next_val.is_object() {
                            current = next_val;
                        }
                    }
                }
                Err((_, resp)) => {
                    eprintln!(
                        "filter:commerce/cart_validation {} error ({:?}): {:?}",
                        sub.owner.id, resp.code, resp.error
                    );
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_exec_mode_preserves_restricted_modes_without_escalation() {
        assert_eq!(
            child_exec_mode(HookExecutionMode::ContentAfterSave),
            HookExecutionMode::ContentAfterSave
        );
        assert_eq!(
            child_exec_mode(HookExecutionMode::RouteGet),
            HookExecutionMode::RouteGet
        );
        assert_eq!(
            child_exec_mode(HookExecutionMode::RoutePost),
            HookExecutionMode::RoutePost
        );
        assert_eq!(
            child_exec_mode(HookExecutionMode::AsyncPostCommit),
            HookExecutionMode::AsyncPostCommit
        );
        assert_eq!(
            child_exec_mode(HookExecutionMode::Standard),
            HookExecutionMode::Standard
        );
        assert_eq!(
            child_exec_mode(HookExecutionMode::FilterRender),
            HookExecutionMode::FilterRender
        );
    }
}
