//! Folder previews share their permission and renderer with preview_theme_route.
use super::{ApiV1Error, themes::validation_err_v1};
use crate::{
    app::AppState,
    auth::require_admin_api_scope,
    routes::themes::ThemeStoreRoot,
    storage::theme::{PreviewLoadError, load_preview_active_theme_with_diagnostics},
};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use opendash_core::{api_auth::ApiScope, icons};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IconQuery {
    revision: Option<String>,
    cursor: Option<usize>,
    limit: Option<usize>,
    name: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Query(query): Query<IconQuery>,
) -> Result<impl axum::response::IntoResponse, ApiV1Error> {
    let result = discover(&state, &headers, &root.0, &slug, query).await?;
    Ok((
        [(axum::http::header::CACHE_CONTROL, "private, no-store")],
        Json(result),
    ))
}

pub(crate) async fn discover(
    state: &AppState,
    headers: &HeaderMap,
    root: &std::path::Path,
    slug: &str,
    q: IconQuery,
) -> Result<Value, ApiV1Error> {
    require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await?;
    let limit = q.limit.unwrap_or(30);
    let start = q.cursor.unwrap_or_default();
    if !(1..=50).contains(&limit)
        || start > 0 && q.revision.is_none()
        || q.name.is_some() && start != 0
    {
        return Err(ApiV1Error::bad_request(
            "Expected limit 1..50, and a revision for pagination.",
        ));
    }
    let mut theme = load_preview_active_theme_with_diagnostics(root, slug)
        .await
        .map_err(|e| match e {
            PreviewLoadError::Api(err) => ApiV1Error::from(err),
            PreviewLoadError::Validation(v) => validation_err_v1(v),
        })?;
    theme
        .attach_icons_from_pool(&state.db)
        .await
        .map_err(ApiV1Error::from)?;
    let catalog = theme
        .icon_catalog
        .as_ref()
        .ok_or_else(|| ApiV1Error::not_found("Icon catalog unavailable."))?;
    let plugins = &catalog.plugins;
    let revision = format!("{slug}:{}", catalog.digest);
    if let Some(expected) = q.revision {
        if expected.split_once(':').map(|x| x.0) != Some(slug) {
            return Err(ApiV1Error::new(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Preview belongs to another theme.",
            ));
        }
        if expected != revision {
            return Err(ApiV1Error::new(
                StatusCode::CONFLICT,
                "stale_revision",
                "Reload the theme icon catalog.",
            ));
        }
    }
    let core = icons::metadata::bundled();
    let names: std::collections::BTreeSet<_> = core
        .keys()
        .chain(theme.custom_icons.keys())
        .chain(plugins.items.keys())
        .filter(|n| q.name.as_ref().is_none_or(|key| key == *n))
        .collect();
    if q.name.is_some() && names.is_empty() {
        return Err(ApiV1Error::not_found("Icon not found."));
    }
    let total = names.len();
    if start > total {
        return Err(ApiV1Error::bad_request("Invalid icon cursor."));
    }
    let mut items = Vec::new();
    for name in names.into_iter().skip(start).take(limit) {
        let plugin = plugins.items.get(name);
        let custom = theme
            .custom_icons
            .get(name)
            .or_else(|| plugin.map(|p| &p.icon));
        let meta = match custom {
            Some(icon) => &icon.metadata,
            None => &core[name],
        };
        let mut item = json!({"name":name,"source":if custom.is_some(){"theme"}else{"core"},"override":custom.is_some()&&core.contains_key(name),"labels":meta.label,"category":meta.category.as_deref().unwrap_or("other"),"keywords":meta.keywords});
        if let Some(row) = plugin {
            item["source"] = json!("plugin");
            item["owner_id"] = json!(row.owner_id);
            item["local_name"] = json!(row.local_name);
        }
        if q.name.is_some() {
            item["svg"] = json!(match custom {
                Some(icon) => crate::routes::builder::theme_svg(icon),
                None => icons::render_core_icon_svg(name, Some("h-4 w-4")).unwrap_or_default(),
            });
        }
        items.push(item);
    }
    let end = start + items.len();
    Ok(
        json!({"plugin_icons_version":1,"plugin_icons_partial":plugins.partial,"revision":revision,"items":items,"next_cursor":(end<total).then_some(end)}),
    )
}
