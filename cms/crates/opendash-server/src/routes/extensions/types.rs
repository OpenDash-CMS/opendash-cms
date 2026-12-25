//! Scoped custom routes for Themes (`functions.js`) and Plugins (`plugin.js` / `plugin.wasm`).
//!
//! Enforces three distinct URL families:
//! - `GET /p/{pkg}` and `GET /p/{pkg}/{*subpath}` (`RouteGet`, `Public`, read-only, 1000ms timeout)
//! - `GET` & `POST /api/p/{pkg}` and `/api/p/{pkg}/{*subpath}` (`Session | Admin`, CSRF + `AdmittedMutation`)
//! - `POST /api/public/p/{pkg}` and `/api/public/p/{pkg}/{*subpath}` (`Public` Origin + RateLimit OR
//!   `Webhook` RateLimit + raw_body/HMAC headers, holding `MutationLease` with `ExecutionPrincipal::Public`)

pub(super) use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub(super) use axum::{
    Extension, Json,
    body::Bytes,
    extract::{ConnectInfo, OriginalUri, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

pub(super) use crate::routes::themes::ThemeStoreRoot;

pub(super) use opendash_core::{
    hooks::{ExecutionPrincipal, HookExecutionMode},
    plugin::{RouteAccess, RouteMethod},
    theme::ResolvedEnqueuedAssets,
};

pub(super) use serde_json::{Value, json};

pub(super) use sqlx::SqlitePool;

pub(super) use crate::{
    auth::{Role, require_session, require_session_with_csrf},
    contact::normalize_peer_ip,
    document,
    error::ApiResult,
    hooks::HookDispatcher,
    operations::SiteCoordinator,
    routes::contact::{ExpectedListenerOrigin, check_strict_contact_origin},
};

pub const MAX_EXTENSION_ROUTE_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct PluginRouteResponseMarker;

pub const ROUTE_GET_TIMEOUT: Duration = Duration::from_millis(1000);

pub const ROUTE_POST_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);

pub(super) const RATE_LIMIT_MAX_REQUESTS: usize = 30;

pub(super) const RATE_LIMIT_MAX_BUCKETS: usize = 4096;

#[derive(Clone, Default)]
pub struct ExtensionRouteRateLimiter {
    pub(super) buckets: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
}

#[derive(Clone, Copy)]
pub(super) struct AdminFrameContext<'a> {
    pub(super) plugin_id: &'a str,
    pub(super) csrf_token: &'a str,
    pub(super) role: &'a str,
}

#[derive(Clone)]
pub(super) struct ThemeLayoutMenuCtx<'a> {
    pub(super) hooks: &'a Arc<HookDispatcher>,
    pub(super) render_cache: &'a Arc<crate::cache::ExtensionRenderCache>,
    pub(super) request_path: &'a str,
    pub(super) origin_host: String,
}

impl<'a> ThemeLayoutMenuCtx<'a> {
    pub(super) fn from_parts(
        hooks: &'a Arc<HookDispatcher>,
        render_cache: &'a Arc<crate::cache::ExtensionRenderCache>,
        headers: &HeaderMap,
        request_path: &'a str,
    ) -> Self {
        Self {
            hooks,
            render_cache,
            request_path,
            origin_host: crate::routes::public_content::extract_origin_host(headers),
        }
    }

    pub(super) fn root(
        state: &'a crate::state::AppState,
        headers: &HeaderMap,
        request_path: &'a str,
    ) -> Option<Self> {
        Some(Self::from_parts(
            &state.hooks,
            &state.render_cache,
            headers,
            request_path,
        ))
    }
}

#[derive(Clone)]
pub(super) struct RouteOutputOptions<'a> {
    pub(super) allow_html_document: bool,
    pub(super) theme_layout: Option<ThemeLayoutMenuCtx<'a>>,
    pub(super) plugin_template_owner: Option<&'a str>,
    pub(super) plugins_root: Option<&'a std::path::Path>,
    pub(super) csp_policy: &'a crate::routes::public::PublicCspPolicy,
    pub(super) customer: Option<&'a crate::storage::customers::CustomerView>,
    pub(super) admin_frame: Option<AdminFrameContext<'a>>,
}
