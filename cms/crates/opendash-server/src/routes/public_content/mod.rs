pub mod admin_bar;
mod assets_and_sitemap;
mod index_home_render;
mod media_delivery;
mod pages_and_render;
mod search_render;
mod services;
mod taxonomy_render;
mod template_data;
mod types;

pub use assets_and_sitemap::*;
pub use index_home_render::*;
pub use media_delivery::*;
pub use pages_and_render::*;
pub use search_render::*;
pub use services::*;
pub use taxonomy_render::*;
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
