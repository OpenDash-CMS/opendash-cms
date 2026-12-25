//! Dispatchers for Wave 1 declarative Admin & Login UI slots.

use std::collections::BTreeMap;

use opendash_core::admin_ui_slots::{
    AdminLoginSlotItem, AdminLoginSlotMode, AdminNoticeItem, AdminRowActionDecl,
    AdminRowActionKind, AdminRowActionView, AdminRowActionsResponse, AdminShellSlotItem,
    AdminUiSlotsResponse, LoginSlotsResponse, MAX_ADMIN_NOTICES_PER_OWNER, MAX_ADMIN_NOTICES_TOTAL,
    MAX_ADMIN_SHELL_SLOTS_PER_OWNER, MAX_ADMIN_SHELL_SLOTS_TOTAL, MAX_LOGIN_SLOTS_PER_OWNER,
    MAX_LOGIN_SLOTS_TOTAL, MAX_ROW_ACTION_TEMPLATES_PER_OWNER, MAX_ROW_ACTIONS_PER_ENTRY,
};
use opendash_core::content::FieldRole;
use opendash_core::hooks::ExtensionOwnerKind;
use opendash_core::id::valid_snake_key;
use serde::de::DeserializeOwned;

use super::admin_slot_sanitize::{
    resolve_row_action_for_entry, role_str_and_principal, sanitize_login_slot_item,
    sanitize_notice_item, sanitize_shell_slot_item,
};
use super::*;
use crate::cache::{AdminSlotCaches, AdminUiSlotCacheKey, LoginSlotCacheKey, SiteCacheEpoch};
use crate::plugin::host_ops::RuntimeOwner;
use crate::storage::admin_extensions::EntryRowActionSummary;

impl HookDispatcher {
    async fn collect_admin_slot_outputs<T: DeserializeOwned>(
        &self,
        event: HookEvent,
        batch_type_key: Option<&str>,
        principal: ExecutionPrincipal,
        locale: &str,
        payload: Value,
        started: Instant,
    ) -> Vec<(RuntimeOwner, Vec<T>)> {
        let sub_fut = async {
            match batch_type_key {
                Some(tk) => {
                    self.plugin_manager
                        .owner_batch_content_filter_subscriptions(event, tk)
                        .await
                }
                None => {
                    self.plugin_manager
                        .owner_filter_subscriptions(event, None)
                        .await
                }
            }
        };
        let Ok(Ok(subs)) = tokio::time::timeout(Duration::from_millis(500), sub_fut).await else {
            return Vec::new();
        };
        let mut results = Vec::new();
        for sub in subs.into_iter().take(MAX_ADMIN_UI_SLOT_PLUGINS) {
            let remaining = ADMIN_UI_SLOT_PHASE_BUDGET.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            let envelope = Self::envelope(event, payload.clone());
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
                    Some(locale.to_owned()),
                    principal,
                    0,
                    envelope.payload,
                    HookExecutionMode::FilterAdminUi,
                    Some(ADMIN_UI_SLOT_CALL_TIMEOUT.min(remaining)),
                )
                .await;
            let raw_val = match run_res {
                Ok(resp) => match resp.data {
                    Some(Value::Null) | None => continue,
                    Some(v) => v,
                },
                Err((_, resp)) => {
                    let msg = opendash_core::hooks::sanitize_plain_text(
                        resp.error.as_deref().unwrap_or("Admin UI filter failed"),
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
            match serde_json::from_value::<Vec<T>>(raw_val) {
                Ok(parsed) => results.push((sub.owner, parsed)),
                Err(_) => eprintln!(
                    "{} invalid output schema from {}",
                    event.as_str(),
                    sub.owner.id
                ),
            }
        }
        results
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch_admin_login_slots(
        &self,
        cache: &AdminSlotCaches,
        mode: AdminLoginSlotMode,
        locale: &str,
        setup_required: bool,
        password_reset_available: bool,
        origin_host: &str,
        site_title: &str,
        site_tagline: &str,
    ) -> LoginSlotsResponse {
        if self.plugin_manager.is_safe_mode() {
            return LoginSlotsResponse::default();
        }
        let is_dev = crate::dev_mode::DevOverlayConfig::global().is_some();
        let cache_key = LoginSlotCacheKey {
            mode,
            server_locale: locale.to_owned(),
            setup_required,
            password_reset_available,
            origin_host: origin_host.to_owned(),
            site_data_epoch: SiteCacheEpoch::global().current(),
        };
        if !is_dev && let Some(hit) = cache.get_login_slots(&cache_key) {
            return hit;
        }
        let started = Instant::now();
        let payload = serde_json::json!({
            "mode": mode.as_str(),
            "locale": locale,
            "setup_required": setup_required,
            "password_reset_available": password_reset_available,
            "site": { "title": site_title, "tagline": site_tagline },
        });
        let batches: Vec<(RuntimeOwner, Vec<AdminLoginSlotItem>)> = self
            .collect_admin_slot_outputs(
                HookEvent::FilterAdminLoginSlot,
                None,
                ExecutionPrincipal::Public,
                locale,
                payload,
                started,
            )
            .await;
        let mut items = Vec::new();
        for (owner, raw_items) in batches {
            for raw in raw_items.into_iter().take(MAX_LOGIN_SLOTS_PER_OWNER) {
                if items.len() >= MAX_LOGIN_SLOTS_TOTAL {
                    break;
                }
                match sanitize_login_slot_item(raw, owner.kind, &owner.id) {
                    Ok(view) => items.push(view),
                    Err(err) => {
                        eprintln!("filter:admin/login_slot {} rejected item: {err}", owner.id)
                    }
                }
            }
        }
        let resp = LoginSlotsResponse { items };
        if !is_dev {
            cache.put_login_slots(cache_key, resp.clone());
        }
        resp
    }

    pub async fn dispatch_admin_ui_slots(
        &self,
        cache: &AdminSlotCaches,
        view: &str,
        type_key: Option<&str>,
        locale: &str,
        role: FieldRole,
    ) -> AdminUiSlotsResponse {
        if self.plugin_manager.is_safe_mode() {
            return AdminUiSlotsResponse::default();
        }
        let is_dev = crate::dev_mode::DevOverlayConfig::global().is_some();
        let (role_str, principal) = role_str_and_principal(role);
        let cache_key = AdminUiSlotCacheKey {
            view: view.to_owned(),
            type_key: type_key.map(str::to_owned),
            server_locale: locale.to_owned(),
            role: role_str.to_owned(),
            site_data_epoch: SiteCacheEpoch::global().current(),
        };
        if !is_dev && let Some(hit) = cache.get_admin_ui_slots(&cache_key) {
            return hit;
        }
        let payload = serde_json::json!({ "view": view, "type_key": type_key, "role": role_str, "locale": locale });
        let started = Instant::now();
        let notice_batches: Vec<(RuntimeOwner, Vec<AdminNoticeItem>)> = self
            .collect_admin_slot_outputs(
                HookEvent::FilterAdminNotices,
                None,
                principal,
                locale,
                payload.clone(),
                started,
            )
            .await;
        let mut notices = Vec::new();
        for (owner, raw_items) in notice_batches {
            if notices.len() >= MAX_ADMIN_NOTICES_TOTAL {
                break;
            }
            let manifest_opt = if owner.kind == ExtensionOwnerKind::Plugin {
                self.plugin_manager
                    .cached_healthy_plugin_manifest(&owner.id)
                    .await
            } else {
                None
            };
            let mut per_owner = 0usize;
            for raw in raw_items {
                if per_owner >= MAX_ADMIN_NOTICES_PER_OWNER
                    || notices.len() >= MAX_ADMIN_NOTICES_TOTAL
                {
                    break;
                }
                match sanitize_notice_item(raw, owner.kind, &owner.id, view, |aid| {
                    manifest_opt
                        .as_ref()
                        .is_some_and(|m| m.action_allowed_for_role(aid, role).is_some())
                }) {
                    Ok(Some(v)) => {
                        notices.push(v);
                        per_owner += 1;
                    }
                    Ok(None) => {}
                    Err(err) => eprintln!("filter:admin/notices {} rejected: {err}", owner.id),
                }
            }
        }
        let shell_batches: Vec<(RuntimeOwner, Vec<AdminShellSlotItem>)> = self
            .collect_admin_slot_outputs(
                HookEvent::FilterAdminShellSlot,
                None,
                principal,
                locale,
                payload,
                started,
            )
            .await;
        let mut shell_slots = Vec::new();
        for (owner, raw_items) in shell_batches {
            for (idx, raw) in raw_items
                .into_iter()
                .take(MAX_ADMIN_SHELL_SLOTS_PER_OWNER)
                .enumerate()
            {
                if shell_slots.len() >= MAX_ADMIN_SHELL_SLOTS_TOTAL {
                    break;
                }
                match sanitize_shell_slot_item(raw, owner.kind, &owner.id, idx) {
                    Ok(v) => shell_slots.push(v),
                    Err(err) => eprintln!("filter:admin/shell_slot {} rejected: {err}", owner.id),
                }
            }
        }
        let resp = AdminUiSlotsResponse {
            notices,
            shell_slots,
        };
        if !is_dev {
            cache.put_admin_ui_slots(cache_key, resp.clone());
        }
        resp
    }

    pub async fn dispatch_admin_row_actions(
        &self,
        type_key: &str,
        locale: &str,
        role: FieldRole,
        entries: &[EntryRowActionSummary],
    ) -> AdminRowActionsResponse {
        if entries.is_empty() || self.plugin_manager.is_safe_mode() {
            return AdminRowActionsResponse::default();
        }
        let (role_str, principal) = role_str_and_principal(role);
        let payload = serde_json::json!({ "type_key": type_key, "locale": locale, "role": role_str, "entries": entries });
        let batches: Vec<(RuntimeOwner, Vec<AdminRowActionDecl>)> = self
            .collect_admin_slot_outputs(
                HookEvent::FilterAdminRowActions,
                Some(type_key),
                principal,
                locale,
                payload,
                Instant::now(),
            )
            .await;
        let mut items_by_entry_id: BTreeMap<i64, Vec<AdminRowActionView>> = BTreeMap::new();
        for (owner, raw_decls) in batches {
            let manifest_opt = if owner.kind == ExtensionOwnerKind::Plugin {
                self.plugin_manager
                    .cached_healthy_plugin_manifest(&owner.id)
                    .await
            } else {
                None
            };
            let mut valid_decls = Vec::new();
            for decl in raw_decls {
                if valid_decls.len() >= MAX_ROW_ACTION_TEMPLATES_PER_OWNER {
                    break;
                }
                if !valid_snake_key(&decl.id) || decl.id.len() > 64 {
                    continue;
                }
                let ok = match decl.kind {
                    AdminRowActionKind::Action => {
                        owner.kind == ExtensionOwnerKind::Plugin
                            && decl.action_id.as_deref().map(str::trim).is_some_and(|aid| {
                                !aid.is_empty()
                                    && manifest_opt.as_ref().is_some_and(|m| {
                                        m.action_allowed_for_role(aid, role).is_some_and(|a| {
                                            a.capabilities.iter().any(|c| c == "content_read")
                                        })
                                    })
                            })
                    }
                    AdminRowActionKind::Link => decl
                        .href_template
                        .as_deref()
                        .map(str::trim)
                        .is_some_and(|h| !h.is_empty()),
                };
                if ok {
                    valid_decls.push(decl);
                }
            }
            for entry in entries {
                let slot = items_by_entry_id.entry(entry.id).or_default();
                for decl in &valid_decls {
                    if slot.len() >= MAX_ROW_ACTIONS_PER_ENTRY {
                        break;
                    }
                    if let Some(view) =
                        resolve_row_action_for_entry(decl, owner.kind, &owner.id, entry)
                    {
                        slot.push(view);
                    }
                }
            }
        }
        items_by_entry_id.retain(|_, v| !v.is_empty());
        AdminRowActionsResponse { items_by_entry_id }
    }

    pub async fn verify_plugin_row_action(
        &self,
        plugin_id: &str,
        action_id: &str,
        type_key: &str,
        locale: &str,
        role: FieldRole,
        summary: EntryRowActionSummary,
    ) -> bool {
        let entry_id = summary.id;
        let resp = self
            .dispatch_admin_row_actions(type_key, locale, role, &[summary])
            .await;
        resp.items_by_entry_id.get(&entry_id).is_some_and(|items| {
            items.iter().any(|item| {
                item.owner_kind == ExtensionOwnerKind::Plugin
                    && item.owner_id == plugin_id
                    && item.kind == AdminRowActionKind::Action
                    && item.action_id.as_deref() == Some(action_id)
            })
        })
    }
}
