//! Sanitizers and row-action resolvers for Wave 1 declarative Admin & Login UI slots.

use opendash_core::admin_ui_slots::{
    AdminLoginCredential, AdminLoginFact, AdminLoginSlotItem, AdminLoginSlotItemView,
    AdminNoticeItem, AdminNoticeView, AdminRowActionDecl, AdminRowActionKind, AdminRowActionView,
    AdminShellSlotItem, AdminShellSlotView, AdminSlotLink, percent_encode_url_segment,
    sanitize_non_empty_text, validate_safe_admin_slot_url,
};
use opendash_core::content::FieldRole;
use opendash_core::hooks::{ExecutionPrincipal, ExtensionOwnerKind};
use opendash_core::id::valid_snake_key;

use crate::storage::admin_extensions::EntryRowActionSummary;

pub(super) fn role_str_and_principal(role: FieldRole) -> (&'static str, ExecutionPrincipal) {
    match role {
        FieldRole::Admin => ("admin", ExecutionPrincipal::Admin),
        FieldRole::Editor => ("editor", ExecutionPrincipal::Editor),
    }
}

pub(super) fn sanitize_login_slot_item(
    item: AdminLoginSlotItem,
    owner_kind: ExtensionOwnerKind,
    owner_id: &str,
) -> Result<AdminLoginSlotItemView, String> {
    match item {
        AdminLoginSlotItem::Callout {
            position,
            tone,
            title,
            message,
            credentials,
            facts,
            link,
        } => {
            let title = title.and_then(|t| sanitize_non_empty_text(&t, 120));
            let message = message.and_then(|m| sanitize_non_empty_text(&m, 500));
            let credentials: Vec<_> = credentials
                .into_iter()
                .take(4)
                .filter_map(|c| {
                    Some(AdminLoginCredential {
                        label: sanitize_non_empty_text(&c.label, 64)?,
                        username: sanitize_non_empty_text(&c.username, 64)?,
                        password: c.password.and_then(|p| sanitize_non_empty_text(&p, 128)),
                        role_badge: c.role_badge.and_then(|b| sanitize_non_empty_text(&b, 32)),
                        allow_copy: c.allow_copy,
                        allow_quick_fill: c.allow_quick_fill,
                    })
                })
                .collect();
            let facts: Vec<_> = facts
                .into_iter()
                .take(6)
                .filter_map(|f| {
                    Some(AdminLoginFact {
                        label: sanitize_non_empty_text(&f.label, 64)?,
                        value: sanitize_non_empty_text(&f.value, 160)?,
                        copyable: f.copyable,
                    })
                })
                .collect();
            let (link, external_host) = if let Some(l) = link {
                let label = sanitize_non_empty_text(&l.label, 80)
                    .ok_or_else(|| "Callout link label must not be empty.".to_string())?;
                let (href, host) = validate_safe_admin_slot_url(&l.href, false)?;
                (Some(AdminSlotLink { label, href }), host)
            } else {
                (None, None)
            };
            if title.is_none()
                && message.is_none()
                && credentials.is_empty()
                && facts.is_empty()
                && link.is_none()
            {
                return Err("Empty login callout ignored.".into());
            }
            Ok(AdminLoginSlotItemView::Callout {
                owner_kind,
                owner_id: owner_id.to_owned(),
                external_host,
                position,
                tone,
                title,
                message,
                credentials,
                facts,
                link,
            })
        }
        AdminLoginSlotItem::LinkButton {
            position,
            label,
            href,
            variant,
        } => {
            let label = sanitize_non_empty_text(&label, 80)
                .ok_or_else(|| "Login link_button label must not be empty.".to_string())?;
            let (href, external_host) = validate_safe_admin_slot_url(&href, false)?;
            Ok(AdminLoginSlotItemView::LinkButton {
                owner_kind,
                owner_id: owner_id.to_owned(),
                external_host,
                position,
                label,
                href,
                variant,
            })
        }
        AdminLoginSlotItem::Text { position, text } => {
            let text = sanitize_non_empty_text(&text, 300)
                .ok_or_else(|| "Login text slot must not be empty.".to_string())?;
            Ok(AdminLoginSlotItemView::Text {
                owner_kind,
                owner_id: owner_id.to_owned(),
                external_host: None,
                position,
                text,
            })
        }
    }
}

pub(super) fn sanitize_notice_item(
    item: AdminNoticeItem,
    owner_kind: ExtensionOwnerKind,
    owner_id: &str,
    view: &str,
    action_allowed: impl FnOnce(&str) -> bool,
) -> Result<Option<AdminNoticeView>, String> {
    if !valid_snake_key(&item.id) || item.id.len() > 64 {
        return Err("Invalid admin notice id (expected snake_key <= 64 chars).".into());
    }
    if let Some(ref views) = item.views {
        if views.is_empty() {
            return Err("Admin notice views array cannot be empty when present.".into());
        }
        if !views.iter().any(|v| v == "*" || v == view) {
            return Ok(None);
        }
    }
    let message = sanitize_non_empty_text(&item.message, 500)
        .ok_or_else(|| "Admin notice message must not be empty.".to_string())?;
    let title = item.title.and_then(|t| sanitize_non_empty_text(&t, 120));
    let link = if let Some(l) = item.link {
        let label = sanitize_non_empty_text(&l.label, 80)
            .ok_or_else(|| "Admin notice link label must not be empty.".to_string())?;
        let (href, _) = validate_safe_admin_slot_url(&l.href, true)?;
        Some(AdminSlotLink { label, href })
    } else {
        None
    };
    let (action_id, action_label) = if owner_kind == ExtensionOwnerKind::Plugin {
        match item.action_id.as_deref().map(str::trim) {
            Some(aid) if !aid.is_empty() && action_allowed(aid) => (
                Some(aid.to_owned()),
                item.action_label
                    .and_then(|l| sanitize_non_empty_text(&l, 60)),
            ),
            _ => (None, None),
        }
    } else {
        (None, None)
    };
    Ok(Some(AdminNoticeView {
        owner_kind,
        owner_id: owner_id.to_owned(),
        id: item.id,
        tone: item.tone,
        title,
        message,
        dismissible: item.dismissible,
        link,
        action_id,
        action_label,
    }))
}

pub(super) fn sanitize_shell_slot_item(
    item: AdminShellSlotItem,
    owner_kind: ExtensionOwnerKind,
    owner_id: &str,
    fallback_idx: usize,
) -> Result<AdminShellSlotView, String> {
    let id = match item.id {
        Some(raw) if valid_snake_key(&raw) && raw.len() <= 64 => raw,
        Some(_) => {
            return Err("Invalid admin shell slot id (expected snake_key <= 64 chars).".into());
        }
        None => fallback_idx.to_string(),
    };
    let label = sanitize_non_empty_text(&item.label, 48)
        .ok_or_else(|| "Admin shell slot label must not be empty.".to_string())?;
    let tooltip = item.tooltip.and_then(|t| sanitize_non_empty_text(&t, 200));
    let href = item
        .href
        .map(|h| validate_safe_admin_slot_url(&h, true).map(|r| r.0))
        .transpose()?;
    Ok(AdminShellSlotView {
        owner_kind,
        owner_id: owner_id.to_owned(),
        id,
        position: item.position,
        tone: item.tone,
        label,
        tooltip,
        href,
    })
}

pub(super) fn resolve_row_action_for_entry(
    decl: &AdminRowActionDecl,
    owner_kind: ExtensionOwnerKind,
    owner_id: &str,
    entry: &EntryRowActionSummary,
) -> Option<AdminRowActionView> {
    if decl
        .applies_to_ids
        .as_ref()
        .is_some_and(|ids| !ids.contains(&entry.id))
    {
        return None;
    }
    if decl
        .when_status
        .as_ref()
        .is_some_and(|statuses| !statuses.iter().any(|s| s == &entry.status))
    {
        return None;
    }
    let label = sanitize_non_empty_text(&decl.label, 40)?;
    let confirm_message = decl
        .confirm_message
        .as_deref()
        .and_then(|m| sanitize_non_empty_text(m, 240));
    match decl.kind {
        AdminRowActionKind::Action => Some(AdminRowActionView {
            owner_kind,
            owner_id: owner_id.to_owned(),
            id: decl.id.clone(),
            label,
            kind: AdminRowActionKind::Action,
            tone: decl.tone,
            action_id: decl.action_id.clone(),
            href: None,
            confirm_message,
            entry_version: entry.version,
        }),
        AdminRowActionKind::Link => {
            let tmpl = decl.href_template.as_deref()?.trim();
            if tmpl.is_empty() {
                return None;
            }
            let raw_href = tmpl
                .replace("{id}", &entry.id.to_string())
                .replace("{slug}", &percent_encode_url_segment(&entry.slug));
            let (href, _) = validate_safe_admin_slot_url(&raw_href, true).ok()?;
            Some(AdminRowActionView {
                owner_kind,
                owner_id: owner_id.to_owned(),
                id: decl.id.clone(),
                label,
                kind: AdminRowActionKind::Link,
                tone: decl.tone,
                action_id: None,
                href: Some(href),
                confirm_message,
                entry_version: entry.version,
            })
        }
    }
}
