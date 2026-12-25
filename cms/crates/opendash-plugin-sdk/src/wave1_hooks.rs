//! Wave 1 declarative Admin UI slot, Auth/Customer guard, and Outbound Mail hook DTOs.

use serde::{Deserialize, Serialize};

pub const FILTER_ADMIN_LOGIN_SLOT: &str = "filter:admin/login_slot";
pub const FILTER_ADMIN_NOTICES: &str = "filter:admin/notices";
pub const FILTER_ADMIN_SHELL_SLOT: &str = "filter:admin/shell_slot";
pub const FILTER_ADMIN_ROW_ACTIONS: &str = "filter:admin/row_actions";
pub const FILTER_AUTH_BEFORE_LOGIN: &str = "filter:auth/before_login";
pub const EVENT_AUTH_AFTER_LOGIN: &str = "auth/after_login";
pub const EVENT_AUTH_LOGIN_FAILED: &str = "auth/login_failed";
pub const EVENT_AUTH_AFTER_LOGOUT: &str = "auth/after_logout";
pub const EVENT_USER_AFTER_CREATE: &str = "user/after_create";
pub const EVENT_USER_AFTER_UPDATE: &str = "user/after_update";
pub const EVENT_USER_AFTER_DELETE: &str = "user/after_delete";
pub const FILTER_CUSTOMER_BEFORE_REGISTER: &str = "filter:customer/before_register";
pub const EVENT_CUSTOMER_AFTER_REGISTER: &str = "customer/after_register";
pub const EVENT_CUSTOMER_AFTER_LOGIN: &str = "customer/after_login";
pub const EVENT_CUSTOMER_AFTER_UPDATE: &str = "customer/after_update";
pub const EVENT_CUSTOMER_AFTER_DELETE: &str = "customer/after_delete";
pub const FILTER_MAIL_BEFORE_SEND: &str = "filter:mail/before_send";
pub const EVENT_MAIL_AFTER_SEND: &str = "mail/after_send";
pub const EVENT_MAIL_SEND_FAILED: &str = "mail/send_failed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminLoginSlotMode {
    Login,
    Setup,
    ForgotPassword,
    ResetPassword,
    Mfa,
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminLoginSlotButtonVariant {
    #[default]
    Secondary,
    Ghost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
pub struct AdminLoginFact {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub copyable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminSlotLink {
    pub label: String,
    pub href: String,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AdminLoginSlotItem {
    Callout {
        position: AdminLoginSlotPosition,
        #[serde(default)]
        tone: AdminSlotTone,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(default)]
        credentials: Vec<AdminLoginCredential>,
        #[serde(default)]
        facts: Vec<AdminLoginFact>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<AdminSlotLink>,
    },
    LinkButton {
        position: AdminLoginSlotPosition,
        label: String,
        href: String,
        #[serde(default)]
        variant: AdminLoginSlotButtonVariant,
    },
    Text {
        position: AdminLoginSlotPosition,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminNoticeItem {
    pub id: String,
    #[serde(default)]
    pub tone: AdminSlotTone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub dismissible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<AdminSlotLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
pub struct AdminShellSlotItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub position: AdminShellSlotPosition,
    #[serde(default)]
    pub tone: AdminShellSlotTone,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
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
pub struct AdminRowActionDecl {
    pub id: String,
    pub label: String,
    pub kind: AdminRowActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href_template: Option<String>,
    #[serde(default)]
    pub tone: AdminRowActionTone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applies_to_ids: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_status: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum AuthGuardDecision {
    Allow,
    Reject {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        code: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailCategory {
    SmtpTest,
    AuthPasswordReset,
    ContactNotification,
    CommerceOrder,
    PluginMail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailBeforeSendPayload {
    pub category: MailCategory,
    pub to: String,
    pub from: Option<String>,
    pub reply_to: Option<String>,
    pub subject: String,
    pub text: Option<String>,
    pub html: Option<String>,
    pub body_redacted: bool,
    pub submission_id: Option<i64>,
    pub order_id: Option<i64>,
    pub plugin_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum MailBeforeSendDecision {
    Allow {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        html: Option<String>,
    },
    Suppress {
        #[serde(default)]
        handled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAfterSendPayload {
    pub category: MailCategory,
    pub provider: String,
    pub to: String,
    pub subject: String,
    pub suppressed: bool,
    pub reason: Option<String>,
    pub body_redacted: bool,
    pub text: Option<String>,
    pub html: Option<String>,
    pub submission_id: Option<i64>,
    pub order_id: Option<i64>,
    pub plugin_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSendFailedPayload {
    pub category: MailCategory,
    pub provider: String,
    pub to: String,
    pub subject: String,
    pub diagnostic_code: Option<String>,
    pub error: String,
    pub submission_id: Option<i64>,
    pub order_id: Option<i64>,
    pub plugin_id: Option<String>,
}
