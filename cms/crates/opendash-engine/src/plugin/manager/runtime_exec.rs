use super::*;

#[cfg(test)]
impl PluginManager {
    pub async fn run_plugin(
        &self,
        id: &str,
        input: Value,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        let token = crate::auth::generate_random_token();
        let correlation_id = format!("run_{}", &token[..16.min(token.len())]);

        self.run_plugin_correlated(id, input, correlation_id).await
    }
}

#[cfg(test)]
impl PluginManager {
    pub async fn run_plugin_correlated(
        &self,
        id: &str,
        input: Value,
        correlation_id: String,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        self.run_plugin_with_mode(
            id,
            input,
            correlation_id,
            opendash_core::hooks::HookExecutionMode::Standard,
            None,
        )
        .await
    }
}

#[cfg(test)]
impl PluginManager {
    pub async fn run_plugin_with_mode(
        &self,
        id: &str,
        input: Value,
        correlation_id: String,
        execution_mode: HookExecutionMode,
        timeout_override: Option<std::time::Duration>,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        self.run_plugin_with_principal(
            id,
            None,
            input,
            correlation_id,
            execution_mode,
            ExecutionPrincipal::Admin,
            timeout_override,
            0,
        )
        .await
    }
}

impl PluginManager {
    #[allow(clippy::too_many_arguments)]
    pub async fn run_owner_dispatch(
        &self,
        owner: &RuntimeOwner,
        kind: EnvelopeKind,
        legacy_input: Value,
        event_str: &str,
        occurred_at_ms: u64,
        correlation_id: String,
        locale: Option<String>,
        principal: ExecutionPrincipal,
        dispatch_depth: u8,
        payload: Value,
        execution_mode: HookExecutionMode,
        timeout_override: Option<std::time::Duration>,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        self.run_owner_dispatch_with_mail_depth(
            owner,
            kind,
            legacy_input,
            event_str,
            occurred_at_ms,
            correlation_id,
            locale,
            principal,
            dispatch_depth,
            0,
            payload,
            execution_mode,
            timeout_override,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_owner_dispatch_with_mail_depth(
        &self,
        owner: &RuntimeOwner,
        kind: EnvelopeKind,
        legacy_input: Value,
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
        let v2_envelope = serde_json::to_value(PluginEnvelopeV2::new(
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
        match owner.kind {
            ExtensionOwnerKind::Plugin => {
                self.ensure_plugin_not_draining(&owner.id, &correlation_id)?;
                self.run_plugin_with_principal(
                    &owner.id,
                    Some(v2_envelope),
                    legacy_input,
                    correlation_id,
                    execution_mode,
                    principal,
                    timeout_override,
                    mail_hook_depth,
                )
                .await
            }
            ExtensionOwnerKind::Theme => {
                self.run_theme_with_principal(
                    &owner.id,
                    v2_envelope,
                    correlation_id,
                    execution_mode,
                    principal,
                    timeout_override,
                    mail_hook_depth,
                )
                .await
            }
        }
    }

    pub async fn run_owner_cron(
        &self,
        plugin_id: &str,
        job_id: &str,
        schedule: &str,
        triggered_at: &str,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let correlation_id = format!("cron-{plugin_id}-{job_id}-{now_ms}");
        let event = format!("cron:{job_id}");
        let payload = serde_json::json!({
            "job_id": job_id,
            "schedule": schedule,
            "triggered_at": triggered_at,
        });
        self.run_owner_dispatch(
            &RuntimeOwner::plugin(plugin_id.to_string()),
            EnvelopeKind::Cron,
            payload.clone(),
            &event,
            now_ms,
            correlation_id,
            None,
            ExecutionPrincipal::System,
            0,
            payload,
            HookExecutionMode::Standard,
            None,
        )
        .await
    }

    pub async fn run_owner_job(
        &self,
        job: &crate::storage::plugin::PluginJobRecord,
    ) -> Result<PluginRunResponse, (StatusCode, PluginRunResponse)> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let correlation_id = format!("job-{}-{}-{}", job.plugin_id, job.id, now_ms);
        let event = format!("job:{}", job.job_name);
        let inner_payload: Value = serde_json::from_str(&job.payload_json).unwrap_or(Value::Null);
        let payload = serde_json::json!({
            "job_id": job.id,
            "job_name": job.job_name,
            "attempts": job.attempts,
            "max_attempts": job.max_attempts,
            "enqueued_by_principal": job.enqueued_by_principal,
            "payload": inner_payload,
        });
        let principal = match job.enqueued_by_principal.as_str() {
            "public" => ExecutionPrincipal::Public,
            _ => ExecutionPrincipal::System,
        };
        self.run_owner_dispatch(
            &RuntimeOwner::plugin(job.plugin_id.clone()),
            EnvelopeKind::Job,
            payload.clone(),
            &event,
            now_ms,
            correlation_id,
            None,
            principal,
            0,
            payload,
            HookExecutionMode::Standard,
            None,
        )
        .await
    }
}
