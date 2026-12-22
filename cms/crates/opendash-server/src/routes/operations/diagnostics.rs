use super::*;
use axum::{Extension, http::HeaderValue, response::Response};

pub async fn system_diagnostics(
    State(state): State<AppState>,
    listener: Option<Extension<crate::routes::contact::ExpectedListenerOrigin>>,
    Extension(themes_root): Extension<crate::routes::themes::ThemeStoreRoot>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;

    let dev = crate::dev_mode::DevOverlayConfig::global();
    let dev_mode = dev.as_ref().is_some_and(|d| d.is_dev_enabled());
    let dev_theme = dev
        .as_ref()
        .and_then(|d| d.dev_theme_id().map(str::to_owned));
    let dev_plugins = dev.as_ref().map(|d| d.dev_plugin_ids()).unwrap_or_default();
    let safe_mode = state.recovery.is_safe_mode();
    let cache_epoch = crate::cache::SiteCacheEpoch::global().current();

    let mut hook_subscriptions = Vec::new();
    for event in [
        opendash_core::hooks::HookEvent::FilterRenderHead,
        opendash_core::hooks::HookEvent::FilterRenderSlot,
        opendash_core::hooks::HookEvent::FilterRenderFooter,
        opendash_core::hooks::HookEvent::FilterSeoHead,
        opendash_core::hooks::HookEvent::FilterEntryView,
        opendash_core::hooks::HookEvent::ContentAfterSave,
        opendash_core::hooks::HookEvent::ContentAfterPublish,
        opendash_core::hooks::HookEvent::ContentAfterDelete,
        opendash_core::hooks::HookEvent::ThemeAfterActivate,
        opendash_core::hooks::HookEvent::PluginAfterEnable,
        opendash_core::hooks::HookEvent::PluginAfterDisable,
    ] {
        if let Ok(subs) = state
            .plugin_manager
            .owner_filter_subscriptions(event, None)
            .await
        {
            for s in subs {
                hook_subscriptions.push(serde_json::json!({
                    "owner_kind": s.owner.kind,
                    "owner_id": s.owner.id,
                    "event": event.as_str(),
                    "kind": "filter",
                    "priority": s.priority,
                }));
            }
        }
        if let Ok(subs) = state
            .plugin_manager
            .owner_render_filter_subscriptions(event)
            .await
        {
            for s in subs {
                hook_subscriptions.push(serde_json::json!({
                    "owner_kind": s.owner.kind,
                    "owner_id": s.owner.id,
                    "event": event.as_str(),
                    "kind": "render_filter",
                    "priority": s.priority,
                }));
            }
        }
        if let Ok(subs) = state.plugin_manager.owner_hook_subscriptions(event).await {
            for s in subs {
                hook_subscriptions.push(serde_json::json!({
                    "owner_kind": s.owner.kind,
                    "owner_id": s.owner.id,
                    "event": event.as_str(),
                    "kind": "hook",
                    "priority": 0,
                }));
            }
        }
    }

    let active_theme = crate::storage::theme::load_active_theme(&state.db, &themes_root.0)
        .await
        .ok()
        .flatten();
    let active_theme_name = active_theme.as_ref().map(|a| a.manifest.name.clone());
    let enabled_plugin_count = crate::storage::settings::performance::enabled_count(&state.db)
        .await
        .ok();
    let snapshot =
        crate::routes::settings::performance::snapshot(&state, listener.as_ref().map(|l| &l.0))
            .await;
    let active_theme_assets = match active_theme {
        Some(active) => serde_json::json!({
            "theme_id": active.manifest.theme_id,
            "styles": active.manifest.styles,
            "scripts": active.manifest.scripts,
            "core_tailwind": active.manifest.core_tailwind,
        }),
        None => serde_json::json!({
            "theme_id": null,
            "styles": [],
            "scripts": [],
            "core_tailwind": true,
        }),
    };

    let mut resp = Json(serde_json::json!({
        "dev_mode": dev_mode,
 "active_theme_name":active_theme_name,"enabled_plugin_count":enabled_plugin_count,"page_cache_runtime":snapshot.runtime,
        "safe_mode": safe_mode,
        "dev_theme": dev_theme,
        "dev_plugins": dev_plugins,
        "cache_epoch": cache_epoch,
        "full_page_cache": state.full_page_cache.stats(),
        "hook_subscriptions": hook_subscriptions,
        "active_theme_assets": active_theme_assets,
    }))
    .into_response();
    resp.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    Ok(resp)
}

pub async fn system_cache_clear(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &state.db).await?;
    crate::routes::settings::performance::require_writable(&state)?;
    let _lock = state.full_page_cache.writer.lock().await;
    crate::routes::settings::performance::require_writable(&state)?;
    crate::page::BlockTemplateCache::global().clear();
    crate::template_sec::ThemeCompositionCache::global().clear();
    state.render_cache.clear();
    let cache_epoch = state.full_page_cache.clear();
    crate::routes::public_content::warm::home();
    Ok(Json(serde_json::json!({
        "cleared": true,
        "cache_epoch": cache_epoch,
        "full_page_cache": state.full_page_cache.stats(),
    }))
    .into_response())
}

pub fn mount_dx_routes(router: axum::Router<AppState>) -> axum::Router<AppState> {
    use axum::routing::{delete, get, post};
    router
        .route(
            "/api/admin/plugins/{id}/logs",
            get(crate::routes::plugin::plugin_logs),
        )
        .route(
            "/api/admin/plugins/{id}",
            get(crate::routes::plugin::public_assets::plugin_detail)
                .delete(crate::routes::themes::package_lifecycle::delete_plugin),
        )
        .route(
            "/api/admin/themes/{theme_id}",
            delete(crate::routes::themes::theme_delete),
        )
        .route(
            "/api/admin/themes/revisions/{revision_id}",
            delete(crate::routes::themes::theme_revision_delete),
        )
        .route("/api/admin/system/diagnostics", get(system_diagnostics))
        .route(
            "/api/admin/system/cache-clear",
            post(system_cache_clear).layer(axum::middleware::map_response(
                crate::routes::settings::performance::private,
            )),
        )
}
