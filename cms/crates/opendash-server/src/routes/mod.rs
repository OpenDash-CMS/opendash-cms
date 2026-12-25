pub mod activity;
pub mod admin_slots;
pub mod api_v1;
pub mod auth;
pub mod auth_security;
pub mod auth_tokens;
pub mod builder;
pub mod builder_assets;
pub mod cloud_library;
pub mod cloud_library_export;
pub mod commerce;
pub mod contact;
pub mod contact_sheets;
pub mod content;
pub mod customer_auth;
pub mod dashboard;
pub mod design_tokens_admin;
pub mod entries;
pub mod extensions;
pub mod fields;
pub mod health;
pub mod hub;
pub mod l10n;
pub mod mcp_http;
pub mod media;
pub mod menu;
pub(crate) mod not_found_filter;
pub mod oauth;
pub mod operations;
pub mod options_pages;
pub mod patterns;
pub mod plugin;
pub mod public;
pub mod public_content;
pub mod public_csp;
pub mod redirects;
pub mod revisions;
pub mod search;
pub mod seo;
pub mod settings;
pub mod sitemap;
pub mod smtp;
pub mod taxonomy;
pub mod themes;
pub mod updates;
pub mod users;

pub fn merged_extension_routers() -> axum::Router<crate::app::AppState> {
    l10n::router()
        .merge(activity::router())
        .merge(cloud_library::router())
        .merge(cloud_library_export::router())
        .merge(hub::router())
        .merge(updates::router())
        .merge(api_v1::router())
        .merge(mcp_http::router())
        .merge(oauth::router())
        .merge(auth_tokens::router())
        .merge(operations::ai_docs_router())
        .merge(operations::blueprint_router())
        .merge(plugin::cron_router())
        .merge(plugin::jobs_router())
        .merge(admin_slots::router())
        .route(
            "/api/admin/dashboard/widgets",
            axum::routing::get(dashboard::dashboard_widgets_get),
        )
        .route(
            "/api/admin/plugin-pages",
            axum::routing::get(dashboard::plugin_pages_get),
        )
}

pub mod contact_triage;

pub mod contact_export;

pub mod seo_authoring;

pub mod seo_proposals;

pub(crate) mod seo_analysis_limits;
