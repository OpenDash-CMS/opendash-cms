use std::{collections::BTreeMap, sync::OnceLock};

use sha2::{Digest, Sha256};

pub use opendash_embedded_assets::{
    BUILTIN_THEMES, BuiltinThemeSpec, PUBLIC_BLOCKS_JS, PUBLIC_COMMERCE_CSS, PUBLIC_COMMERCE_JS,
    PUBLIC_TAILWIND_CSS, PUBLIC_TAILWIND_RUNTIME_JS, STARTER_THEME_ID, STARTER_THEME_NAME,
    STARTER_THEME_VERSION, STOREFRONT_THEME_ID, STOREFRONT_THEME_NAME, STOREFRONT_THEME_VERSION,
    builtin_storefront_theme_files, builtin_theme_files, commerce, is_builtin_theme_id,
    starter_theme_json, storefront_theme_json,
};

fn prefix12_sha256(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let full = format!("{:x}", h.finalize());
    full[..12].to_owned()
}

pub const PUBLIC_MEDIA_JS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-media.js");
pub fn public_media_js_version_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| prefix12_sha256(PUBLIC_MEDIA_JS))
}
pub fn public_blocks_js_version_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| prefix12_sha256(PUBLIC_BLOCKS_JS))
}

pub fn public_tailwind_runtime_js_version_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| prefix12_sha256(PUBLIC_TAILWIND_RUNTIME_JS))
}

pub fn public_commerce_js_version_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| prefix12_sha256(PUBLIC_COMMERCE_JS))
}

pub fn public_commerce_css_version_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| prefix12_sha256(PUBLIC_COMMERCE_CSS))
}

/// Immutable embedded Starter V1 theme resources, validated using the same
/// boundary as uploaded packages before publishing an on-disk revision.
pub fn builtin_starter_theme_files() -> BTreeMap<String, Vec<u8>> {
    opendash_embedded_assets::builtin_starter_theme_files()
}
