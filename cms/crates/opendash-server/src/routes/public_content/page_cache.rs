//! The route still resolves publication, canonical paths and locale on every request.
//! Only finalized anonymous HTML crosses requests. Never retain an HTTP response.
use super::PublicRenderServices;
use crate::{
    routes::{contact::ExpectedListenerOrigin, public},
    state::AppState,
    storage,
};
use axum::{
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::Response,
};
use opendash_engine::page_cache::{FullPageCache, Key, Leader, Lookup, Reason, Reason::*};
use std::sync::{Arc, Mutex, OnceLock};
use url::Url;

type Outcome = Result<bool, Reason>;
#[derive(Clone)]
pub(crate) struct Visit(Arc<Context>);
struct Context {
    warm: Option<Key>,
    job: Option<u64>,
    changed: OnceLock<()>,
    state: AppState,
    epoch: u64,
    maintenance: u64,
    path: String,
    origin: Result<String, Reason>,
    generation: Result<i64, Reason>,
    result: Mutex<Progress>,
    window: OnceLock<u64>,
}
enum Progress {
    Unresolved,
    Building(Leader),
    Done(Outcome),
}
#[derive(Clone)]
struct Candidate(Arc<str>);
#[derive(Clone)]
struct Oversized;

fn request_origin(
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    listener: Option<&ExpectedListenerOrigin>,
    trusted: Option<&str>,
) -> Result<String, Reason> {
    if method != Method::GET
        || uri.query().is_some()
        || uri.path().contains("//")
        || uri.path().contains('\\')
        || headers.keys().any(|h| {
            matches!(
                h.as_str(),
                "cookie"
                    | "range"
                    | "authorization"
                    | "proxy-authorization"
                    | "pragma"
                    | "upgrade"
                    | "transfer-encoding"
            ) || h.as_str().starts_with("if-")
        })
        || headers.contains_key(header::CACHE_CONTROL)
    {
        return Err(Request);
    }
    // A tunnel can terminate HTTPS while the listener stays on loopback.
    // Only deployment configuration may override the listener, never proxy headers.
    let expected = resolve_origin(listener, trusted)?;
    let origin = expected.origin().ascii_serialization();
    if !matches!(expected.scheme(), "http" | "https")
        || headers.get_all(header::HOST).iter().count() != 1
    {
        return Err(Origin);
    }
    let host = headers[header::HOST].to_str().map_err(|_| Origin)?;
    let authority = host
        .parse::<axum::http::uri::Authority>()
        .map_err(|_| Origin)?;
    if host.contains('@')
        || authority.host().is_empty()
        || uri.authority().is_some_and(|a| a != &authority)
        || uri.scheme_str().is_some_and(|s| s != expected.scheme())
        || Url::parse(&format!("{}://{host}", expected.scheme()))
            .map_err(|_| Origin)?
            .origin()
            != expected.origin()
    {
        return Err(Origin);
    }
    Ok(origin)
}

pub(super) fn mode(state: &AppState) -> Result<(), Reason> {
    state.full_page_cache.status()?;
    if state.coordinator.is_maintenance_active()
        || state.recovery.is_safe_mode()
        || crate::dev_mode::DevOverlayConfig::global()
            .as_ref()
            .is_some_and(|d| d.is_dev_enabled())
    {
        return Err(Mode);
    }
    Ok(())
}
pub(super) fn starter_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| {
        storage::theme::compute_canonical_file_map_digest(
            &crate::builtin_themes::builtin_starter_theme_files(),
        )
        .0
    })
}
pub(crate) async fn site_check(
    state: &AppState,
    listener: Option<&ExpectedListenerOrigin>,
) -> Result<(), &'static str> {
    let expected = resolve_origin(
        listener,
        state.runtime_config.trusted_origin_normalized().as_deref(),
    )
    .map_err(|_| "origin_missing")?;
    let scope = storage::page_generation::read_page_scope(&state.db)
        .await
        .map_err(|_| "check_failed")?
        .ok_or("unsupported_theme")?;
    match scope.commerce.as_deref().map(serde_json::from_str::<bool>) {
        Some(Ok(true)) => return Err("commerce"),
        Some(Err(_)) => return Err("check_failed"),
        _ => (),
    }
    scope.public_origin.as_deref().ok_or("origin_missing")?;
    check_origin(&scope, &expected.origin().ascii_serialization())
        .map_err(|_| "origin_mismatch")?;
    if scope.extensions {
        return Err("extension");
    }
    if !supported(&scope, state) {
        return Err("unsupported_theme");
    }
    Ok(())
}
pub(super) fn resolve_origin(
    listener: Option<&ExpectedListenerOrigin>,
    trusted: Option<&str>,
) -> Result<Url, Reason> {
    let local = &listener.ok_or(Origin)?.0;
    Url::parse(trusted.unwrap_or(local)).map_err(|_| Origin)
}
fn supported(scope: &storage::page_generation::PageScope, state: &AppState) -> bool {
    scope.theme_id == crate::builtin_themes::STARTER_THEME_ID
        && scope.digest == starter_digest()
        && scope.matches_live_theme(&state.coordinator.paths().themes_dir())
}
fn check_origin(scope: &storage::page_generation::PageScope, origin: &str) -> Result<(), Reason> {
    let configured = scope.public_origin.as_deref().ok_or(Origin)?;
    let url = Url::parse(configured).map_err(|_| Origin)?;
    if url.origin().ascii_serialization() != origin
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Origin);
    }
    Ok(())
}
impl Visit {
    pub(super) fn warm(state: &AppState, key: Key, job: u64) -> Self {
        Self(Arc::new(Context {
            state: state.clone(),
            epoch: key.epoch,
            maintenance: key.maintenance,
            path: key.path.clone(),
            origin: Ok(key.origin.clone()),
            generation: Ok(key.generation),
            warm: Some(key),
            job: Some(job),
            changed: OnceLock::new(),
            result: Mutex::new(Progress::Unresolved),
            window: OnceLock::new(),
        }))
    }
    pub async fn begin(
        state: &AppState,
        method: &Method,
        uri: &Uri,
        headers: &HeaderMap,
        listener: Option<&ExpectedListenerOrigin>,
    ) -> Self {
        let epoch = state.site_cache_epoch.current();
        let maintenance = state.coordinator.current_maintenance_epoch();
        state.full_page_cache.maintenance(maintenance);
        let origin = mode(state).and_then(|_| {
            request_origin(
                method,
                uri,
                headers,
                listener,
                state.runtime_config.trusted_origin_normalized().as_deref(),
            )
        });
        let generation = match &origin {
            Ok(_) => state.full_page_cache.observe(&state.db).await,
            Err(r) => Err(*r),
        };
        Self(Arc::new(Context {
            warm: None,
            job: None,
            changed: OnceLock::new(),
            state: state.clone(),
            epoch,
            maintenance,
            path: uri.path().to_owned(),
            origin,
            generation,
            result: Mutex::new(Progress::Unresolved),
            window: OnceLock::new(),
        }))
    }
    fn cache(&self) -> &Arc<FullPageCache> {
        &self.0.state.full_page_cache
    }
    fn set(&self, next: Progress) {
        *self.0.result.lock().unwrap_or_else(|e| e.into_inner()) = next;
    }
    pub(super) fn generation_changed(&self) -> bool {
        self.0.changed.get().is_some()
    }
    async fn fresh(&self) -> Result<(), Reason> {
        self.validate(false).await
    }
    async fn validate(&self, final_check: bool) -> Result<(), Reason> {
        let c = &self.0;
        let state = &c.state;
        let version = self.cache().observe(&state.db).await?;
        mode(state)?;
        if c.epoch != state.site_cache_epoch.current()
            || c.maintenance != state.coordinator.current_maintenance_epoch()
        {
            return Err(Dynamic);
        }
        if c.generation? != version {
            if final_check && c.job.is_some() && !*state.coordinator.shutdown_rx().borrow() {
                let _ = c.changed.set(());
            }
            return Err(Dynamic);
        }
        Ok(())
    }
    async fn key(
        &self,
        services: &PublicRenderServices,
        path: &str,
        locale: &str,
        target: String,
    ) -> Result<Key, Reason> {
        let c = &self.0;
        let origin = c.origin.clone()?;
        let generation = c.generation?;
        if c.path != path
            || locale.is_empty()
            || services.preview_theme.is_some()
            || services.current_customer.is_some()
            || services.cart_token_hash.is_some()
        {
            return Err(Route);
        }
        if services.commerce_read_failed {
            return Err(Error);
        }
        if services.commerce_enabled {
            return Err(Commerce);
        }
        let db = &c.state.db;
        let scope = storage::page_generation::read_page_scope(db)
            .await
            .map_err(|_| Error)?
            .ok_or(Dynamic)?;
        if scope
            .commerce
            .as_deref()
            .is_some_and(|s| !matches!(serde_json::from_str::<bool>(s), Ok(false)))
        {
            return Err(Error);
        }
        check_origin(&scope, &origin)?;
        if scope.extensions || !supported(&scope, &c.state) {
            return Err(Extension);
        }
        self.fresh().await?;
        let key = Key {
            epoch: c.epoch,
            maintenance: c.maintenance,
            generation,
            origin,
            path: path.to_string(),
            locale: locale.to_string(),
            theme: scope.digest,
            target,
        };
        if c.warm.as_ref().is_some_and(|expected| expected != &key) {
            return Err(Dynamic);
        }
        Ok(key)
    }
    pub async fn finish(&self, resp: &mut Response) -> Outcome {
        let step = std::mem::replace(
            &mut *self.0.result.lock().unwrap_or_else(|e| e.into_inner()),
            Progress::Unresolved,
        );
        let mut content = false;
        let result = match step {
            Progress::Unresolved => Err(self.0.origin.as_ref().err().copied().unwrap_or(Route)),
            Progress::Done(r) => r,
            Progress::Building(mut leader) => {
                let candidate = resp.extensions_mut().remove::<Candidate>();
                let check = if candidate.is_none()
                    || !shareable(resp)
                    || !opendash_engine::page_cache::audit::accepted()
                {
                    content = resp.status() == StatusCode::OK;
                    if resp.extensions().get::<Oversized>().is_some() {
                        Err(Capacity)
                    } else {
                        Err(Dynamic)
                    }
                } else {
                    self.validate(true).await
                };
                match (check, candidate) {
                    (Ok(()), Some(Candidate(html))) => {
                        if let Some(id) = self.0.job {
                            let q = self.cache().warm.lock().await;
                            if q.id != id || *self.0.state.coordinator.shutdown_rx().borrow() {
                                leader.reject(Dynamic);
                                Err(Dynamic)
                            } else {
                                leader.publish(html).map(|_| false)
                            }
                        } else {
                            leader.publish(html).map(|_| false)
                        }
                    }
                    (r, _) => {
                        let reason = r.err().unwrap_or(Dynamic);
                        leader.reject(reason);
                        Err(reason)
                    }
                }
            }
        };
        if self.0.warm.is_none() {
            self.cache()
                .record_window(result, self.0.window.get().copied(), content);
        }
        result
    }
}
fn shareable(response: &Response) -> bool {
    let h = response.headers();
    response.status() == StatusCode::OK
        && h.get(header::CONTENT_TYPE)
            .is_some_and(|v| v == "text/html; charset=utf-8")
        && h.get(header::CACHE_CONTROL)
            .is_some_and(|v| v == "no-store")
        && h.get(header::VARY).is_some_and(|v| v == "Cookie")
        && h.keys().all(|k| {
            matches!(
                k.as_str(),
                "content-type"
                    | "cache-control"
                    | "vary"
                    | "content-security-policy"
                    | "x-content-type-options"
                    | "x-frame-options"
                    | "referrer-policy"
                    | "content-length"
            ) && h.get_all(k).iter().count() == 1
        })
}
pub(crate) async fn lookup(
    services: Option<&PublicRenderServices>,
    path: &str,
    locale: &str,
    target: String,
) -> Option<Response> {
    let svc = services?;
    let visit = svc.visit.as_ref()?;
    let index = target == "index";
    let key = match visit.key(svc, path, locale, target).await {
        Ok(key) => key,
        Err(r) => {
            visit.set(Progress::Done(Err(r)));
            return None;
        }
    };
    match visit.cache().lookup_window(key, &visit.0.window).await {
        Lookup::Build(leader) => {
            opendash_engine::page_cache::audit::start(index);
            visit.set(Progress::Building(leader));
            None
        }
        Lookup::Bypass(r) => {
            visit.set(Progress::Done(Err(r)));
            None
        }
        Lookup::Hit(html) => {
            let policy = public::resolve_services_csp_policy(&visit.0.state.db, services).await;
            if let Err(r) = visit.fresh().await {
                visit.set(Progress::Done(Err(r)));
                return None;
            }
            visit.set(Progress::Done(Ok(true)));
            Some(public::apply_preview_theme_response_headers(
                public::rendered_layout_with_csp_policy(html.to_string(), false, &policy),
                services,
            ))
        }
    }
}
pub(crate) fn rendered(
    services: Option<&PublicRenderServices>,
    html: String,
    form: bool,
    policy: &public::PublicCspPolicy,
) -> Response {
    let oversized = html.len() > 512 * 1024;
    let eligible = services.is_some_and(|s| {
        !s.cart_used.load(std::sync::atomic::Ordering::Relaxed)
            && s.visit.as_ref().is_some_and(|v| {
                matches!(
                    *v.0.result.lock().unwrap_or_else(|e| e.into_inner()),
                    Progress::Building(_)
                )
            })
    }) && !form
        && !crate::document::contains_html_form_tag(&html)
        && html.len() <= 512 * 1024;
    let candidate = eligible.then(|| Candidate(Arc::from(html.as_str())));
    let mut response = public::rendered_layout_with_csp_policy(html, form, policy);
    if oversized {
        response.extensions_mut().insert(Oversized);
    }
    if let Some(c) = candidate {
        response.extensions_mut().insert(c);
    }
    response
}

pub(crate) async fn complete(
    visit: Option<&Visit>,
    monitor: &FullPageCache,
    handler: impl Future<Output = crate::error::ApiResult<Response>>,
) -> crate::error::ApiResult<Response> {
    let Some(visit) = visit else {
        let response = handler.await;
        monitor.record(Err(Disabled));
        return response;
    };
    opendash_engine::page_cache::audit::scope(async {
        let mut result = handler.await;
        match &mut result {
            Ok(response) => {
                let _ = visit.finish(response).await;
            }
            Err(_) => monitor.record(Err(Error)),
        }
        result
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_page_cache_origin_and_request_guards() {
        let origin = ExpectedListenerOrigin("https://example.org".into());
        let uri = Uri::from_static("/");
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "example.org".parse().unwrap());
        let check =
            |m: &Method, u: &Uri, h: &HeaderMap| request_origin(m, u, h, Some(&origin), None);
        assert_eq!(check(&Method::GET, &uri, &headers), Ok(origin.0.clone()));
        assert_eq!(check(&Method::HEAD, &uri, &headers), Err(Request));
        assert_eq!(
            check(&Method::GET, &Uri::from_static("/?"), &headers),
            Err(Request)
        );
        assert_eq!(
            check(
                &Method::GET,
                &Uri::from_static("http://example.org/"),
                &headers
            ),
            Err(Origin)
        );
        for name in [
            "cookie",
            "authorization",
            "if-none-match",
            "range",
            "cache-control",
            "pragma",
        ] {
            let mut h = headers.clone();
            h.insert(name, "".parse().unwrap());
            assert_eq!(check(&Method::GET, &uri, &h), Err(Request));
        }
        headers.append(header::HOST, "example.org".parse().unwrap());
        assert_eq!(check(&Method::GET, &uri, &headers), Err(Origin));
    }
    #[test]
    fn full_page_cache_trusted_https_origin_with_loopback_listener() {
        let listener = ExpectedListenerOrigin("http://127.0.0.1:10015".into());
        let public = "https://example.org";
        let check = |host: &str, uri: &'static str, trusted| {
            let mut headers = HeaderMap::new();
            headers.insert(header::HOST, host.parse().unwrap());
            headers.insert("x-forwarded-host", "example.org".parse().unwrap());
            headers.insert("x-forwarded-proto", "https".parse().unwrap());
            request_origin(
                &Method::GET,
                &Uri::from_static(uri),
                &headers,
                Some(&listener),
                trusted,
            )
        };
        assert_eq!(check("example.org", "/", Some(public)), Ok(public.into()));
        assert_eq!(
            check("example.org:443", "/", Some(public)),
            Ok(public.into())
        );
        assert_eq!(check("example.org", "/", None), Err(Origin));
        assert_eq!(check("127.0.0.1:10015", "/", Some(public)), Err(Origin));
        assert_eq!(check("other.org", "/", Some(public)), Err(Origin));
        assert_eq!(
            check("example.org", "http://example.org/", Some(public)),
            Err(Origin)
        );
        assert_eq!(
            check("example.org", "https://other.org/", Some(public)),
            Err(Origin)
        );
    }
    #[test]
    fn full_page_cache_rejects_private_responses() {
        let mut response = public::rendered_layout("test".into());
        assert!(shareable(&response));
        for (name, value) in [
            (header::SET_COOKIE, "a=b"),
            (header::CACHE_CONTROL, "private"),
            (header::VARY, "Origin"),
            (header::LOCATION, "/"),
        ] {
            response
                .headers_mut()
                .append(name.clone(), value.parse().unwrap());
            assert!(!shareable(&response));
            response.headers_mut().remove(name);
        }
    }
}
