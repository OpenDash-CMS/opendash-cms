use axum::{Json, Router, extract::State, http::HeaderMap, routing::get};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{app::AppState, auth::require_api_scope};

use super::ApiV1Error;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/openapi.json", get(openapi_spec))
}

async fn openapi_spec(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let mut paths = serde_json::Map::new();
    if let Value::Object(m) = json!({
        "/api/v1/site/overview": { "get": { "summary": "Site overview", "x-scope": "site:read" } },
        "/api/v1/blueprint/apply": { "post": { "summary": "Apply declarative SiteBlueprintV1 (supports media[].media_id and media[].data_base64)", "x-scope": "design:write" } },
        "/api/v1/blocks": { "get": { "summary": "Active block catalog", "x-scope": "site:read" } },
        "/api/v1/patterns": { "get": { "summary": "Theme & site patterns", "x-scope": "site:read" } },
        "/api/v1/cloud-library": { "get": { "summary": "List Cloud Template Library catalog items and compatibility status", "x-scope": "content:read" } },
        "/api/v1/cloud-library/import": { "post": { "summary": "Import a Cloud template (prepare_document, save_pattern, or create_draft_page with optional page_layout_key)", "x-scope": "content:write builder:write design:write media:write" } },
        "/api/v1/hub/status": { "get": { "summary": "Get Official Hub Publisher feed health, vault counts, auto-sign flag, and per-CPT GitHub sync status (404 unless hub_mode)", "x-scope": "site:read" } },
        "/api/v1/hub/sync": { "post": { "summary": "Run full 3-phase Hub sync (GitHub CPT pull -> Cloud Library feed -> UpdatesV1 auto-sign/renewal; 404 unless hub_mode)", "x-scope": "content:publish" } },
        "/api/v1/content-types/{type_key}/entries": { "get": { "summary": "List entries", "x-scope": "content:read" }, "post": { "summary": "Create draft entry", "x-scope": "content:write" } },
        "/api/v1/content-types/{type_key}/entries/{id}": { "get": { "summary": "Get entry", "x-scope": "content:read" }, "put": { "summary": "Update entry", "x-scope": "content:write" } },
        "/api/v1/content-types/{type_key}/entries/{id}/publish": { "post": { "summary": "Publish entry", "x-scope": "content:publish" } },
        "/api/v1/content-types/{type_key}/entries/{id}/unpublish": { "post": { "summary": "Unpublish entry", "x-scope": "content:publish" } },
        "/api/v1/content-types/{type_key}/entries/{id}/trash": { "post": { "summary": "Trash entry", "x-scope": "content:write" } },
        "/api/v1/content-types/{type_key}/entries/{id}/restore": { "post": { "summary": "Restore trashed entry", "x-scope": "content:write" } },
        "/api/v1/content-types/{type_key}/entries/{id}/revisions": { "get": { "summary": "List entry revisions", "x-scope": "content:read" } },
        "/api/v1/content-types/{type_key}/entries/{id}/revisions/{rev_id}/restore": { "post": { "summary": "Restore entry revision", "x-scope": "content:write" } },
        "/api/v1/entries/{type_key}/{id}/builder/outline": { "get": { "summary": "Get compact Recursive AST outline", "x-scope": "content:read" } },
        "/api/v1/entries/{type_key}/{id}/builder/compose": { "post": { "summary": "Compose entry layout from theme patterns, saved patterns (pattern:<slug_or_id>), and Cloud templates (cloud:<slug>)", "x-scope": "builder:write" } },
        "/api/v1/entries/{type_key}/{id}/builder/nodes": { "patch": { "summary": "Patch builder block nodes", "x-scope": "builder:write" } },
        "/api/v1/entries/{type_key}/{id}/builder/preview": { "post": { "summary": "Render builder preview HTML", "x-scope": "content:read" } }
    }) {
        paths.extend(m);
    }
    if let Value::Object(m) = json!({
        "/api/v1/theme-options": { "get": { "summary": "Get theme options", "x-scope": "site:read" }, "put": { "summary": "Update theme options", "x-scope": "design:write" } },
        "/api/v1/design-tokens": { "get": { "summary": "Get design tokens", "x-scope": "site:read" }, "put": { "summary": "Update design tokens", "x-scope": "design:write" } },
        "/api/v1/template-overrides": { "put": { "summary": "Save template override", "x-scope": "design:write" } },
        "/api/v1/menus": { "get": { "summary": "List menus", "x-scope": "site:read" }, "post": { "summary": "Create menu", "x-scope": "design:write" } },
        "/api/v1/menus/{id}": { "put": { "summary": "Update menu items", "x-scope": "design:write" } },
        "/api/v1/menus/slots": { "put": { "summary": "Assign menu slots", "x-scope": "design:write" } },
        "/api/v1/settings/reading": { "get": { "summary": "Get reading settings", "x-scope": "site:read" }, "put": { "summary": "Update reading settings", "x-scope": "design:write" } },
        "/api/v1/entries/{type_key}/{id}/seo": { "put": { "summary": "Update entry SEO metadata", "x-scope": "content:write" } },
        "/api/v1/media": { "get": { "summary": "List media assets", "x-scope": "content:read" }, "post": { "summary": "Upload image asset (base64)", "x-scope": "media:write" } },
        "/api/v1/media/{id}": { "patch": { "summary": "Update media title/alt_text", "x-scope": "media:write" } },
        "/api/v1/settings/general": { "put": { "summary": "Update general site settings", "x-scope": "design:write" } },
        "/api/v1/locales": { "get": { "summary": "List site locales", "x-scope": "site:read" } },
        "/api/v1/taxonomies/{kind}/terms": { "get": { "summary": "List taxonomy terms", "x-scope": "content:read" }, "post": { "summary": "Create taxonomy term", "x-scope": "content:write" } },
        "/api/v1/taxonomies/terms/{id}": { "delete": { "summary": "Delete taxonomy term", "x-scope": "content:write" } },
        "/api/v1/content-types/{type_key}/entries/{id}/translations": { "post": { "summary": "Create linked entry translation", "x-scope": "content:write" } },
        "/api/v1/content-types/{type_key}/entries/{id}/duplicate": { "post": { "summary": "Duplicate entry as draft", "x-scope": "content:write" } },
        "/api/v1/template-document": { "post": { "summary": "Read template document and source_token", "x-scope": "site:read" } },
        "/api/v1/seo/home": { "get": { "summary": "Get home SEO", "x-scope": "site:read" }, "put": { "summary": "Update home SEO", "x-scope": "design:write" } },
        "/api/v1/redirects": { "get": { "summary": "List manual redirects", "x-scope": "site:read" }, "post": { "summary": "Create manual redirect", "x-scope": "design:write" } },
        "/api/v1/redirects/404-logs": { "get": { "summary": "List 404 logs", "x-scope": "site:read" } },
        "/api/v1/themes": { "get": { "summary": "List installed themes", "x-scope": "site:read" }, "post": { "summary": "Create new V1 folder theme", "x-scope": "theme_code:write" } },
        "/api/v1/themes/{slug}/icons": { "get": { "summary": "List resolved folder icons or read one sanitized icon by name", "x-scope": "site:read" } },
        "/api/v1/themes/{slug}/fork": { "post": { "summary": "Fork theme into new folder theme", "x-scope": "theme_code:write" } },
        "/api/v1/themes/{slug}/files": { "get": { "summary": "List theme source files and active Studio override shadowing", "x-scope": "site:read" } },
        "/api/v1/themes/{slug}/files/{path}": { "get": { "summary": "Read theme file (UTF-8 or encoding=base64 / binary)", "x-scope": "site:read" }, "put": { "summary": "Create or update theme file (content or content_base64 up to 24 MiB body)", "x-scope": "theme_code:write" }, "delete": { "summary": "Delete theme file", "x-scope": "theme_code:write" } },
        "/api/v1/themes/{slug}/files/batch": { "post": { "summary": "Atomic multi-file theme write (content or content_base64 up to 200 files / 16 MiB)", "x-scope": "theme_code:write" } },
        "/api/v1/themes/{slug}/overrides/reset": { "post": { "summary": "Reset scoped Studio template_overrides for a theme", "x-scope": "design:write" } },
    }) {
        paths.extend(m);
    }
    if let Value::Object(m) = json!({
        "/api/v1/themes/{slug}/starter": { "post": { "summary": "Preview optional starter data with optional expected_selection (revision_id, digest, version), then apply with a single-use preview_token. Requires content:read and payload scopes.", "x-scope": "design:write" } },
        "/api/v1/themes/{slug}/audit": { "post": { "x-inventory-page-version":2,"summary": "Read-only theme audit. Optional inventory_page is {} or {cursor}. Optional revision_id and blueprint. Requires content:read.", "x-scope": "site:read" } },
        "/api/v1/themes/{slug}/validate": { "post": { "summary": "Validate folder theme with diagnostics", "x-scope": "site:read" } },
        "/api/v1/themes/{slug}/reload": { "post": { "summary": "Reload folder theme metadata", "x-scope": "theme_code:write" } },
        "/api/v1/themes/{slug}": { "delete": { "summary": "Delete non-active folder theme", "x-scope": "theme_code:write" } },
        "/api/v1/themes/{slug}/preview": { "post": { "summary": "Preview public route with non-active theme", "x-scope": "site:read" } },
        "/api/v1/themes/{slug}/assets/{path}": { "get": { "summary": "Read non-active or active folder theme asset bytes (authenticated Admin + site:read)", "x-scope": "site:read" } },
        "/api/v1/themes/{slug}/activate": { "post": { "summary": "Activate folder theme", "x-scope": "design:write" } },
        "/api/v1/options-pages": { "get": { "summary": "List custom options pages", "x-scope": "site:read" } },
        "/api/v1/options-pages/{page_ref}/values": { "get": { "summary": "Get options page values", "x-scope": "site:read" }, "put": { "summary": "Update options page values", "x-scope": "design:write" } },
        "/api/v1/contact/forms": { "get": { "summary": "List contact forms (includes has_sheet_config flag)", "x-scope": "site:read" }, "post": { "summary": "Create contact form", "x-scope": "design:write" } },
        "/api/v1/contact/forms/{id}": { "get": { "summary": "Get contact form by id", "x-scope": "site:read" }, "put": { "summary": "Update contact form (requires If-Match)", "x-scope": "design:write" }, "delete": { "summary": "Delete contact form (requires If-Match; blocks Bearer delete when Google Sheets config is attached)", "x-scope": "design:write" } },
        "/api/v1/contact/submissions": { "get": { "summary": "List contact submissions", "x-scope": "site:read" } },
        "/api/v1/contact/submissions/{id}": { "patch": { "summary": "Triage contact submission", "x-scope": "content:write" } }
    }) {
        paths.extend(m);
    }
    if let Value::Object(m) = json!({
        "/api/v1/plugins": { "get": { "summary": "List installed and folder plugins", "x-scope": "site:read" }, "post": { "summary": "Scaffold a new folder plugin", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/files": { "get": { "summary": "List plugin source files", "x-scope": "site:read" } },
        "/api/v1/plugins/{slug}/files/batch": { "post": { "summary": "Atomic multi-file plugin write", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/files/{path}": { "get": { "summary": "Read plugin file (UTF-8 or base64 for assets/*)", "x-scope": "site:read" }, "put": { "summary": "Create or update plugin file (content or content_base64 for Schema-4 assets/*)", "x-scope": "plugin_code:write" }, "delete": { "summary": "Delete plugin file", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/validate": { "post": { "summary": "Validate folder plugin on disk", "x-scope": "site:read" } },
        "/api/v1/plugins/{slug}/reload": { "post": { "summary": "Reload and sync folder plugin", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/enable": { "post": { "summary": "Enable plugin", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/disable": { "post": { "summary": "Disable plugin", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/settings": { "get": { "summary": "Read plugin settings (secrets redacted)", "x-scope": "site:read" }, "put": { "summary": "Update plugin settings with If-Match CAS", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/logs": { "get": { "summary": "List plugin runtime owner logs", "x-scope": "site:read" } },
        "/api/v1/plugins/{slug}/jobs": { "get": { "summary": "List plugin background jobs", "x-scope": "site:read" } },
        "/api/v1/plugins/{slug}/jobs/{job_id}/retry": { "post": { "summary": "Retry a failed or pending plugin job", "x-scope": "plugin_code:write" } },
        "/api/v1/plugins/{slug}/actions/{action}": { "post": { "summary": "Execute a non-lifecycle plugin action", "x-scope": "plugin_code:write" } },
        "/api/v1/commerce/overview": { "get": { "summary": "Commerce analytics overview", "x-scope": "site:read" } },
        "/api/v1/commerce/products": { "get": { "summary": "List commerce products", "x-scope": "content:read" }, "post": { "summary": "Create product and commerce metadata (requires content:publish when published)", "x-scope": "content:write" } },
        "/api/v1/commerce/products/{entry_id}": { "get": { "summary": "Get product entry and commerce metadata", "x-scope": "content:read" }, "put": { "summary": "Update product entry and commerce metadata", "x-scope": "content:write" } },
        "/api/v1/commerce/attributes":{"get":{"summary":"Read attribute definitions","x-scope":"content:read"}},
        "/api/v1/commerce/attributes/{code}":{"put":{"summary":"Upsert attribute using expected_version","x-scope":"content:write"}},
        "/api/v1/commerce/orders": { "get": { "summary": "List commerce orders", "x-scope": "content:read" } },
        "/api/v1/commerce/orders/{id}": { "get": { "summary": "Get commerce order detail", "x-scope": "content:read" } },
        "/api/v1/commerce/orders/{id}/fulfillment": { "post": { "summary": "Update commerce order fulfillment status", "x-scope": "content:write" } },
        "/api/v1/commerce/inventory/adjust": { "post": { "summary": "Adjust variant stock with CAS ledger entry", "x-scope": "content:write" } },
        "/api/v1/commerce/reviews": { "get": { "summary": "List product reviews (email omitted)", "x-scope": "content:read" } },
        "/api/v1/commerce/reviews/{id}": { "patch": { "summary": "Moderate or reply to a product review with CAS", "x-scope": "content:publish" } }
    }) {
        paths.extend(m);
    }
    super::field_discovery::add_paths(&mut paths);
    super::seo_openapi::add_paths(&mut paths);
    Ok(Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "OpenDash Agent REST API v1",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Scoped Bearer API for AI agents and automation."
        },
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "od_pat_<64hex>"
                }
            }
        },
        "security": [{ "bearerAuth": [] }],
        "paths": paths
    })))
}
