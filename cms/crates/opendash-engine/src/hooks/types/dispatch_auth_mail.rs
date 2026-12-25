//! Auth, User, and Storefront Customer hook & guard dispatchers for Wave 1.

use opendash_core::hooks::{EnvelopeKind, ExecutionPrincipal, HookEvent, HookExecutionMode};
use serde_json::json;

use super::*;
use crate::operations::MutationLease;
use crate::storage::{auth::UserSummary, customers::CustomerView};
use opendash_core::admin_ui_slots::{AuthGuardDecision, AuthGuardDecisionRaw};

impl HookDispatcher {
    pub fn try_enqueue_unleased(
        &self,
        event: HookEvent,
        principal: ExecutionPrincipal,
        payload: Value,
    ) -> bool {
        if let Some(ref queue) = self.async_queue {
            queue.enqueue_unleased(event, principal, payload)
        } else if tokio::runtime::Handle::try_current().is_ok() {
            let pm = Arc::clone(&self.plugin_manager);
            let queued = QueuedAsyncHookJob {
                event,
                principal,
                locale: None,
                type_key: None,
                payload,
                dispatch_depth: 0,
                lease: None,
                _login_failed_guard: None,
            };
            tokio::spawn(async move {
                run_async_hook_job(&pm, queued).await;
            });
            true
        } else {
            false
        }
    }

    async fn dispatch_auth_guard_filter(
        &self,
        event: HookEvent,
        principal: ExecutionPrincipal,
        payload: Value,
    ) -> AuthGuardDecision {
        if self.plugin_manager.is_safe_mode() {
            return AuthGuardDecision::Allow;
        }
        let Ok(Ok(subs)) = tokio::time::timeout(
            Duration::from_millis(500),
            self.plugin_manager.owner_filter_subscriptions(event, None),
        )
        .await
        else {
            return AuthGuardDecision::Allow;
        };
        if subs.is_empty() {
            return AuthGuardDecision::Allow;
        }
        let started = Instant::now();
        let envelope = Self::envelope(event, payload);
        for sub in subs.into_iter().take(MAX_AUTH_GUARD_PLUGINS) {
            let remaining = AUTH_GUARD_PHASE_BUDGET.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            let legacy_env = serde_json::to_value(&envelope).unwrap_or(Value::Null);
            let run_res = self
                .plugin_manager
                .run_owner_dispatch(
                    &sub.owner,
                    EnvelopeKind::Filter,
                    legacy_env,
                    event.as_str(),
                    envelope.occurred_at_ms,
                    envelope.correlation_id.clone(),
                    envelope.locale.clone(),
                    principal,
                    0,
                    envelope.payload.clone(),
                    HookExecutionMode::FilterAuthGuard,
                    Some(AUTH_GUARD_CALL_TIMEOUT.min(remaining)),
                )
                .await;
            let raw = match run_res {
                Ok(resp) => match resp.data {
                    Some(Value::Null) | None => continue,
                    Some(v) => v,
                },
                Err((_, resp)) => {
                    let msg = opendash_core::hooks::sanitize_plain_text(
                        resp.error.as_deref().unwrap_or("Auth guard filter failed"),
                        256,
                    );
                    eprintln!(
                        "{} {} ({}): {msg}",
                        event.as_str(),
                        sub.owner.id,
                        envelope.correlation_id
                    );
                    continue;
                }
            };
            match serde_json::from_value::<AuthGuardDecisionRaw>(raw) {
                Ok(AuthGuardDecisionRaw::Allow) => {}
                Ok(AuthGuardDecisionRaw::Reject { code, message }) => {
                    let clean_code = opendash_core::hooks::sanitize_plain_text(&code, 64);
                    let clean_msg = opendash_core::hooks::sanitize_plain_text(&message, 256);
                    return AuthGuardDecision::Reject {
                        code: if clean_code.is_empty() {
                            "rejected".into()
                        } else {
                            clean_code
                        },
                        message: if clean_msg.is_empty() {
                            "Request rejected by extension policy.".into()
                        } else {
                            clean_msg
                        },
                    };
                }
                Err(_) => {
                    eprintln!(
                        "{} invalid output schema from {} ({})",
                        event.as_str(),
                        sub.owner.id,
                        envelope.correlation_id
                    );
                }
            }
        }
        AuthGuardDecision::Allow
    }

    pub async fn dispatch_auth_before_login(
        &self,
        user_id: i64,
        username: &str,
        role: &str,
        totp_enabled: bool,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> AuthGuardDecision {
        self.dispatch_auth_guard_filter(
            HookEvent::FilterAuthBeforeLogin,
            ExecutionPrincipal::System,
            json!({
                "user_id": user_id,
                "username": username,
                "role": role,
                "totp_enabled": totp_enabled,
                "ip_address": ip_address,
                "user_agent": user_agent,
            }),
        )
        .await
    }

    pub async fn dispatch_customer_before_register(
        &self,
        email: &str,
        display_name: &str,
        meta: Option<&Value>,
        ip_address: Option<&str>,
    ) -> AuthGuardDecision {
        self.dispatch_auth_guard_filter(
            HookEvent::FilterCustomerBeforeRegister,
            ExecutionPrincipal::Public,
            json!({
                "email": email,
                "display_name": display_name,
                "meta": meta,
                "ip_address": ip_address,
            }),
        )
        .await
    }

    fn enqueue_wave1_leased(
        &self,
        event: HookEvent,
        principal: ExecutionPrincipal,
        lease: MutationLease,
        payload: Value,
    ) {
        let _ = self.enqueue_async(AsyncHookJob {
            event,
            principal,
            locale: None,
            type_key: None,
            payload,
            dispatch_depth: 0,
            lease,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn emit_auth_after_login(
        &self,
        lease: MutationLease,
        user_id: i64,
        username: &str,
        role: &str,
        totp_enabled: bool,
        totp_setup_required: bool,
        method: &'static str,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) {
        self.enqueue_wave1_leased(
            HookEvent::AuthAfterLogin,
            ExecutionPrincipal::System,
            lease,
            json!({
                "user_id": user_id,
                "username": username,
                "role": role,
                "totp_enabled": totp_enabled,
                "totp_setup_required": totp_setup_required,
                "method": method,
                "ip_address": ip_address,
                "user_agent": user_agent,
            }),
        );
    }

    pub fn emit_auth_login_failed(
        &self,
        username_attempted: Option<&str>,
        reason: &'static str,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> bool {
        self.try_enqueue_unleased(
            HookEvent::AuthLoginFailed,
            ExecutionPrincipal::Public,
            json!({
                "username_attempted": username_attempted,
                "reason": reason,
                "ip_address": ip_address,
                "user_agent": user_agent,
            }),
        )
    }

    pub fn emit_auth_after_logout(
        &self,
        lease: MutationLease,
        user_id: i64,
        username: &str,
        role: &str,
    ) {
        self.enqueue_wave1_leased(
            HookEvent::AuthAfterLogout,
            ExecutionPrincipal::System,
            lease,
            json!({
                "user_id": user_id,
                "username": username,
                "role": role,
            }),
        );
    }

    pub fn emit_user_after_create(
        &self,
        lease: MutationLease,
        user: &UserSummary,
        actor_user_id: Option<i64>,
    ) {
        self.enqueue_wave1_leased(
            HookEvent::UserAfterCreate,
            ExecutionPrincipal::Admin,
            lease,
            json!({
                "user_id": user.id,
                "username": user.username,
                "role": user.role.as_str(),
                "email": user.email,
                "actor_user_id": actor_user_id,
            }),
        );
    }

    pub fn emit_user_after_update(
        &self,
        lease: MutationLease,
        user_id: i64,
        username: &str,
        role: &str,
        email: Option<&str>,
        updated_fields: &[&'static str],
        actor_user_id: Option<i64>,
    ) {
        if updated_fields.is_empty() {
            return;
        }
        self.enqueue_wave1_leased(
            HookEvent::UserAfterUpdate,
            ExecutionPrincipal::Admin,
            lease,
            json!({
                "user_id": user_id,
                "username": username,
                "role": role,
                "email": email,
                "updated_fields": updated_fields,
                "actor_user_id": actor_user_id,
            }),
        );
    }

    pub fn emit_user_after_delete(&self, lease: MutationLease, user_id: i64, actor_user_id: i64) {
        self.enqueue_wave1_leased(
            HookEvent::UserAfterDelete,
            ExecutionPrincipal::Admin,
            lease,
            json!({
                "user_id": user_id,
                "actor_user_id": actor_user_id,
            }),
        );
    }

    pub fn emit_customer_after_register(&self, lease: MutationLease, customer: &CustomerView) {
        self.enqueue_wave1_leased(
            HookEvent::CustomerAfterRegister,
            ExecutionPrincipal::Public,
            lease,
            json!({
                "customer_id": customer.id,
                "email": customer.email,
                "display_name": customer.display_name,
                "status": customer.status,
                "email_verified": customer.email_verified,
                "meta": customer.meta,
            }),
        );
    }

    pub fn emit_customer_after_login(
        &self,
        lease: MutationLease,
        customer: &CustomerView,
        ip_address: Option<&str>,
    ) {
        self.enqueue_wave1_leased(
            HookEvent::CustomerAfterLogin,
            ExecutionPrincipal::Public,
            lease,
            json!({
                "customer_id": customer.id,
                "email": customer.email,
                "display_name": customer.display_name,
                "ip_address": ip_address,
            }),
        );
    }

    pub fn emit_customer_after_update(
        &self,
        lease: MutationLease,
        customer: &CustomerView,
        password_changed: bool,
        actor_kind: &'static str,
    ) {
        let principal = if actor_kind == "admin" {
            ExecutionPrincipal::Admin
        } else {
            ExecutionPrincipal::Public
        };
        self.enqueue_wave1_leased(
            HookEvent::CustomerAfterUpdate,
            principal,
            lease,
            json!({
                "customer_id": customer.id,
                "email": customer.email,
                "display_name": customer.display_name,
                "status": customer.status,
                "email_verified": customer.email_verified,
                "password_changed": password_changed,
                "actor_kind": actor_kind,
            }),
        );
    }

    pub fn emit_customer_after_delete(
        &self,
        lease: MutationLease,
        customer_id: i64,
        actor_user_id: i64,
    ) {
        self.enqueue_wave1_leased(
            HookEvent::CustomerAfterDelete,
            ExecutionPrincipal::Admin,
            lease,
            json!({
                "customer_id": customer_id,
                "actor_user_id": actor_user_id,
            }),
        );
    }
}
