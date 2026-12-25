//! Read-only post-commit notifications with bounded, sequential execution.

use super::*;

pub(super) use crate::{auth::generate_random_token, plugin::PluginManager};

pub(super) use opendash_core::hooks::{
    EnvelopeKind, ExecutionPrincipal, HookEnvelope, HookEvent, HookExecutionMode,
};

pub(super) use serde_json::Value;

pub(super) use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

// Catch both callback construction and asynchronous polling panics without spawning
// detached tasks. Rust callbacks are trusted/cooperative; Wasm stays in its worker.

mod admin_slot_sanitize;
mod definitions;
pub use definitions::*;
mod dispatch_admin_slots;
mod dispatch_async;
mod dispatch_auth_mail;
mod dispatch_content;
mod dispatch_core;
mod dispatch_custom;
mod dispatch_mail;
pub(crate) use dispatch_mail::{MailBeforeSendOutcome, MailCandidateFields, clamp_utf8_bytes};
mod dispatch_wave2_content_nav;
pub use dispatch_wave2_content_nav::*;
mod dispatch_wave2_media_taxonomy;
pub use dispatch_wave2_media_taxonomy::*;
mod dispatch_wave2_seo_edge;
pub use dispatch_wave2_seo_edge::*;
mod render_hooks;
pub use render_hooks::*;
