//! Core lifecycle hook and action contracts.
//!
//! Defines canonical event identifiers and payload envelopes dispatched by the
//! server when content changes, pages are saved, or admin actions run.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Extension package owner kind sharing the unified worker runtime and storage.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionOwnerKind {
    #[default]
    Plugin,
    Theme,
}

impl ExtensionOwnerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plugin => "plugin",
            Self::Theme => "theme",
        }
    }

    pub fn from_db(raw: &str) -> Option<Self> {
        match raw {
            "plugin" => Some(Self::Plugin),
            "theme" => Some(Self::Theme),
            _ => None,
        }
    }

    pub fn options_owner_kind(self) -> &'static str {
        match self {
            Self::Plugin => "plugin",
            Self::Theme => "theme_functions",
        }
    }

    pub fn secrets_subdir(self) -> &'static str {
        match self {
            Self::Plugin => "plugins",
            Self::Theme => "themes",
        }
    }
}

/// Execution engine selected inside `--plugin-worker`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionRuntimeKind {
    #[default]
    Wasm,
    Js,
}

impl ExtensionRuntimeKind {
    pub fn from_entrypoint(entrypoint: &str) -> Self {
        if entrypoint.ends_with(".js") {
            Self::Js
        } else {
            Self::Wasm
        }
    }
}

macro_rules! define_hook_events {
    ($($var:ident => ($wire:literal, $filter:expr, $async_h:expr, $wave1:expr, $wave2:expr);)*) => {
        /// Canonical lifecycle events, filters, and actions emitted by OpenDash.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum HookEvent {
            $(#[serde(rename = $wire)] $var,)*
        }

        impl HookEvent {
            pub const ALL: &'static [HookEvent] = &[$(Self::$var,)*];

            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$var => $wire,)*
                }
            }

            pub fn from_str(raw: &str) -> Option<Self> {
                match raw {
                    $($wire => Some(Self::$var),)*
                    _ => None,
                }
            }

            pub fn is_filter(self) -> bool {
                match self {
                    $(Self::$var => $filter,)*
                }
            }

            pub fn is_async_hook(self) -> bool {
                match self {
                    $(Self::$var => $async_h,)*
                }
            }

            pub fn is_wave1_v071(self) -> bool {
                match self {
                    $(Self::$var => $wave1,)*
                }
            }

            pub fn is_wave2_v071(self) -> bool {
                match self {
                    $(Self::$var => $wave2,)*
                }
            }

            pub fn requires_v071_host(self) -> bool {
                self.is_wave1_v071() || self.is_wave2_v071()
            }
        }
    };
}

pub const WAVE3_COMMERCE_CUSTOM_EVENTS: [&str; 5] = [
    "filter:commerce/cart_validation",
    "commerce/order_refunded",
    "commerce/low_stock",
    "commerce/review_submitted",
    "commerce/review_approved",
];

pub fn is_wave3_v071_commerce_event(wire_name: &str) -> bool {
    WAVE3_COMMERCE_CUSTOM_EVENTS.contains(&wire_name)
}

define_hook_events! {
    PageAfterSave => ("page/after_save", false, false, false, false);
    ContentBeforeSave => ("content/before_save", false, false, false, false);
    ContentAfterSave => ("content/after_save", false, false, false, false);
    ContentAfterDelete => ("content/after_delete", false, true, false, false);
    ContentAfterPublish => ("content/after_publish", false, true, false, false);
    ContentAfterUnpublish => ("content/after_unpublish", false, true, false, false);
    ContactAfterSubmit => ("contact/after_submit", false, true, false, false);
    PluginAfterEnable => ("plugin/after_enable", false, true, false, false);
    PluginAfterDisable => ("plugin/after_disable", false, true, false, false);
    SettingsAfterSave => ("settings/after_save", false, true, false, false);
    ThemeAfterActivate => ("theme/after_activate", false, true, false, false);
    FilterContentPrepareSave => ("filter:content/prepare_save", true, false, false, false);
    FilterContactBeforeSubmit => ("filter:contact/before_submit", true, false, false, false);
    FilterSeoHead => ("filter:seo/head", true, false, false, false);
    FilterEntryView => ("filter:entry/view", true, false, false, false);
    FilterRenderHead => ("filter:render/head", true, false, false, false);
    FilterRenderFooter => ("filter:render/footer", true, false, false, false);
    FilterRenderSlot => ("filter:render/slot", true, false, false, false);
    FilterAdminLoginSlot => ("filter:admin/login_slot", true, false, true, false);
    FilterAdminNotices => ("filter:admin/notices", true, false, true, false);
    FilterAdminShellSlot => ("filter:admin/shell_slot", true, false, true, false);
    FilterAdminRowActions => ("filter:admin/row_actions", true, false, true, false);
    FilterAuthBeforeLogin => ("filter:auth/before_login", true, false, true, false);
    AuthAfterLogin => ("auth/after_login", false, true, true, false);
    AuthLoginFailed => ("auth/login_failed", false, true, true, false);
    AuthAfterLogout => ("auth/after_logout", false, true, true, false);
    UserAfterCreate => ("user/after_create", false, true, true, false);
    UserAfterUpdate => ("user/after_update", false, true, true, false);
    UserAfterDelete => ("user/after_delete", false, true, true, false);
    FilterCustomerBeforeRegister => ("filter:customer/before_register", true, false, true, false);
    CustomerAfterRegister => ("customer/after_register", false, true, true, false);
    CustomerAfterLogin => ("customer/after_login", false, true, true, false);
    CustomerAfterUpdate => ("customer/after_update", false, true, true, false);
    CustomerAfterDelete => ("customer/after_delete", false, true, true, false);
    FilterMailBeforeSend => ("filter:mail/before_send", true, false, true, false);
    MailAfterSend => ("mail/after_send", false, true, true, false);
    MailSendFailed => ("mail/send_failed", false, true, true, false);
    ContentAfterTrash => ("content/after_trash", false, true, false, true);
    ContentAfterRestore => ("content/after_restore", false, true, false, true);
    FilterContentRenderHtml => ("filter:content/render_html", true, false, false, true);
    FilterNavMenuItems => ("filter:nav/menu_items", true, false, false, true);
    FilterMediaBeforeUpload => ("filter:media/before_upload", true, false, false, true);
    MediaAfterUpload => ("media/after_upload", false, true, false, true);
    MediaAfterDelete => ("media/after_delete", false, true, false, true);
    FilterTaxonomyPrepareSave => ("filter:taxonomy/prepare_save", true, false, false, true);
    TaxonomyAfterSave => ("taxonomy/after_save", false, true, false, true);
    TaxonomyAfterDelete => ("taxonomy/after_delete", false, true, false, true);
    FilterSeoRobotsTxt => ("filter:seo/robots_txt", true, false, false, true);
    FilterSeoSitemapEntries => ("filter:seo/sitemap_entries", true, false, false, true);
    FilterPublicNotFound => ("filter:public/not_found", true, false, false, true);
}

/// Structured envelope passed to hook listeners and plugin dispatchers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookEnvelope {
    pub event: HookEvent,
    pub occurred_at_ms: u64,
    pub correlation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation_group_id: Option<String>,
    pub payload: Value,
}

impl HookEnvelope {
    pub fn new(
        event: HookEvent,
        occurred_at_ms: u64,
        correlation_id: impl Into<String>,
        payload: Value,
    ) -> Self {
        let locale = payload
            .get("locale")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let translation_group_id = payload
            .get("translation_group_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        Self {
            event,
            occurred_at_ms,
            correlation_id: correlation_id.into(),
            locale,
            translation_group_id,
            payload,
        }
    }
}

/// Execution mode for plugin hook invocations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HookExecutionMode {
    #[default]
    Standard,
    ContentBeforeSave,
    ContentAfterSave,
    AsyncPostCommit,
    FilterContentPrepareSave,
    FilterContactBeforeSubmit,
    FilterProjection,
    FilterRender,
    FilterAdminUi,
    FilterAuthGuard,
    FilterMailBeforeSend,
    FilterPublicEdge,
    FilterSeoSitemap,
    FilterMediaBeforeUpload,
    FilterTaxonomyPrepareSave,
    FilterCommerceCartValidation,
    RouteGet,
    RoutePost,
}

impl HookExecutionMode {
    pub fn skips_db_execution_logs(self) -> bool {
        matches!(
            self,
            Self::FilterRender
                | Self::RouteGet
                | Self::FilterAdminUi
                | Self::FilterAuthGuard
                | Self::FilterMailBeforeSend
                | Self::FilterPublicEdge
                | Self::FilterSeoSitemap
                | Self::FilterMediaBeforeUpload
                | Self::FilterTaxonomyPrepareSave
                | Self::FilterCommerceCartValidation
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionPrincipal {
    Admin,
    Editor,
    Public,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvelopeKind {
    Hook,
    Filter,
    Action,
    Route,
    Cron,
    Job,
}

pub const PLUGIN_ENVELOPE_V2_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginEnvelopeV2 {
    pub envelope_version: u32,
    pub kind: EnvelopeKind,
    pub event: String,
    pub occurred_at_ms: u64,
    pub correlation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    pub principal: ExecutionPrincipal,
    pub dispatch_depth: u8,
    pub payload: Value,
}

fn valid_hook_segment(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    (2..=48).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// Validate a custom action/hook name (`<namespace>/<event>`), rejecting reserved prefixes and core events.
pub fn valid_custom_hook_name(raw: &str) -> bool {
    if HookEvent::from_str(raw).is_some() || raw == "plugin/manual_run" {
        return false;
    }
    let Some((ns, event)) = raw.split_once('/') else {
        return false;
    };
    if event.contains('/') || matches!(ns, "core" | "action" | "route" | "cron" | "job") {
        return false;
    }
    valid_hook_segment(ns) && valid_hook_segment(event)
}

/// Validate a custom filter name (`filter:<namespace>/<event>`).
pub fn valid_custom_filter_name(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix("filter:") else {
        return false;
    };
    HookEvent::from_str(raw).is_none() && valid_custom_hook_name(rest)
}

/// Canonical hook or filter identifier covering both fixed core events and dynamic namespaced custom events.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HookEventId {
    Core(HookEvent),
    Custom(String),
}

impl HookEventId {
    pub fn parse(raw: &str) -> Option<Self> {
        if let Some(ev) = HookEvent::from_str(raw) {
            return Some(Self::Core(ev));
        }
        if valid_custom_hook_name(raw) || valid_custom_filter_name(raw) {
            return Some(Self::Custom(raw.to_owned()));
        }
        None
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Core(ev) => ev.as_str(),
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn is_filter(&self) -> bool {
        match self {
            Self::Core(ev) => ev.is_filter(),
            Self::Custom(name) => name.starts_with("filter:"),
        }
    }

    pub fn core_event(&self) -> Option<HookEvent> {
        match self {
            Self::Core(ev) => Some(*ev),
            Self::Custom(_) => None,
        }
    }

    pub fn custom_name(&self) -> Option<&str> {
        match self {
            Self::Core(_) => None,
            Self::Custom(name) => Some(name.as_str()),
        }
    }

    pub fn is_custom(&self) -> bool {
        matches!(self, Self::Custom(_))
    }
}

impl From<HookEvent> for HookEventId {
    fn from(value: HookEvent) -> Self {
        Self::Core(value)
    }
}

impl Serialize for HookEventId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for HookEventId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).ok_or_else(|| {
            serde::de::Error::custom(format!("Unsupported hook or filter identifier: '{raw}'"))
        })
    }
}

/// Manifest hook/filter subscription accepting either a plain event string or `{ event, priority }`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HookSubscriptionDecl {
    Simple(HookEventId),
    Detailed {
        event: HookEventId,
        #[serde(default)]
        priority: Option<i32>,
    },
}

impl HookSubscriptionDecl {
    pub fn event_id(&self) -> &HookEventId {
        match self {
            Self::Simple(id) | Self::Detailed { event: id, .. } => id,
        }
    }

    pub fn as_str(&self) -> &str {
        self.event_id().as_str()
    }

    pub fn is_filter(&self) -> bool {
        self.event_id().is_filter()
    }

    pub fn is_custom(&self) -> bool {
        self.event_id().is_custom()
    }

    pub fn core_event(&self) -> Option<HookEvent> {
        self.event_id().core_event()
    }

    pub fn custom_name(&self) -> Option<&str> {
        self.event_id().custom_name()
    }

    pub fn matches_core(&self, ev: HookEvent) -> bool {
        self.core_event() == Some(ev)
    }

    pub fn matches_custom(&self, name: &str) -> bool {
        self.custom_name() == Some(name)
    }

    pub fn effective_priority(&self, fallback: i32) -> i32 {
        match self {
            Self::Simple(_) => fallback,
            Self::Detailed { priority, .. } => priority.unwrap_or(fallback),
        }
    }
}

impl From<HookEvent> for HookSubscriptionDecl {
    fn from(value: HookEvent) -> Self {
        Self::Simple(HookEventId::Core(value))
    }
}

impl PluginEnvelopeV2 {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: EnvelopeKind,
        event: impl Into<String>,
        occurred_at_ms: u64,
        correlation_id: impl Into<String>,
        locale: Option<String>,
        principal: ExecutionPrincipal,
        dispatch_depth: u8,
        payload: Value,
    ) -> Self {
        Self {
            envelope_version: PLUGIN_ENVELOPE_V2_VERSION,
            kind,
            event: event.into(),
            occurred_at_ms,
            correlation_id: correlation_id.into(),
            locale,
            principal,
            dispatch_depth,
            payload,
        }
    }
}

/// Tagged decision returned by `content/before_save` validators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum ContentBeforeSaveDecision {
    Allow,
    Veto {
        code: String,
        #[serde(default)]
        message: String,
        #[serde(default)]
        field_errors: std::collections::BTreeMap<String, String>,
    },
}

/// Sanitizes diagnostic strings to length-bounded raw UTF-8 plain text with control chars stripped.
pub fn sanitize_plain_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control() || *ch == ' ')
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
#[path = "hooks_tests.rs"]
mod tests;
