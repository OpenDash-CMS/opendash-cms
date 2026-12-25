//! Pure declarative contracts and validators for Wave 1 Admin UI slots,
//! authentication guards, and outbound mail filter decisions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hooks::{ExtensionOwnerKind, sanitize_plain_text};

pub const MAX_SLOT_URL_LEN: usize = 2048;
pub const MAX_LOGIN_SLOTS_PER_OWNER: usize = 4;
pub const MAX_LOGIN_SLOTS_TOTAL: usize = 8;
pub const MAX_ADMIN_NOTICES_PER_OWNER: usize = 4;
pub const MAX_ADMIN_NOTICES_TOTAL: usize = 8;
pub const MAX_ADMIN_SHELL_SLOTS_PER_OWNER: usize = 2;
pub const MAX_ADMIN_SHELL_SLOTS_TOTAL: usize = 4;
pub const MAX_ROW_ACTION_TEMPLATES_PER_OWNER: usize = 4;
pub const MAX_ROW_ACTIONS_PER_ENTRY: usize = 8;

/// Canonical Admin SPA view identifiers accepted by `GET /api/admin/ui-slots`.
pub const CANONICAL_ADMIN_VIEWS: &[&str] = &[
    "dashboard",
    "posts",
    "pages",
    "cpt",
    "media",
    "contact",
    "taxonomy",
    "themes",
    "patterns",
    "commerce",
    "plugins",
    "users",
    "profile",
    "tools",
    "system",
    "content-structure",
    "options-page",
    "plugin-page",
    "settings",
];

pub fn is_valid_admin_view(view: &str) -> bool {
    CANONICAL_ADMIN_VIEWS.contains(&view)
}

/// Validates a declarative UI URL.
/// - `allow_hash = false` (`filter:admin/login_slot`): allows `/` (not `//`) or credential-free `https://`.
/// - `allow_hash = true` (Admin UI slots): allows only `/` (not `//`) or `#/...` (no external URLs).
pub fn validate_safe_admin_slot_url(
    raw: &str,
    allow_hash: bool,
) -> Result<(String, Option<String>), String> {
    if raw.chars().any(char::is_control) || raw.contains('\\') {
        return Err("Slot URL contains forbidden control characters or backslashes.".into());
    }
    let s = raw.trim();
    if s.is_empty() || s.chars().count() > MAX_SLOT_URL_LEN {
        return Err("Slot URL is empty or exceeds maximum length.".into());
    }
    if s.starts_with("//") {
        return Err("Protocol-relative URLs ('//') are forbidden in slot links.".into());
    }
    let lower = s.to_ascii_lowercase();
    for bad in [
        "javascript:",
        "data:",
        "vbscript:",
        "file:",
        "blob:",
        "http:",
    ] {
        if lower.starts_with(bad) {
            return Err(format!("URL scheme '{bad}' is forbidden in slot links."));
        }
    }
    if s.starts_with('/') {
        return Ok((s.to_owned(), None));
    }
    if allow_hash {
        return if s.starts_with("#/") {
            Ok((s.to_owned(), None))
        } else {
            Err("Authenticated Admin slot URLs must start with '/' or '#/'.".into())
        };
    }
    if lower.starts_with("https://") {
        let parsed = url::Url::parse(s).map_err(|_| "Invalid https:// slot URL.".to_string())?;
        if parsed.scheme() != "https"
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err("https:// slot URL must not contain userinfo credentials.".into());
        }
        let host = parsed
            .host_str()
            .filter(|h| !h.trim().is_empty())
            .ok_or_else(|| "https:// slot URL must include a non-empty host.".to_string())?;
        return Ok((parsed.to_string(), Some(host.to_owned())));
    }
    Err("Login slot URL must start with '/' or 'https://'.".into())
}

/// Percent-encodes one dynamic placeholder segment (`{id}`, `{slug}`) for `href_template`.
pub fn percent_encode_url_segment(raw: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(raw.len());
    for byte in raw.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

pub fn sanitize_non_empty_text(raw: &str, max_chars: usize) -> Option<String> {
    let clean = sanitize_plain_text(raw, max_chars);
    (!clean.is_empty()).then_some(clean)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AdminLoginSlotMode {
    #[default]
    Login,
    Setup,
    ForgotPassword,
    ResetPassword,
    Mfa,
}

impl AdminLoginSlotMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "login" => Some(Self::Login),
            "setup" => Some(Self::Setup),
            "forgot_password" => Some(Self::ForgotPassword),
            "reset_password" => Some(Self::ResetPassword),
            "mfa" => Some(Self::Mfa),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::Setup => "setup",
            Self::ForgotPassword => "forgot_password",
            Self::ResetPassword => "reset_password",
            Self::Mfa => "mfa",
        }
    }
}

/// Strictly excludes `inside_form` so extensions cannot inject inside `<form>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminLoginSlotPosition {
    BeforeForm,
    AfterForm,
    Footer,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminSlotTone {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// Excludes `"primary"` so extensions cannot spoof the primary Sign In CTA.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminLoginSlotButtonVariant {
    #[default]
    Secondary,
    Ghost,
}

fn default_true() -> bool {
    true
}
fn default_callout_pos() -> AdminLoginSlotPosition {
    AdminLoginSlotPosition::BeforeForm
}
fn default_link_btn_pos() -> AdminLoginSlotPosition {
    AdminLoginSlotPosition::AfterForm
}
fn default_text_pos() -> AdminLoginSlotPosition {
    AdminLoginSlotPosition::Footer
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminLoginCredential {
    pub label: String,
    pub username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_badge: Option<String>,
    #[serde(default = "default_true")]
    pub allow_copy: bool,
    #[serde(default = "default_true")]
    pub allow_quick_fill: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminLoginFact {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub copyable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminSlotLink {
    pub label: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AdminLoginSlotItem {
    Callout {
        #[serde(default = "default_callout_pos")]
        position: AdminLoginSlotPosition,
        #[serde(default)]
        tone: AdminSlotTone,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        credentials: Vec<AdminLoginCredential>,
        #[serde(default)]
        facts: Vec<AdminLoginFact>,
        #[serde(default)]
        link: Option<AdminSlotLink>,
    },
    LinkButton {
        #[serde(default = "default_link_btn_pos")]
        position: AdminLoginSlotPosition,
        label: String,
        href: String,
        #[serde(default)]
        variant: AdminLoginSlotButtonVariant,
    },
    Text {
        #[serde(default = "default_text_pos")]
        position: AdminLoginSlotPosition,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AdminLoginSlotItemView {
    Callout {
        owner_kind: ExtensionOwnerKind,
        owner_id: String,
        external_host: Option<String>,
        position: AdminLoginSlotPosition,
        tone: AdminSlotTone,
        title: Option<String>,
        message: Option<String>,
        credentials: Vec<AdminLoginCredential>,
        facts: Vec<AdminLoginFact>,
        link: Option<AdminSlotLink>,
    },
    LinkButton {
        owner_kind: ExtensionOwnerKind,
        owner_id: String,
        external_host: Option<String>,
        position: AdminLoginSlotPosition,
        label: String,
        href: String,
        variant: AdminLoginSlotButtonVariant,
    },
    Text {
        owner_kind: ExtensionOwnerKind,
        owner_id: String,
        external_host: Option<String>,
        position: AdminLoginSlotPosition,
        text: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginSlotsResponse {
    pub items: Vec<AdminLoginSlotItemView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminNoticeItem {
    pub id: String,
    #[serde(default)]
    pub tone: AdminSlotTone,
    #[serde(default)]
    pub title: Option<String>,
    pub message: String,
    #[serde(default)]
    pub views: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub dismissible: bool,
    #[serde(default)]
    pub link: Option<AdminSlotLink>,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub action_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminNoticeView {
    pub owner_kind: ExtensionOwnerKind,
    pub owner_id: String,
    pub id: String,
    pub tone: AdminSlotTone,
    pub title: Option<String>,
    pub message: String,
    pub dismissible: bool,
    pub link: Option<AdminSlotLink>,
    pub action_id: Option<String>,
    pub action_label: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminShellSlotPosition {
    TopbarStart,
    TopbarEnd,
    SidebarFooter,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminShellSlotTone {
    #[default]
    Neutral,
    Success,
    Warning,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminShellSlotItem {
    #[serde(default)]
    pub id: Option<String>,
    pub position: AdminShellSlotPosition,
    #[serde(default)]
    pub tone: AdminShellSlotTone,
    pub label: String,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub href: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminShellSlotView {
    pub owner_kind: ExtensionOwnerKind,
    pub owner_id: String,
    pub id: String,
    pub position: AdminShellSlotPosition,
    pub tone: AdminShellSlotTone,
    pub label: String,
    pub tooltip: Option<String>,
    pub href: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminUiSlotsResponse {
    pub notices: Vec<AdminNoticeView>,
    pub shell_slots: Vec<AdminShellSlotView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminRowActionKind {
    Action,
    Link,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminRowActionTone {
    #[default]
    Accent,
    Muted,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminRowActionDecl {
    pub id: String,
    pub label: String,
    pub kind: AdminRowActionKind,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub href_template: Option<String>,
    #[serde(default)]
    pub tone: AdminRowActionTone,
    #[serde(default)]
    pub confirm_message: Option<String>,
    #[serde(default)]
    pub applies_to_ids: Option<Vec<i64>>,
    #[serde(default)]
    pub when_status: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminRowActionView {
    pub owner_kind: ExtensionOwnerKind,
    pub owner_id: String,
    pub id: String,
    pub label: String,
    pub kind: AdminRowActionKind,
    pub tone: AdminRowActionTone,
    pub action_id: Option<String>,
    pub href: Option<String>,
    pub confirm_message: Option<String>,
    pub entry_version: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminRowActionsResponse {
    pub items_by_entry_id: BTreeMap<i64, Vec<AdminRowActionView>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthGuardDecision {
    Allow,
    Reject { code: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum AuthGuardDecisionRaw {
    Allow,
    Reject {
        #[serde(default)]
        code: String,
        #[serde(default)]
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailCategory {
    SmtpTest,
    AuthPasswordReset,
    ContactNotification,
    CommerceOrder,
    PluginMail,
}

impl MailCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SmtpTest => "smtp_test",
            Self::AuthPasswordReset => "auth_password_reset",
            Self::ContactNotification => "contact_notification",
            Self::CommerceOrder => "commerce_order",
            Self::PluginMail => "plugin_mail",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailBeforeSendOverride {
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub reply_to: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub html: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailBeforeSendDecision {
    Allow(MailBeforeSendOverride),
    Suppress {
        handled: bool,
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum MailBeforeSendDecisionRaw {
    Allow {
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        reply_to: Option<String>,
        #[serde(default)]
        subject: Option<String>,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        html: Option<String>,
    },
    Suppress {
        #[serde(default)]
        handled: bool,
        #[serde(default)]
        reason: Option<String>,
    },
}
