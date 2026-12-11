pub mod builtin_blocks;
pub mod builtin_themes;
pub mod error_catalog;

use rust_embed::RustEmbed;
use std::borrow::Cow;

pub use builtin_blocks::{
    EMBEDDED_CORE_BLOCK_SOURCES, core_block_json, embedded_core_block_sources,
};
pub use builtin_themes::{
    BUILTIN_THEMES, BuiltinThemeSpec, PUBLIC_BLOCKS_JS, PUBLIC_COMMERCE_CSS, PUBLIC_COMMERCE_JS,
    PUBLIC_TAILWIND_CSS, PUBLIC_TAILWIND_RUNTIME_JS, STARTER_THEME_ID, STARTER_THEME_NAME,
    STARTER_THEME_VERSION, STOREFRONT_THEME_ID, STOREFRONT_THEME_NAME, STOREFRONT_THEME_VERSION,
    builtin_starter_theme_files, builtin_storefront_theme_files, builtin_theme_files, commerce,
    is_builtin_theme_id, public_blocks_js, public_commerce_css, public_commerce_js,
    public_tailwind_css, public_tailwind_runtime_js, starter_theme_json, storefront_theme_json,
};
pub use error_catalog::{error_codes_json, opendash_pot};

#[derive(RustEmbed)]
#[folder = "../../admin/dist/"]
struct AdminAssets;

const EMBEDDED_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vi.mo"));

/// Reads a static Admin asset from `cms/admin/dist/` via `rust-embed`.
pub fn get_admin_asset(path: &str) -> Option<Cow<'static, [u8]>> {
    AdminAssets::get(path).map(|file| file.data)
}

/// Returns the compiled GNU Gettext `vi.mo` binary catalog built from `cms/l10n/vi.po`.
pub const fn embedded_vi_mo() -> &'static [u8] {
    EMBEDDED_VI_MO
}
