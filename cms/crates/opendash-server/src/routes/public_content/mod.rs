pub mod admin_bar;
mod assets_and_sitemap;
mod index_home_render;
mod media_delivery;
pub(crate) mod page_cache;
mod pages_and_render;
mod search_render;
mod services;
mod taxonomy_render;
mod template_data;
mod types;
pub(crate) mod warm;

pub(crate) use assets_and_sitemap::*;
pub(crate) use index_home_render::*;
pub use media_delivery::*;
pub(crate) use pages_and_render::*;
pub(crate) use search_render::*;
pub(crate) use services::*;
pub(crate) use taxonomy_render::*;
pub use types::*;

mod html_sitemap;
pub use html_sitemap::*;

mod html_sitemap_chrome;

pub(crate) type PublicFallbackExtras = (
    Option<axum::extract::Extension<crate::routes::themes::ThemeStoreRoot>>,
    Option<axum::extract::Extension<std::sync::Arc<crate::redirects::RedirectTelemetryBuffer>>>,
    Option<axum::extract::Extension<crate::routes::search::SearchRateLimiter>>,
    Option<axum::extract::Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
);
